use std::{
    ffi::OsStr,
    os::windows::ffi::OsStrExt,
    ptr::null_mut,
    slice::{from_raw_parts, from_raw_parts_mut},
    sync::{atomic::Ordering, Arc, RwLock},
    time::Duration,
};

use windows::{
    core::{w, PCWSTR}, Win32::{
        Foundation::{CloseHandle, BOOL, HANDLE, RECT, WAIT_FAILED, WAIT_TIMEOUT},
        System::{
            Memory::{
                MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_ALL_ACCESS, MEMORY_MAPPED_VIEW_ADDRESS
            },
            Threading::{self, CreateEventW, OpenMutexW, SetEvent, WaitForSingleObject},
        }, UI::WindowsAndMessaging::GetClientRect,
    }
};

use crate::utils::get_mainwindow_hwnd;

use super::{
    ACTIVE_TEXTURE_INDEX, BLISH_ALIVE, HEADER_NAME, HEADER_SIZE, MMF_DATA, OVERLAY_STATE,
    UPDATE_SCHEDULED,
};


#[derive(Debug)]
pub struct MMFData {
    header: Option<MEMORY_MAPPED_VIEW_ADDRESS>,
    file_mapping: Option<HANDLE>,
    pub index: u32,
    pub addr1: u64,
    pub addr2: u64,
    pub is_blish_alive: bool,
    resize_event: HANDLE,
}
unsafe impl Send for MMFData {}
unsafe impl Sync for MMFData {}

/// Initializes `MMF_DATA` synchronously so hooks never observe an uninitialized `OnceLock`.
pub fn init_mmf_data() {
    MMF_DATA.get_or_init(|| {
        Arc::new(RwLock::new(MMFData {
            header: None,
            file_mapping: None,
            index: 0,
            addr1: 0,
            addr2: 0,
            is_blish_alive: false,
            resize_event: unsafe {
                CreateEventW(None, true, false, w!("Global\\BlishHUD_ResizeEvent"))
                    .expect("Could not create resize event")
            },
        }))
    });
}

