use std::mem::size_of;
use std::ptr;

use paneset_protocol::{DisplayArea, DisplayId, Rect};
use windows_sys::Win32::Foundation::{BOOL, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

use crate::PlatformError;

const MONITORINFOF_PRIMARY: u32 = 1;

pub fn list_displays() -> Result<Vec<DisplayArea>, PlatformError> {
    let mut monitors: Vec<HMONITOR> = Vec::new();
    let ok = unsafe {
        EnumDisplayMonitors(
            ptr::null_mut(),
            ptr::null(),
            Some(enum_monitor_proc),
            (&mut monitors as *mut Vec<HMONITOR>) as LPARAM,
        )
    };
    if ok == 0 {
        return Err(PlatformError::OsError(
            "EnumDisplayMonitors 调用失败".into(),
        ));
    }

    let mut displays = Vec::with_capacity(monitors.len());
    for hmon in monitors {
        let Some(info) = monitor_info(hmon) else {
            continue;
        };
        let is_primary = (info.dwFlags & MONITORINFOF_PRIMARY) != 0;
        let scale_factor = monitor_dpi(hmon) as f64 / 96.0;
        displays.push(DisplayArea {
            id: DisplayId(hmon as usize as u64),
            name: String::new(),
            work_area: rect_from_win32(info.rcWork),
            bounds: rect_from_win32(info.rcMonitor),
            scale_factor,
            is_primary,
        });
    }

    displays.sort_by(|a, b| {
        b.is_primary
            .cmp(&a.is_primary)
            .then(a.bounds.x.cmp(&b.bounds.x))
            .then(a.bounds.y.cmp(&b.bounds.y))
    });
    for (idx, d) in displays.iter_mut().enumerate() {
        d.name = if d.is_primary {
            format!("显示器 {}（主屏）", idx + 1)
        } else {
            format!("显示器 {}", idx + 1)
        };
    }

    Ok(displays)
}

pub fn monitor_info(hmon: HMONITOR) -> Option<MONITORINFO> {
    let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<MONITORINFO>() as u32;
    let ok = unsafe { GetMonitorInfoW(hmon, &mut info) };
    (ok != 0).then_some(info)
}

pub fn monitor_dpi(hmon: HMONITOR) -> u32 {
    let mut dpi_x: u32 = 96;
    let mut dpi_y: u32 = 96;
    let hr = unsafe { GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
    if hr == 0 && dpi_x > 0 { dpi_x } else { 96 }
}

pub fn rect_from_win32(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

unsafe extern "system" fn enum_monitor_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let list = unsafe { &mut *(data as *mut Vec<HMONITOR>) };
    list.push(hmon);
    1
}
