use std::{
    net::UdpSocket,
    slice::from_raw_parts,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU8, Ordering},
        mpsc::{Sender, channel},
    },
    time::{Duration, Instant},
};

use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    UI::{
        Input::KeyboardAndMouse::{GetKeyState, VK_MENU, VK_NUMLOCK},
        WindowsAndMessaging::{
            CallWindowProcW, DefWindowProcW, GWLP_WNDPROC, GetClientRect, GetWindowLongPtrW,
            SetWindowLongPtrW, WM_DPICHANGED, WM_KEYDOWN, WM_KEYUP, WM_MOUSEMOVE, WM_SIZE,
            WM_SYSKEYDOWN, WM_SYSKEYUP,
        },
    },
};

use crate::{
    globals::{self, ORIGINAL_WNDPROC},
    keybinds::{KEYBINDS, get_current_keybind},
    ui::mmf::set_mmf_dimensions,
};

pub fn initialize_controls(hwnd: HWND) {
    unsafe {
        let current = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
        ORIGINAL_WNDPROC.store(current as usize, Ordering::Release);
        let old_wndproc = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, wnd_proc as *const () as isize);
        if old_wndproc != 0 {
            ORIGINAL_WNDPROC.store(old_wndproc as usize, Ordering::Release);
        }
    }
}
pub fn restore_wnd_proc(hwnd: HWND) {
    let orig = ORIGINAL_WNDPROC.load(Ordering::Acquire);
    if orig != 0 {
        unsafe {
            if GetWindowLongPtrW(hwnd, GWLP_WNDPROC) == wnd_proc as *const () as isize {
                SetWindowLongPtrW(hwnd, GWLP_WNDPROC, orig as isize);
            } else {
                log::warn!(
                    "Current WndProc does not match overlay wnd_proc; skipping restore."
                );
            }
        }
        ORIGINAL_WNDPROC.store(0, Ordering::Release);
    } else {
        log::error!("Could not get the value for ORIGINAL_WNDPROC to restore it.");
    }
}

fn get_x_lparam(lparam: LPARAM) -> i32 {
    let lparam_u32 = lparam.0 as u32;
    let x = (lparam_u32 & 0xFFFF) as i16;
    x as i32
}

fn get_y_lparam(lparam: LPARAM) -> i32 {
    let lparam_u32 = lparam.0 as u32;
    let y = ((lparam_u32 >> 16) & 0xFFFF) as i16;
    y as i32
}

#[repr(C, packed)]
#[derive(Copy, Clone)]
struct MouseInputPacket {
    id: u8,
    x: i32,
    y: i32,
}

//Unsafe way to send packets over to a thread.
//It's 100% safe as long as:
//- Thread is initialized before the first call
//- Sender is only used in wnd_proc
#[derive(Debug)]
struct StaticSender {
    sender: *const Sender<MouseInputPacket>,
}
unsafe impl Sync for StaticSender {}
unsafe impl Send for StaticSender {}
static MOUSE_SENDER: OnceLock<StaticSender> = OnceLock::new();

//Keep track of the numlock state and ALT_UP
//This is basically just a workaround for focus issues where windows
//sends "fake" numlock states all the time.
//Alt is needed because of some weird windows shenanigans
static NUMLOCK_STATE: AtomicU8 = AtomicU8::new(99);
static LAST_ALT_UP: Mutex<Option<Instant>> = Mutex::new(None);

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    'local_handling: {
        match msg {
            //Mouse
            WM_MOUSEMOVE => {
                let x = get_x_lparam(lparam);
                let y = get_y_lparam(lparam);

                //let is_overlay_pixel = ui::is_overlay_pixel(x as u32, y as u32);

                //Mouse up/down are seemingly handled globally.
                //So we only need to pass MOUSEMOVE.
                let id = match msg {
                    /*WM_LBUTTONDOWN => 0,
                    WM_LBUTTONUP => 1,*/
                    WM_MOUSEMOVE => 2,
                    /*WM_RBUTTONDOWN => 3,
                    WM_RBUTTONUP => 4,*/
                    _ => {
                        break 'local_handling;
                    }
                };

                //Send packet to listening thread.
                let packet = MouseInputPacket { id, x, y };
                if let Some(s) = MOUSE_SENDER.get() {
                    let sender = unsafe { &*s.sender };
                    sender.send(packet).ok();
                }
                /*if is_overlay_pixel && msg == WM_LBUTTONDOWN && msg == WM_RBUTTONDOWN {
                    return LRESULT(0);
                }*/
            }
            WM_SYSKEYUP | WM_SYSKEYDOWN => {
                if wparam.0 == 0x90 {
                    return LRESULT(0);
                }
            }
            WM_KEYDOWN | WM_KEYUP => {
                if wparam.0 as u16 == VK_MENU.0 {
                    if let Ok(mut last_alt) = LAST_ALT_UP.lock() {
                        *last_alt = Some(Instant::now());
                    }
                }
                //Numlock fix
                if wparam.0 == 0x90 {
                    if !synchronize_numlock() {
                        return LRESULT(0);
                    }
                }

                if msg == WM_KEYDOWN {
                    if let Some(map) = KEYBINDS.get() {
                        let combo = get_current_keybind(wparam.0 as u32);
                        if let Some(action) = map.get(&combo) {
                            action();
                            return LRESULT(0);
                        }
                    }
                }
            }
            WM_SIZE => {
                let lp = lparam.0 as u32;
                let width  = (lp & 0xFFFF) as u32;
                let height = (lp >> 16) as u32;
                set_mmf_dimensions(width, height); 
            }
            WM_DPICHANGED => {
                let mut rect = RECT::default();
                if unsafe { GetClientRect(hwnd, &mut rect) }.is_ok() {
                    let width = (rect.right - rect.left).max(0) as u32;
                    let height = (rect.bottom - rect.top).max(0) as u32;
                    set_mmf_dimensions(width, height);
                }
            }
            _ => {}
        }
    }
    let orig = ORIGINAL_WNDPROC.load(Ordering::Acquire);
    unsafe {
        if orig != 0 {
            let original: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT =
                std::mem::transmute(orig);
            CallWindowProcW(Some(original), hwnd, msg, wparam, lparam)
        } else {
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}

//Returns true if the numlock press should count, false if we should swallow it
fn synchronize_numlock() -> bool {
    //Swallow numlock if alt was pressed soon before
    if let Ok(last_alt) = LAST_ALT_UP.lock() {
        if let Some(instant) = *last_alt {
            if instant.elapsed() < Duration::from_millis(100) {
                return false;
            }
        }
    }
    let numlock_state = unsafe { GetKeyState(VK_NUMLOCK.0 as i32) & 1 } as u8;
    if numlock_state != NUMLOCK_STATE.load(Ordering::Relaxed) {
        NUMLOCK_STATE.store(numlock_state, Ordering::Relaxed);
        return true;
    }
    return false;
}

pub fn start_mouse_input_thread() {
    synchronize_numlock();
    let (tx, rx) = channel::<MouseInputPacket>();

    MOUSE_SENDER
        .set(StaticSender {
            sender: Box::into_raw(Box::new(tx)),
        })
        .unwrap();

    std::thread::spawn(move || {
        let socket = UdpSocket::bind("0.0.0.0:0").expect("Failed to bind socket");
        for packet in rx {
            let data = unsafe {
                from_raw_parts(
                    &packet as *const MouseInputPacket as *const u8,
                    size_of::<MouseInputPacket>(),
                )
            };
            socket.send_to(data, globals::UDPADDR).ok();
        }
    });
}