///This thread runs forever, updating the MMF data so as to not block present()
///With this current method, it takes 0-500 nanoseconds to get the lock in present().
///The performance impact is therefore unnoticable. However, it's important that the
///write lock is ONLY KEPT ALIVE AS LITTLE AS POSSIBLE. In other words, it should only be
///locked when directly reading or writing from MMFData, no other functions should be called
///while the lock is held. If more speed is required, use double buffering.
pub fn start_mmf_thread() {
    init_mmf_data();
    std::thread::spawn(|| {
        let event_name = w!("Global\\BlishHUD_WakeEvent");
        let mut wake_event = unsafe { CreateEventW(None, false, false, event_name) };

        let mut blish_alive = false;
        let mut header: Option<MEMORY_MAPPED_VIEW_ADDRESS> = None;
        let mut mapping: Option<HANDLE> = None;
        let mut last_addr1: u64 = 0;
        let mut last_addr2: u64 = 0;

        loop {
            let wait_result = if let Ok(event) = wake_event {
                // Blish can be killed without signalling another frame. Periodically
                // check its liveness mutex even when the wake event stays silent.
                let res = unsafe { WaitForSingleObject(event, 250) };
                if res == WAIT_FAILED {
                    unsafe {
                        CloseHandle(event).ok();
                    }
                    wake_event = unsafe { CreateEventW(None, false, false, event_name) };
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
                res
            } else {
                wake_event = unsafe { CreateEventW(None, false, false, event_name) };
                std::thread::sleep(Duration::from_millis(100));
                continue;
            };

            if blish_alive && !BLISH_ALIVE.load(Ordering::Acquire) {
                blish_alive = false;
                header = None;
                mapping = None;
                last_addr1 = 0;
                last_addr2 = 0;
            }

            // Only poll the liveness mutex on timeout or while Blish is not yet alive.
            if wait_result == WAIT_TIMEOUT || !blish_alive {
                if !is_blish_alive() {
                    if blish_alive {
                        cleanup_shutdown();
                        blish_alive = false;
                        header = None;
                        mapping = None;
                        last_addr1 = 0;
                        last_addr2 = 0;
                    }
                    continue;
                } else {
                    blish_alive = true;
                }
            }

            let mut send_dimensions = false;
            let mut mmf_changed = false;

            if header.is_none() {
                if let Ok((_header, _mapping)) = open_header_mmf() {
                    header = Some(_header);
                    mapping = Some(_mapping);
                    send_dimensions = true;
                    mmf_changed = true;
                }
            }

            if let Some(ptr) = header {
                let (index, addr1, addr2) = {
                    let guard = MMF_DATA.get().unwrap().read().unwrap();
                    if !mmf_changed && guard.header.is_none() {
                        drop(guard);
                        blish_alive = false;
                        header = None;
                        mapping = None;
                        last_addr1 = 0;
                        last_addr2 = 0;
                        continue;
                    }
                    let ptr = ptr.Value as *const u8;
                    let data = unsafe { from_raw_parts(ptr, 28) };
                    let index = u32::from_le_bytes(data[8..12].try_into().unwrap());
                    let addr1 = u64::from_le_bytes(data[12..20].try_into().unwrap());
                    let addr2 = u64::from_le_bytes(data[20..28].try_into().unwrap());
                    (index, addr1, addr2)
                };

                let addrs_changed = addr1 != last_addr1 || addr2 != last_addr2;
                if addrs_changed {
                    last_addr1 = addr1;
                    last_addr2 = addr2;
                    mmf_changed = true;
                }

                if mmf_changed {
                    let mut mmfdata = MMF_DATA.get().unwrap().write().unwrap();
                    mmfdata.header = header;
                    mmfdata.file_mapping = mapping;
                    mmfdata.is_blish_alive = blish_alive;
                    mmfdata.index = index;
                    mmfdata.addr1 = addr1;
                    mmfdata.addr2 = addr2;
                }

                ACTIVE_TEXTURE_INDEX.store(index, Ordering::Release);
                if addrs_changed {
                    UPDATE_SCHEDULED.store(true, Ordering::Release);
                }
                BLISH_ALIVE.store(true, Ordering::Release);

                if send_dimensions {
                    log::info!("Blish shared mapping connected");
                    //Get the initial dimensions to send to MMF
                    if let Some(hwnd) = get_mainwindow_hwnd() {
                        let mut rect = RECT::default();
                        unsafe {
                            if GetClientRect(hwnd, &mut rect).is_ok() {
                                let width = rect.right - rect.left;
                                let height = rect.bottom - rect.top;
                                set_mmf_dimensions(width as u32, height as u32);
                            }
                        }
                    }
                }
            }
        }
    });
}

/// Writes the latest mouse coordinates into the shared MMF header.
pub fn set_mmf_mouse_pos(x: i32, y: i32) {
    let Some(mmf_lock) = MMF_DATA.get() else {
        return;
    };
    if let Ok(mmfdata) = mmf_lock.read() {
        if let Some(header) = mmfdata.header {
            unsafe {
                let mouse_ptr = (header.Value as *mut u8).add(28);
                let data: &mut [u8] = from_raw_parts_mut(mouse_ptr, 8);
                data[0..4].copy_from_slice(&x.to_le_bytes());
                data[4..8].copy_from_slice(&y.to_le_bytes());
            }
        }
    }
}


///Sets the new dimensions in MMF and notifies the source via windows events.
pub fn set_mmf_dimensions(w: u32, h: u32) {
    let Some(mmf_lock) = MMF_DATA.get() else {
        return;
    };
    if let Ok(mmfdata) = mmf_lock.write() {
        if let Some(header) = mmfdata.header {
            let data: &mut [u8] =
                unsafe { from_raw_parts_mut(header.Value as *mut u8, HEADER_SIZE) };
            data[0..4].copy_from_slice(&w.to_le_bytes());
            data[4..8].copy_from_slice(&h.to_le_bytes());

            //Set resize event
            unsafe {
                SetEvent(mmfdata.resize_event).ok();
            }
        }
    }
}


//Simply pings the mutex in the blish fork, to check if it's still up and hasn't crashed.
pub fn is_blish_alive() -> bool {
    unsafe {
        match OpenMutexW(
            Threading::SYNCHRONIZATION_ACCESS_RIGHTS(0x00100000),
            false,
            w!("Global\\blish_isalive_mutex"),
        ) {
            Ok(handle) => {
                CloseHandle(handle).ok();
                true
            }
            Err(e) => {
                let err = e.code().0 as u32;
                match err {
                    2 | 123 => false,
                    5 => true,
                    _ => false,
                }
            }
        }
    }
}

pub fn cleanup_shutdown() {
    log::info!("Releasing Blish shared mapping and textures");
    BLISH_ALIVE.store(false, Ordering::Release);
    ACTIVE_TEXTURE_INDEX.store(0, Ordering::Release);
    if let Some(mmfdata) = MMF_DATA.get() {
        let mut mmfdata = mmfdata.write().unwrap();
        if let (Some(view), Some(_)) = (mmfdata.header, mmfdata.file_mapping) {
            unsafe {
                std::ptr::write_bytes(view.Value, 0, HEADER_SIZE);
            }
        }
        if let Some(view) = mmfdata.header.take() {
            unsafe {
                UnmapViewOfFile(view).ok();
            }
        }
        if let Some(hmap) = mmfdata.file_mapping.take() {
            unsafe {
                CloseHandle(hmap).ok();
            }
        }
        //mmfdata.height = 0;
        //mmfdata.width = 0;
        mmfdata.is_blish_alive = false;
        mmfdata.index = 0;
        mmfdata.addr1 = 0;
        mmfdata.addr2 = 0;
    }
    if let Some(state) = OVERLAY_STATE.get() {
        let mut lock = state.lock().unwrap();
        let state = lock.as_mut();
        if let Some(state) = state {
            state.shutdown();
        }
    }
}

fn open_header_mmf() -> Result<(MEMORY_MAPPED_VIEW_ADDRESS, HANDLE), ()> {
    unsafe {
        let wide_name: Vec<u16> = OsStr::new(HEADER_NAME)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let file_mapping =
            OpenFileMappingW(FILE_MAP_ALL_ACCESS.0, BOOL(0), PCWSTR(wide_name.as_ptr())).ok();
        if let Some(map) = file_mapping {
            let view = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, HEADER_SIZE);
            if view.Value != null_mut() {
                return Ok((view, map));
            }
            CloseHandle(map).ok();
        }
        Err(())
    }
}
