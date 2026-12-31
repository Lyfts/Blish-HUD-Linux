use std::sync::{Mutex, atomic::Ordering};

use windows::{
    Win32::{
        Foundation::{BOOL, HANDLE},
        Graphics::{
            Direct3D::{
                D3D_PRIMITIVE_TOPOLOGY, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
                D3D11_SRV_DIMENSION_TEXTURE2D,
            },
            Direct3D11::{
                D3D11_BLEND_DESC, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD,
                D3D11_BLEND_SRC_ALPHA, D3D11_BLEND_ZERO, D3D11_COLOR_WRITE_ENABLE_ALL,
                D3D11_COMPARISON_ALWAYS, D3D11_COMPARISON_NEVER, D3D11_CULL_NONE,
                D3D11_DEPTH_STENCIL_DESC, D3D11_DEPTH_WRITE_MASK_ZERO, D3D11_FILL_SOLID,
                D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_FLOAT32_MAX, D3D11_RASTERIZER_DESC,
                D3D11_SAMPLER_DESC, D3D11_SHADER_RESOURCE_VIEW_DESC,
                D3D11_SIMULTANEOUS_RENDER_TARGET_COUNT, D3D11_TEXTURE_ADDRESS_CLAMP,
                D3D11_VIEWPORT, D3D11_VIEWPORT_AND_SCISSORRECT_OBJECT_COUNT_PER_PIPELINE,
                ID3D11BlendState, ID3D11DepthStencilState, ID3D11DepthStencilView, ID3D11Device,
                ID3D11DeviceContext, ID3D11DomainShader, ID3D11GeometryShader, ID3D11HullShader,
                ID3D11InputLayout, ID3D11PixelShader, ID3D11RasterizerState,
                ID3D11RenderTargetView, ID3D11SamplerState, ID3D11ShaderResourceView,
                ID3D11Texture2D, ID3D11VertexShader,
            },
            Dxgi::{
                Common::{DXGI_FORMAT, DXGI_FORMAT_R8G8B8A8_UNORM},
                DXGI_SWAP_CHAIN_DESC, IDXGISwapChain,
            },
        },
    },
    core::{Error, HRESULT},
};

use crate::{
    debug::DEBUG_FEATURES,
    hooks::{present_hook, resize_buffers_hook},
    ui::{ACTIVE_TEXTURE_INDEX, BLISH_ALIVE, MMF_DATA, UPDATE_SCHEDULED, mmf::cleanup_shutdown},
};

use super::OVERLAY_STATE;

//Ultra basic shader.
//Have to be compiled on windows with fxc.
static VS_OVERLAY: &[u8] = include_bytes!("vs.cso");
static PS_OVERLAY: &[u8] = include_bytes!("ps.cso");

//Contains DirectX related stuff that can be reused over many frames.
pub struct OverlayState {
    pub width: u32,
    pub height: u32,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    overlay_textures: [Option<ID3D11Texture2D>; 2],
    shader_resource_views: [Option<ID3D11ShaderResourceView>; 2],
    rtv: Option<ID3D11RenderTargetView>,
    rasterizer_state: ID3D11RasterizerState,
    depth_stencil_state: ID3D11DepthStencilState,
    blend_state: ID3D11BlendState,
    sampler_state: ID3D11SamplerState,
    vertex_shader: ID3D11VertexShader,
    pixel_shader: ID3D11PixelShader,
    viewport: D3D11_VIEWPORT,
    blend_factor: [f32; 4],
}

impl OverlayState {
    pub fn resize(&mut self, swapchain: &IDXGISwapChain) {
        let mut desc = DXGI_SWAP_CHAIN_DESC::default();
        unsafe {
            swapchain.GetDesc(&mut desc).ok();
        }
        self.viewport = D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: desc.BufferDesc.Width as f32,
            Height: desc.BufferDesc.Height as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        self.width = desc.BufferDesc.Width;
        self.height = desc.BufferDesc.Height;
        self.rtv = None;
    }
    pub fn shutdown(&mut self) {
        self.overlay_textures = [None, None];
        self.shader_resource_views = [None, None];
        self.rtv = None;

        self.width = 0;
        self.height = 0;

        self.viewport = D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: 0.0,
            Height: 0.0,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };

        self.blend_factor = [0.0; 4];
    }
}

