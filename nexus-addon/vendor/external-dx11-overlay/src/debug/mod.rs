use crate::ui::OVERLAY_STATE;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::thread::sleep;
use std::time::Duration;
use windows::Win32::{
    Foundation::CloseHandle,
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
        Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess},
    },
};

//Anything related to debugging should be added here, then toggled with a keybind.
pub struct DebugFeatures {
    pub rendering_enabled: AtomicBool,
}

pub static DEBUG_FEATURES: DebugFeatures = DebugFeatures {
    rendering_enabled: AtomicBool::new(true),
};

//Prints a bunch of debug info.
pub fn dump_debug_data() {
    log::info!("------PRINTING DEBUG DATA------");

    log::info!("Overlay State:");
    if let Some(state) = OVERLAY_STATE.get() {
        match state.lock() {
            Ok(state_lock_opt) => {
                if let Some(state_lock) = state_lock_opt.as_ref() {
                    log::info!("  Width: {}", state_lock.width);
                    log::info!("  Height: {}", state_lock.height);
                } else {
                    log::info!("  OVERLAY_STATE is empty (None).");
                }
            }
            Err(e) => {
                log::error!("  Failed to lock OVERLAY_STATE: {}", e);
            }
        }
    } else {
        log::info!("  OVERLAY_STATE is not initialized.");
    }

    log::info!("-------------------------------");
}

pub fn restart_blish() {
    log::info!("Restarting blish");
    std::thread::spawn(|| {
        kill_process_by_name("Blish HUD.exe");
        sleep(Duration::from_millis(1000));
        if let Err(e) = Command::new("addons/LOADER_public/Blish.HUD.1.2.0/Blish HUD.exe")
            .creation_flags(0x08000000)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            log::error!("Failed to spawn Blish HUD: {}", e);
        }
    });
}

fn kill_process_by_name(target: &str) {
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            log::error!("CreateToolhelp32Snapshot failed");
            return;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };

        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let exe_name = String::from_utf16_lossy(
                    &entry.szExeFile[..entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(0)],
                );

                if exe_name.eq_ignore_ascii_case(target) {
                    // Open process with terminate rights
                    let h_process = OpenProcess(PROCESS_TERMINATE, false, entry.th32ProcessID);
                    if let Ok(handle) = h_process {
                        TerminateProcess(handle, 1).ok();
                        CloseHandle(handle).ok();
                        println!("Terminated {}", exe_name);
                    } else {
                        println!("Failed to open {}", exe_name);
                    }
                }

                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }

        CloseHandle(snapshot).ok();
    }
}
