use windows::{
    Win32::Graphics::Dxgi::{Common::DXGI_FORMAT, IDXGISwapChain},
    core::HRESULT,
};
retour::static_detour! {
    pub static present_hook: unsafe extern "system" fn(IDXGISwapChain, u32, u32) -> HRESULT;
    pub static resize_buffers_hook: unsafe extern "system" fn(IDXGISwapChain, u32, u32, u32, DXGI_FORMAT, u32) -> HRESULT;
}
