//! Resolve the target application basename only when a local profile or history is enabled.
//! Window titles, full process paths and command lines are never stored.
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND},
    System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::WindowsAndMessaging::{
        GetClassNameW, GetWindowLongPtrW, GetWindowThreadProcessId, ES_PASSWORD, GWL_STYLE,
    },
};

/// Skip recording text history for native password EDIT controls. Other apps
/// may use private rendering, so this is not a universal password detector.
pub(crate) fn native_password_field(hwnd: HWND) -> bool {
    if hwnd == 0 {
        return false;
    }
    unsafe {
        let mut class = [0u16; 64];
        let n = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        n > 0
            && String::from_utf16_lossy(&class[..n as usize]).eq_ignore_ascii_case("Edit")
            && (GetWindowLongPtrW(hwnd, GWL_STYLE) & ES_PASSWORD as isize) != 0
    }
}

pub(crate) fn executable_basename(hwnd: HWND) -> Option<String> {
    if hwnd == 0 {
        return None;
    }
    unsafe {
        let mut pid = 0u32;
        if GetWindowThreadProcessId(hwnd, &mut pid) == 0 || pid == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process == 0 {
            return None;
        }
        let mut path = vec![0u16; 32768];
        let mut count = path.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut count);
        CloseHandle(process);
        if ok == 0 || count == 0 || count as usize > path.len() {
            return None;
        }
        crate::history::app_basename(&String::from_utf16_lossy(&path[..count as usize]))
    }
}