/// Detour for `IDXGISwapChain::ResizeBuffers`. Releases the cached backbuffer RTV
/// before forwarding so DXGI holds no outstanding reference during resize.
pub fn detoured_resize_buffers(
    swapchain: IDXGISwapChain,
    buffer_count: u32,
    width: u32,
    height: u32,
    new_format: DXGI_FORMAT,
    swapchain_flags: u32,
) -> HRESULT {
    if let Some(overlay_state) = OVERLAY_STATE.get() {
        if let Ok(mut lock) = overlay_state.lock() {
            if let Some(state) = lock.as_mut() {
                state.rtv = None;
            }
        }
    }
    unsafe {
        resize_buffers_hook.call(
            swapchain,
            buffer_count,
            width,
            height,
            new_format,
            swapchain_flags,
        )
    }
}

///This is our big present hook. Draws shared textures as an overlay.
pub fn detoured_present(swapchain: IDXGISwapChain, sync_interval: u32, flags: u32) -> HRESULT {
    //Macro to make it less ugly to return early.
    macro_rules! return_present {
        () => {
            return present_hook.call(swapchain, sync_interval, flags)
        };
    }
    if !DEBUG_FEATURES.rendering_enabled.load(Ordering::Relaxed)
        || !BLISH_ALIVE.load(Ordering::Acquire)
    {
        unsafe { return_present!() }
    }
    unsafe {
        let overlay_state = OVERLAY_STATE.get_or_init(|| Mutex::new(None));
        let mut lock = overlay_state.lock().unwrap();
        let recreate = lock
            .as_ref()
            .is_none_or(|state| state.width == 0 || state.height == 0);
        if recreate {
            drop(lock);
            initialize_overlay_state(&swapchain);
            lock = overlay_state.lock().unwrap();
        }

        let state = lock.as_mut().unwrap();

        let texture_idx = ACTIVE_TEXTURE_INDEX.load(Ordering::Acquire) as usize;

        if UPDATE_SCHEDULED.swap(false, Ordering::AcqRel) {
            let Some(mmf_lock) = MMF_DATA.get() else {
                drop(lock);
                return_present!();
            };
            let Ok(mmfdata) = mmf_lock.read() else {
                drop(lock);
                return_present!();
            };
            let (addr1, addr2) = (mmfdata.addr1, mmfdata.addr2);
            drop(mmfdata);

            if addr1 == 0 || addr2 == 0 {
                state.overlay_textures = [None, None];
                state.shader_resource_views = [None, None];
                drop(lock);
                return_present!();
            }

            state.resize(&swapchain);
            if update_textures(state, [addr1, addr2]).is_err() {
                state.context.PSSetShaderResources(0, Some(&[None]));
                drop(lock);
                cleanup_shutdown();
                return_present!();
            }
        }

        //Make sure SRV is valid
        let Some(srv) = state
            .shader_resource_views
            .get(texture_idx)
            .and_then(|s| s.as_ref())
            .cloned()
        else {
            drop(lock);
            return_present!();
        };

        // Lazily create and cache the backbuffer RTV across frames (released in ResizeBuffers/shutdown).
        if state.rtv.is_none() {
            match create_render_target_view(&swapchain, &state.device) {
                Some(rtv) => state.rtv = Some(rtv),
                None => {
                    drop(lock);
                    initialize_overlay_state(&swapchain);
                    UPDATE_SCHEDULED.store(true, Ordering::Release);
                    return_present!();
                }
            }
        }
        let rtv = state.rtv.as_ref().unwrap();

        let ctx = &state.context;
        let saved_state = SavedD3D11State::capture(ctx);

        ctx.RSSetViewports(Some(&[state.viewport]));
        ctx.RSSetState(&state.rasterizer_state);
        ctx.OMSetDepthStencilState(&state.depth_stencil_state, 0);
        ctx.OMSetBlendState(&state.blend_state, Some(&state.blend_factor), 0xffffffff);
        ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);

        //Shaders
        ctx.VSSetShader(&state.vertex_shader, None);
        ctx.PSSetShader(&state.pixel_shader, None);
        ctx.GSSetShader(None, None);
        ctx.HSSetShader(None, None);
        ctx.DSSetShader(None, None);

        // Bind SRV and sampler
        ctx.PSSetShaderResources(0, Some(&[Some(srv)]));
        ctx.PSSetSamplers(0, Some(&[Some(state.sampler_state.clone())]));

        // Draw full-screen triangle
        ctx.IASetInputLayout(None);
        ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        ctx.Draw(3, 0);

        saved_state.restore(ctx);
        drop(lock);

        return_present!();
    }
}

