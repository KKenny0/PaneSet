use std::ffi::c_void;
use std::mem::size_of;

use paneset_core::WindowOpResult;
use paneset_protocol::{HiddenWindowRecord, HideMethod, WindowId};
use windows_sys::Win32::Foundation::{BOOL, HWND};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowThreadProcessId, IsWindow, IsWindowVisible, SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow,
};

use crate::HideResult;

const WCA_CLOAK: u32 = 17;

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut c_void,
    cb_data: usize,
}

type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> BOOL;

fn resolve_set_window_composition_attribute() -> Option<SetWindowCompositionAttributeFn> {
    let module_name: Vec<u16> = "user32.dll\0".encode_utf16().collect();
    let module = unsafe { GetModuleHandleW(module_name.as_ptr()) };
    if module.is_null() {
        return None;
    }
    let proc = unsafe {
        GetProcAddress(
            module,
            c"SetWindowCompositionAttribute".as_ptr().cast::<u8>(),
        )
    }?;
    Some(unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, SetWindowCompositionAttributeFn>(
            proc,
        )
    })
}

fn is_window_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: i32 = 0;
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            (&mut cloaked as *mut i32).cast::<c_void>(),
            size_of::<i32>() as u32,
        )
    };
    hr == 0 && cloaked != 0
}

pub fn probe_cloak_available() -> bool {
    resolve_set_window_composition_attribute().is_some()
}

pub fn set_window_cloaked(hwnd: HWND, cloak: bool) -> bool {
    let Some(func) = resolve_set_window_composition_attribute() else {
        return false;
    };
    let mut flag: u32 = if cloak { 1 } else { 0 };
    let mut data = WindowCompositionAttribData {
        attrib: WCA_CLOAK,
        pv_data: (&mut flag as *mut u32).cast::<c_void>(),
        cb_data: size_of::<u32>(),
    };
    unsafe { func(hwnd, &mut data) != 0 }
}

pub fn hide_windows(window_ids: &[WindowId], use_cloak: bool) -> Vec<HideResult> {
    window_ids
        .iter()
        .map(|&id| {
            let hwnd = id.0 as usize as HWND;
            if unsafe { IsWindow(hwnd) } == 0 {
                return HideResult {
                    window_id: id,
                    record: None,
                    success: false,
                    message: "窗口已关闭或无效。".into(),
                };
            }
            let mut pid: u32 = 0;
            unsafe {
                GetWindowThreadProcessId(hwnd, &mut pid);
            }
            if use_cloak && set_window_cloaked(hwnd, true) && is_window_cloaked(hwnd) {
                return HideResult {
                    window_id: id,
                    record: Some(HiddenWindowRecord {
                        window_id: id,
                        pid,
                        restore_bounds: None,
                        method: HideMethod::WinCloak,
                    }),
                    success: true,
                    message: "已通过 WCA_CLOAK 隐藏".into(),
                };
            }
            unsafe {
                ShowWindow(hwnd, SW_HIDE);
            }
            let ok = unsafe { IsWindowVisible(hwnd) == 0 };
            HideResult {
                window_id: id,
                record: ok.then_some(HiddenWindowRecord {
                    window_id: id,
                    pid,
                    restore_bounds: None,
                    method: HideMethod::WinShowHide,
                }),
                success: ok,
                message: if ok {
                    "已降级通过 SW_HIDE 隐藏".into()
                } else {
                    "隐藏窗口失败（可能为提权窗口或被系统拒绝）".into()
                },
            }
        })
        .collect()
}

pub fn unhide_windows(records: &[HiddenWindowRecord]) -> Vec<WindowOpResult> {
    records
        .iter()
        .map(|rec| {
            let hwnd = rec.window_id.0 as usize as HWND;
            if unsafe { IsWindow(hwnd) } == 0 {
                return WindowOpResult {
                    window_id: rec.window_id,
                    success: false,
                    elevated: false,
                    message: "窗口已关闭。".into(),
                };
            }
            let ok = match rec.method {
                HideMethod::WinCloak => {
                    set_window_cloaked(hwnd, false)
                        || unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) != 0 }
                }
                _ => {
                    unsafe {
                        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    }
                    true
                }
            };
            WindowOpResult {
                window_id: rec.window_id,
                success: ok,
                elevated: false,
                message: if ok {
                    "已恢复显示".into()
                } else {
                    "恢复显示失败".into()
                },
            }
        })
        .collect()
}
