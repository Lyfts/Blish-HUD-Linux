use std::sync::{
    Arc, Mutex, OnceLock, RwLock,
    atomic::{AtomicBool, AtomicU32},
};

use mmf::MMFData;
use rendering::{OverlayState, detoured_present, detoured_resize_buffers};
use windows::{
    Win32::Graphics::Dxgi::{Common::DXGI_FORMAT, IDXGISwapChain},
    core::HRESULT,
};

pub static MMF_DATA: OnceLock<Arc<RwLock<MMFData>>> = OnceLock::new();
pub static OVERLAY_STATE: OnceLock<Mutex<Option<OverlayState>>> = OnceLock::new();

pub mod mmf;
mod rendering;

//Handle to MMFs. Currently named "HEADER" because the previous version used a body as well
static HEADER_NAME: &str = "BlishHUD_Header";

//See C# for description (bytes 28..32 = mouse_x: i32, bytes 32..36 = mouse_y: i32)
const HEADER_SIZE: usize = 36;

pub static UPDATE_SCHEDULED: AtomicBool = AtomicBool::new(false);
pub static ACTIVE_TEXTURE_INDEX: AtomicU32 = AtomicU32::new(0);
pub static BLISH_ALIVE: AtomicBool = AtomicBool::new(false);

pub fn get_detoured_present() -> impl Fn(IDXGISwapChain, u32, u32) -> HRESULT {
    detoured_present
}

pub fn get_detoured_resize_buffers()
-> impl Fn(IDXGISwapChain, u32, u32, u32, DXGI_FORMAT, u32) -> HRESULT {
    detoured_resize_buffers
}