//Updates the texture from the shared resource.
fn update_textures(state: &mut OverlayState, texture_ptrs: [u64; 2]) -> Result<(), ()> {
    state.overlay_textures = [None, None];
    state.shader_resource_views = [None, None];

    for i in 0..2 {
        unsafe {
            if let Err(e) = state.device.OpenSharedResource(
                HANDLE(texture_ptrs[i] as isize),
                &mut state.overlay_textures[i] as *mut _,
            ) {
                log::error!("{}", e.to_string());
                return Err(());
            }
        };
        let tex = state.overlay_textures[i].as_ref().unwrap();
        let mut srv: Option<ID3D11ShaderResourceView> = None;

        let desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D,
            Anonymous: windows::Win32::Graphics::Direct3D11::D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: windows::Win32::Graphics::Direct3D11::D3D11_TEX2D_SRV {
                    MostDetailedMip: 0,
                    MipLevels: 1,
                },
            },
        };

        unsafe {
            if let Err(e) = state
                .device
                .CreateShaderResourceView(tex, Some(&desc), Some(&mut srv))
            {
                log::error!("{}", e.to_string());
                return Err(());
            }
        }
        state.shader_resource_views[i] = srv;
    }
    Ok(())
}

fn get_device_and_context(
    swapchain: &IDXGISwapChain,
) -> Result<(ID3D11Device, ID3D11DeviceContext), ()> {
    unsafe {
        if let Ok(device) = swapchain.GetDevice::<ID3D11Device>() {
            if let Ok(ctx) = (device).GetImmediateContext() {
                return Ok((device, ctx));
            }
        }
    }
    Err(())
}

fn initialize_overlay_state(swapchain: &IDXGISwapChain) {
    let (device, context) =
        get_device_and_context(swapchain).expect("Could not get device and context from swapchain");
    let mut state = OverlayState {
        width: 0,
        height: 0,
        device: device.clone(),
        context: context.clone(),
        rasterizer_state: create_rasterizer_state(&device).unwrap(),
        depth_stencil_state: create_depth_stencil_state(&device).unwrap(),
        blend_state: create_blend_state(&device).unwrap(),
        sampler_state: create_sampler_state(&device).unwrap(),
        vertex_shader: create_vertex_shader(&device).unwrap(),
        pixel_shader: create_pixel_shader(&device).unwrap(),
        overlay_textures: [None, None],
        shader_resource_views: [None, None],
        rtv: None,
        viewport: D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: 0 as f32,
            Height: 0 as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        },
        blend_factor: [0.0f32, 0.0f32, 0.0f32, 0.0f32],
    };
    state.resize(swapchain);
    let overlay_state = OVERLAY_STATE.get_or_init(|| Mutex::new(None));
    if let Ok(mut lock) = overlay_state.lock() {
        *lock = Some(state);
    } else {
        log::error!("Poisoned OVERLAY_STATE mutex.");
    }
}

pub fn create_render_target_view(
    swapchain: &IDXGISwapChain,
    device: &ID3D11Device,
) -> Option<ID3D11RenderTargetView> {
    unsafe {
        let backbuffer: Result<ID3D11Texture2D, _> = swapchain.GetBuffer(0);
        if let Ok(buffer) = backbuffer {
            let mut rtv: Option<ID3D11RenderTargetView> = None;
            if device
                .CreateRenderTargetView(&buffer, None, Some(&mut rtv))
                .is_ok()
            {
                return rtv;
            }
        }
    }
    None
}

///Creates the vertex shader to be used to display the overlay. Will be reused forever.
pub fn create_vertex_shader(device: &ID3D11Device) -> Result<ID3D11VertexShader, Error> {
    let mut vs: Option<ID3D11VertexShader> = None;
    unsafe {
        device.CreateVertexShader(VS_OVERLAY, None, Some(&mut vs))?;
    }
    Ok(vs.unwrap())
}

///Creates the pixel shader to be used to display the overlay. Will be reused forever.
pub fn create_pixel_shader(device: &ID3D11Device) -> Result<ID3D11PixelShader, Error> {
    let mut ps: Option<ID3D11PixelShader> = None;
    unsafe {
        device.CreatePixelShader(PS_OVERLAY, None, Some(&mut ps))?;
    }
    Ok(ps.unwrap())
}

