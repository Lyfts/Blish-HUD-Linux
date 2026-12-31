use std::mem::{self, size_of};
use windows::Win32::{
    Foundation::{BOOL, HWND, LPARAM},
    System::{
        LibraryLoader::GetModuleHandleA,
        ProcessStatus::{GetModuleInformation, MODULEINFO},
        Threading::{GetCurrentProcess, GetCurrentProcessId},
    },
    UI::{
        Input::KeyboardAndMouse::IsWindowEnabled,
        WindowsAndMessaging::{
            EnumWindows, GW_OWNER, GWL_EXSTYLE, GetParent, GetWindow, GetWindowLongPtrW,
            GetWindowThreadProcessId, IsWindowVisible, WS_EX_TOOLWINDOW,
        },
    },
};

///Returns the base address of the process memory.
///This returns the range (from, to) used to compute offsets
///and modify the program's memory.
pub fn get_base_addr_and_size() -> (usize, usize) {
    unsafe {
        let handle = GetModuleHandleA(None);
        if handle.is_err() {
            return (0, 0);
        }
        let handle = handle.unwrap();
        let mut modinfo: MODULEINFO = mem::zeroed();

        let ret = GetModuleInformation(
            GetCurrentProcess(),
            handle,
            &mut modinfo as *mut MODULEINFO,
            size_of::<MODULEINFO>() as u32,
        );
        if ret.is_err() {
            return (0, 0);
        }
        (modinfo.lpBaseOfDll as usize, modinfo.SizeOfImage as usize)
    }
}
///Gets the HWND of the window this DLL is attached to.
///There very well may be a better way to do this.
pub fn get_mainwindow_hwnd() -> Option<HWND> {
    unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let target_pid = GetCurrentProcessId();

            if pid == target_pid {
                let is_visible = IsWindowVisible(hwnd).as_bool();
                let is_enabled = IsWindowEnabled(hwnd).as_bool();
                let owner = GetWindow(hwnd, GW_OWNER);
                let parent = GetParent(hwnd);

                let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;

                if !is_visible || !is_enabled || (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
                    return true.into();
                }

                if owner.0 == 0 && parent.0 == 0 {
                    *(lparam.0 as *mut HWND) = hwnd;
                    return false.into();
                }
            }
        }
        true.into()
    }

    unsafe {
        let mut hwnd: HWND = HWND(0);
        EnumWindows(
            Some(enum_windows_proc),
            LPARAM(&mut hwnd as *mut _ as isize),
        )
        .ok();

        if hwnd.0 != 0 { Some(hwnd) } else { None }
    }
}
