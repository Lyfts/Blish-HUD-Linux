use super::{
    manager::{BLISH_MANAGER, BlishManager},
    ui,
};
use crate::olibot;
use nexus::paths::get_addon_dir;
use std::{fs, sync::Mutex};

pub fn load() {
    let Some(blish_dir) = get_addon_dir("blish_hud")
        .ok()
        .or_else(|| olibot::get_dll_dir().map(|dir| dir.join("blish_hud")))
    else {
        log::error!("Failed to resolve Blish HUD addon directory");
        return;
    };

    if let Err(err) = fs::create_dir_all(&blish_dir) {
        log::warn!(
            "Failed to create Blish HUD directory {}: {err}",
            blish_dir.display()
        );
    }

    if BLISH_MANAGER
        .set(Mutex::new(BlishManager::new(blish_dir)))
        .is_err()
    {
        log::warn!("BLISH_MANAGER was already initialized");
    }

    ui::setup_ui();

    if let Some(manager) = BLISH_MANAGER.get() {
        if let Ok(mut mgr) = manager.lock() {
            if mgr.launch_on_startup() && mgr.exe_exists() {
                match mgr.launch() {
                    Ok(()) => log::info!("Blish HUD launched automatically on startup"),
                    Err(err) => log::error!("Failed to auto-launch Blish HUD on startup: {err}"),
                }
            }
        }
    }
}

pub fn unload() {
    let Some(manager) = BLISH_MANAGER.get() else {
        return;
    };

    if let Ok(mut mgr) = manager.lock() {
        if let Err(err) = mgr.stop() {
            log::error!("Failed to stop Blish HUD during unload: {err}");
        }
    }
}