///Creates the SamplerState to be used to display the overlay. Will be reused forever.
pub fn create_sampler_state(device: &ID3D11Device) -> Result<ID3D11SamplerState, Error> {
    let sampler_desc = D3D11_SAMPLER_DESC {
        Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
        AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
        AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
        AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
        ComparisonFunc: D3D11_COMPARISON_NEVER,
        MinLOD: 0.0,
        MaxLOD: D3D11_FLOAT32_MAX,
        ..Default::default()
    };

    let mut sampler: Option<ID3D11SamplerState> = None;
    unsafe {
        device.CreateSamplerState(&sampler_desc, Some(&mut sampler))?;
    }

    Ok(sampler.unwrap())
}

///Creates the BlendState to be used to display the overlay. Will be reused forever.
///Required for transparency / alpha blending
pub fn create_blend_state(device: &ID3D11Device) -> Result<ID3D11BlendState, Error> {
    let mut blend_desc = D3D11_BLEND_DESC::default();

    blend_desc.RenderTarget[0].BlendEnable = BOOL(1);
    blend_desc.RenderTarget[0].SrcBlend = D3D11_BLEND_SRC_ALPHA;
    blend_desc.RenderTarget[0].DestBlend = D3D11_BLEND_INV_SRC_ALPHA;
    blend_desc.RenderTarget[0].BlendOp = D3D11_BLEND_OP_ADD;
    blend_desc.RenderTarget[0].SrcBlendAlpha = D3D11_BLEND_ONE;
    blend_desc.RenderTarget[0].DestBlendAlpha = D3D11_BLEND_ZERO;
    blend_desc.RenderTarget[0].BlendOpAlpha = D3D11_BLEND_OP_ADD;
    blend_desc.RenderTarget[0].RenderTargetWriteMask = D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8;

    let mut blend_state: Option<ID3D11BlendState> = None;
    unsafe {
        device.CreateBlendState(&blend_desc, Some(&mut blend_state))?;
    }

    Ok(blend_state.unwrap())
}

/// Creates a rasterizer state with culling and scissor clipping disabled for the fullscreen triangle.
pub fn create_rasterizer_state(device: &ID3D11Device) -> Result<ID3D11RasterizerState, Error> {
    let desc = D3D11_RASTERIZER_DESC {
        FillMode: D3D11_FILL_SOLID,
        CullMode: D3D11_CULL_NONE,
        DepthClipEnable: BOOL(1),
        ScissorEnable: BOOL(0),
        ..Default::default()
    };

    let mut rasterizer_state: Option<ID3D11RasterizerState> = None;
    unsafe {
        device.CreateRasterizerState(&desc, Some(&mut rasterizer_state))?;
    }

    Ok(rasterizer_state.unwrap())
}

/// Creates a depth-stencil state with depth and stencil testing disabled.
pub fn create_depth_stencil_state(
    device: &ID3D11Device,
) -> Result<ID3D11DepthStencilState, Error> {
    let desc = D3D11_DEPTH_STENCIL_DESC {
        DepthEnable: BOOL(0),
        DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ZERO,
        DepthFunc: D3D11_COMPARISON_ALWAYS,
        StencilEnable: BOOL(0),
        ..Default::default()
    };

    let mut depth_stencil_state: Option<ID3D11DepthStencilState> = None;
    unsafe {
        device.CreateDepthStencilState(&desc, Some(&mut depth_stencil_state))?;
    }

    Ok(depth_stencil_state.unwrap())
}

struct SavedD3D11State {
    viewports: [D3D11_VIEWPORT; D3D11_VIEWPORT_AND_SCISSORRECT_OBJECT_COUNT_PER_PIPELINE as usize],
    num_viewports: u32,
    rasterizer_state: Option<ID3D11RasterizerState>,
    depth_stencil_state: Option<ID3D11DepthStencilState>,
    stencil_ref: u32,
    blend_state: Option<ID3D11BlendState>,
    blend_factor: [f32; 4],
    sample_mask: u32,
    rtvs: [Option<ID3D11RenderTargetView>; D3D11_SIMULTANEOUS_RENDER_TARGET_COUNT as usize],
    dsv: Option<ID3D11DepthStencilView>,
    vs: Option<ID3D11VertexShader>,
    ps: Option<ID3D11PixelShader>,
    gs: Option<ID3D11GeometryShader>,
    hs: Option<ID3D11HullShader>,
    ds: Option<ID3D11DomainShader>,
    ps_srv: [Option<ID3D11ShaderResourceView>; 1],
    ps_sampler: [Option<ID3D11SamplerState>; 1],
    primitive_topology: D3D_PRIMITIVE_TOPOLOGY,
    input_layout: Option<ID3D11InputLayout>,
}

