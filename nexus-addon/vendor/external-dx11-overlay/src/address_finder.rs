use windows::{
    core::{w, Interface},
    Win32::{
        Foundation::{BOOL, HWND, LPARAM, LRESULT, WPARAM},
        Graphics::{
            Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_10_0, D3D_FEATURE_LEVEL_11_0},
            Direct3D11::{
                D3D11CreateDeviceAndSwapChain, ID3D11Device, ID3D11DeviceContext,
                D3D11_CREATE_DEVICE_FLAG, D3D11_SDK_VERSION,
            },
            Dxgi::{
                Common::{
                    DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_MODE_DESC, DXGI_MODE_SCALING_UNSPECIFIED,
                    DXGI_MODE_SCANLINE_ORDER_UNSPECIFIED, DXGI_SAMPLE_DESC,
                },
                IDXGISwapChain, DXGI_SWAP_CHAIN_DESC, DXGI_SWAP_EFFECT_DISCARD,
                DXGI_USAGE_RENDER_TARGET_OUTPUT,
            },
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassExW, UnregisterClassW,
            CS_HREDRAW, CS_VREDRAW, WNDCLASSEXW, WS_EX_OVERLAPPEDWINDOW, WS_OVERLAPPEDWINDOW,
        },
    },
};

/// Finds the addresses of DirectX 11 `IDXGISwapChain::Present` and
/// `IDXGISwapChain::ResizeBuffers` by creating a temporary hidden window and
/// swapchain and reading its vtable. Returns `(0, 0)` on failure.
pub fn find_swapchain_vtable_addrs() -> (usize, usize) {
    let mut p_device: Option<ID3D11Device> = None;
    let mut p_context: Option<ID3D11DeviceContext> = None;
    let mut p_swap_chain: Option<IDXGISwapChain> = None;

    let classname = w!("external_dx11_overlay");

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    let module_handle = unsafe { GetModuleHandleW(None) };
    if module_handle.is_err() {
        return (0, 0);
    }

    let window_class: WNDCLASSEXW = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: module_handle.unwrap().into(),
        lpszClassName: classname,
        ..Default::default()
    };
    let registered_window_class = unsafe { RegisterClassExW(&window_class) };

    if registered_window_class == 0 {
        return (0, 0);
    }

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_OVERLAPPEDWINDOW,
            classname,
            classname,
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            100,
            100,
            None,
            None,
            window_class.hInstance,
            None,
        )
    };

    if hwnd == HWND(0) {
        let _ = unsafe { UnregisterClassW(classname, window_class.hInstance) };
        return (0, 0);
    }

    let swapchain_desc = DXGI_SWAP_CHAIN_DESC {
        BufferDesc: DXGI_MODE_DESC {
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            ScanlineOrdering: DXGI_MODE_SCANLINE_ORDER_UNSPECIFIED,
            Scaling: DXGI_MODE_SCALING_UNSPECIFIED,
            ..Default::default()
        },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 1,
        OutputWindow: hwnd,
        Windowed: BOOL(1),
        SwapEffect: DXGI_SWAP_EFFECT_DISCARD,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            ..Default::default()
        },
        ..Default::default()
    };
    let featurelevels = [D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_0];
    unsafe {
        let _ = D3D11CreateDeviceAndSwapChain(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            None,
            D3D11_CREATE_DEVICE_FLAG(0),
            Some(&featurelevels),
            D3D11_SDK_VERSION,
            Some(&swapchain_desc),
            Some(&mut p_swap_chain),
            Some(&mut p_device),
            None,
            Some(&mut p_context),
        );
    };

    if p_swap_chain.is_none() {
        let _ = unsafe { DestroyWindow(hwnd) };
        let _ = unsafe { UnregisterClassW(classname, window_class.hInstance) };
        return (0, 0);
    }

    let swapchain = p_swap_chain.unwrap();
    let vtable = swapchain.vtable();
    let present_addr = vtable.Present as usize;
    let resize_buffers_addr = vtable.ResizeBuffers as usize;

    unsafe {
        let _ = DestroyWindow(hwnd);
        let _ = UnregisterClassW(classname, window_class.hInstance);
    }
    (present_addr, resize_buffers_addr)
}

/// Finds the address of DirectX 11 `IDXGISwapChain::Present`. Returns 0 on failure.
pub fn find_addr_present() -> usize {
    find_swapchain_vtable_addrs().0
}
