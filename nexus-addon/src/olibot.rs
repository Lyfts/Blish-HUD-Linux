/// The code of module "olibot" was written by Olivier Fortier ("0l1b0t") and is licensed under the Apache 2.0 license.
/// Source: https://github.com/OlivierFortier/external-dx11-overlay/blob/f39f810176c44bb19be54891fc8037f2844d0dfe/nexus_integration/src/init.rs | Lines 19-25

use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HMODULE},
        System::LibraryLoader::{
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
            GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            GetModuleFileNameW,
            GetModuleHandleExW,
        },
    },
    core::PCWSTR,
};

fn get_hmodule() -> Option<HMODULE> {
    let mut hmodule = HMODULE::default();
    let res = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
                | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR(get_hinstance as *const () as *const u16),
            &mut hmodule,
        )
    };
    res.ok().map(|()| hmodule)
}

/// Returns the addon DLL's HMODULE and casts it into HINSTANCE.
/// On modern systems, HMODULE is pretty much the same as HINSTANCE, and can be safely cast.
pub fn get_hinstance() -> HINSTANCE {
    get_hmodule().map(HMODULE::into).unwrap_or_default()
}

/// Returns the directory containing this addon DLL as a fallback if Nexus paths are unavailable.
pub fn get_dll_dir() -> Option<PathBuf> {
    let hmodule = get_hmodule()?;
    let mut buf = vec![0u16; 1024];
    loop {
        let len = unsafe { GetModuleFileNameW(hmodule, &mut buf) } as usize;
        if len == 0 {
            return None;
        }
        if len < buf.len() {
            let path = PathBuf::from(OsString::from_wide(&buf[..len]));
            return path.parent().map(|p| p.to_path_buf());
        }
        if buf.len() >= 32768 {
            return None;
        }
        buf.resize(buf.len() * 2, 0);
    }
}