impl SavedD3D11State {
    unsafe fn capture(ctx: &ID3D11DeviceContext) -> Self {
        let mut viewports = [D3D11_VIEWPORT::default();
            D3D11_VIEWPORT_AND_SCISSORRECT_OBJECT_COUNT_PER_PIPELINE as usize];
        let mut num_viewports = D3D11_VIEWPORT_AND_SCISSORRECT_OBJECT_COUNT_PER_PIPELINE;
        unsafe {
            ctx.RSGetViewports(&mut num_viewports, Some(viewports.as_mut_ptr()));
        }

        let rasterizer_state = unsafe { ctx.RSGetState().ok() };

        let mut depth_stencil_state = None;
        let mut stencil_ref = 0;
        unsafe {
            ctx.OMGetDepthStencilState(Some(&mut depth_stencil_state), Some(&mut stencil_ref));
        }

        let mut blend_state = None;
        let mut blend_factor = [0.0f32; 4];
        let mut sample_mask = 0;
        unsafe {
            ctx.OMGetBlendState(
                Some(&mut blend_state),
                Some(&mut blend_factor),
                Some(&mut sample_mask),
            );
        }

        let mut rtvs: [Option<ID3D11RenderTargetView>;
            D3D11_SIMULTANEOUS_RENDER_TARGET_COUNT as usize] = [const { None }; 8];
        let mut dsv = None;
        unsafe {
            ctx.OMGetRenderTargets(Some(&mut rtvs), Some(&mut dsv));
        }

        let mut vs = None;
        unsafe {
            ctx.VSGetShader(&mut vs, None, None);
        }

        let mut ps = None;
        unsafe {
            ctx.PSGetShader(&mut ps, None, None);
        }

        let mut gs = None;
        unsafe {
            ctx.GSGetShader(&mut gs, None, None);
        }

        let mut hs = None;
        unsafe {
            ctx.HSGetShader(&mut hs, None, None);
        }

        let mut ds = None;
        unsafe {
            ctx.DSGetShader(&mut ds, None, None);
        }

        let mut ps_srv: [Option<ID3D11ShaderResourceView>; 1] = [None];
        unsafe {
            ctx.PSGetShaderResources(0, Some(&mut ps_srv));
        }

        let mut ps_sampler: [Option<ID3D11SamplerState>; 1] = [None];
        unsafe {
            ctx.PSGetSamplers(0, Some(&mut ps_sampler));
        }

        let primitive_topology = unsafe { ctx.IAGetPrimitiveTopology() };
        let input_layout = unsafe { ctx.IAGetInputLayout().ok() };

        Self {
            viewports,
            num_viewports,
            rasterizer_state,
            depth_stencil_state,
            stencil_ref,
            blend_state,
            blend_factor,
            sample_mask,
            rtvs,
            dsv,
            vs,
            ps,
            gs,
            hs,
            ds,
            ps_srv,
            ps_sampler,
            primitive_topology,
            input_layout,
        }
    }

    unsafe fn restore(self, ctx: &ID3D11DeviceContext) {
        unsafe {
            let vp_count = (self.num_viewports as usize).min(self.viewports.len());
            ctx.RSSetViewports(Some(&self.viewports[..vp_count]));
            ctx.RSSetState(self.rasterizer_state.as_ref());
            ctx.OMSetDepthStencilState(self.depth_stencil_state.as_ref(), self.stencil_ref);
            ctx.OMSetBlendState(
                self.blend_state.as_ref(),
                Some(&self.blend_factor),
                self.sample_mask,
            );
            ctx.OMSetRenderTargets(Some(&self.rtvs), self.dsv.as_ref());

            ctx.VSSetShader(self.vs.as_ref(), None);
            ctx.PSSetShader(self.ps.as_ref(), None);
            ctx.GSSetShader(self.gs.as_ref(), None);
            ctx.HSSetShader(self.hs.as_ref(), None);
            ctx.DSSetShader(self.ds.as_ref(), None);

            ctx.PSSetShaderResources(0, Some(&self.ps_srv));
            ctx.PSSetSamplers(0, Some(&self.ps_sampler));
            ctx.IASetPrimitiveTopology(self.primitive_topology);
            ctx.IASetInputLayout(self.input_layout.as_ref());
        }
    }
}
