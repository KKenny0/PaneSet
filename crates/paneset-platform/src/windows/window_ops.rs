use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use paneset_core::{WindowOp, WindowOpResult};
use paneset_protocol::{DisplayId, Rect, WindowId, WindowIdentity, WindowInfo};
use windows_sys::Win32::Foundation::{BOOL, ERROR_ACCESS_DENIED, GetLastError, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    HMONITOR, MONITOR_DEFAULTTONEAREST, MonitorFromRect, MonitorFromWindow,
};
use windows_sys::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BeginDeferWindowPos, DeferWindowPos, EndDeferWindowPos, EnumWindows, GW_OWNER, GWL_EXSTYLE,
    GWL_STYLE, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowLongPtrW,
    GetWindowPlacement, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindow, IsWindowVisible, IsZoomed, SW_MAXIMIZE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOZORDER, SetWindowPlacement, SetWindowPos, ShowWindow, WINDOWPLACEMENT, WS_CAPTION,
    WS_EX_TOOLWINDOW, WS_THICKFRAME,
};
use windows_sys::core::{GUID, HRESULT};

use super::displays;
use super::process_cache::ProcessCache;
use crate::PlatformError;

const CLSID_VIRTUAL_DESKTOP_MANAGER: GUID = GUID {
    data1: 0xAA50_9086,
    data2: 0x5CA9,
    data3: 0x4C25,
    data4: [0x8F, 0x95, 0x58, 0x9D, 0x3C, 0x07, 0xB4, 0x8A],
};

const IID_IVIRTUAL_DESKTOP_MANAGER: GUID = GUID {
    data1: 0xA5CD_92FF,
    data2: 0x29BE,
    data3: 0x454C,
    data4: [0x8D, 0x04, 0xD8, 0x28, 0x79, 0xFB, 0x3F, 0x1B],
};

#[repr(C)]
struct IVirtualDesktopManagerVtbl {
    query_interface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    is_window_on_current_virtual_desktop:
        unsafe extern "system" fn(*mut c_void, HWND, *mut BOOL) -> HRESULT,
}

#[repr(C)]
struct IVirtualDesktopManagerRaw {
    vtbl: *const IVirtualDesktopManagerVtbl,
}

struct VirtualDesktopGuard {
    ptr: *mut IVirtualDesktopManagerRaw,
}

const REGDB_E_CLASSNOTREG: HRESULT = 0x8004_0154u32 as i32;
static VDM_UNREGISTERED: AtomicBool = AtomicBool::new(false);

impl VirtualDesktopGuard {
    fn try_new() -> Option<Self> {
        if VDM_UNREGISTERED.load(Ordering::Relaxed) {
            return None;
        }
        unsafe {
            let _ = CoInitializeEx(ptr::null(), COINIT_MULTITHREADED as u32);
            let mut out: *mut c_void = ptr::null_mut();
            let hr = CoCreateInstance(
                &CLSID_VIRTUAL_DESKTOP_MANAGER,
                ptr::null_mut(),
                CLSCTX_INPROC_SERVER,
                &IID_IVIRTUAL_DESKTOP_MANAGER,
                &mut out,
            );
            if hr == 0 && !out.is_null() {
                Some(Self {
                    ptr: out.cast::<IVirtualDesktopManagerRaw>(),
                })
            } else {
                if hr == REGDB_E_CLASSNOTREG {
                    VDM_UNREGISTERED.store(true, Ordering::Relaxed);
                }
                None
            }
        }
    }

    fn is_on_current_desktop(&self, hwnd: HWND) -> bool {
        let mut current: BOOL = 0;
        let hr = unsafe {
            let vtbl = (*self.ptr).vtbl;
            ((*vtbl).is_window_on_current_virtual_desktop)(
                self.ptr.cast::<c_void>(),
                hwnd,
                &mut current,
            )
        };
        hr == 0 && current != 0
    }
}

impl Drop for VirtualDesktopGuard {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                let vtbl = (*self.ptr).vtbl;
                ((*vtbl).release)(self.ptr.cast::<c_void>());
            }
        }
    }
}

struct EnumCtx<'a> {
    cache: &'a ProcessCache,
    vdm: Option<VirtualDesktopGuard>,
    own_pid: u32,
    out: Vec<WindowInfo>,
}

pub fn list_windows(cache: &ProcessCache) -> Result<Vec<WindowInfo>, PlatformError> {
    let mut ctx = EnumCtx {
        cache,
        vdm: VirtualDesktopGuard::try_new(),
        own_pid: std::process::id(),
        out: Vec::new(),
    };
    let ok = unsafe {
        EnumWindows(
            Some(enum_window_proc),
            (&mut ctx as *mut EnumCtx<'_>) as LPARAM,
        )
    };
    if ok == 0 {
        return Err(PlatformError::OsError("EnumWindows 调用失败".into()));
    }
    Ok(ctx.out)
}

pub fn foreground_window() -> Option<WindowId> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() {
        None
    } else {
        Some(WindowId(hwnd as usize as u64))
    }
}

/// Applies a batch of window moves via `BeginDeferWindowPos` / `DeferWindowPos` /
/// `EndDeferWindowPos` so DWM composites the entire group in one frame, verifying post-batch
/// bounds and falling back to per-window `SetWindowPos` so UIPI elevated windows are detected.
pub fn apply_batch(ops: &[WindowOp]) -> Vec<WindowOpResult> {
    if ops.is_empty() {
        return Vec::new();
    }

    // Step 1: Unmaximize any maximized targets and wait briefly for !IsZoomed before measuring
    // non-client DWM frame insets.
    for op in ops {
        let hwnd = op.window_id.0 as usize as HWND;
        if op.unmaximize && unsafe { IsWindow(hwnd) != 0 && IsZoomed(hwnd) != 0 } {
            unsafe {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            for _ in 0..15 {
                if unsafe { IsZoomed(hwnd) } == 0 {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
    }

    // Step 2: Single atomic DeferWindowPos batch for normal windows.
    let mut batch_ok = false;
    let hdwp = unsafe { BeginDeferWindowPos(ops.len() as i32) };
    if !hdwp.is_null() {
        let mut current = hdwp;
        for op in ops {
            let hwnd = op.window_id.0 as usize as HWND;
            if unsafe { IsWindow(hwnd) } == 0 {
                continue;
            }
            let outer = compensate_frame(hwnd, op.target_bounds);
            let flags = SWP_NOACTIVATE | if op.raise { 0 } else { SWP_NOZORDER };
            let next = unsafe {
                DeferWindowPos(
                    current,
                    hwnd,
                    ptr::null_mut(),
                    outer.x,
                    outer.y,
                    outer.width,
                    outer.height,
                    flags,
                )
            };
            if next.is_null() {
                current = ptr::null_mut();
                break;
            }
            current = next;
        }
        if !current.is_null() && unsafe { EndDeferWindowPos(current) } != 0 {
            batch_ok = true;
        }
    }

    // Step 3: Verify each window's actual visible bounds; fall back per-window to SetWindowPos
    // on mismatch so UIPI elevated windows (ERROR_ACCESS_DENIED) are honestly caught.
    let mut results = Vec::with_capacity(ops.len());
    for op in ops {
        let hwnd = op.window_id.0 as usize as HWND;
        if unsafe { IsWindow(hwnd) } == 0 {
            results.push(WindowOpResult {
                window_id: op.window_id,
                success: false,
                elevated: false,
                message: "窗口已关闭。".into(),
            });
            continue;
        }

        let mut ok = batch_ok && visible_bounds(hwnd) == Some(op.target_bounds);
        let mut elevated = false;
        let mut err_msg = String::new();

        if !ok {
            let outer = compensate_frame(hwnd, op.target_bounds);
            let flags = SWP_NOACTIVATE | if op.raise { 0 } else { SWP_NOZORDER };
            if unsafe {
                SetWindowPos(
                    hwnd,
                    ptr::null_mut(),
                    outer.x,
                    outer.y,
                    outer.width,
                    outer.height,
                    flags,
                )
            } != 0
            {
                ok = true;
            } else {
                let code = unsafe { GetLastError() };
                elevated = code == ERROR_ACCESS_DENIED;
                err_msg = format!("SetWindowPos 失败 (Win32 error {code})");
            }
        }

        // Cross-DPI corrective pass if moving across monitors with different scaling.
        if ok && op.source_display != op.target_display {
            let src_dpi = displays::monitor_dpi(op.source_display.0 as usize as HMONITOR);
            let dst_dpi = displays::monitor_dpi(op.target_display.0 as usize as HMONITOR);
            if src_dpi != dst_dpi && visible_bounds(hwnd) != Some(op.target_bounds) {
                let outer = compensate_frame(hwnd, op.target_bounds);
                let _ = unsafe {
                    SetWindowPos(
                        hwnd,
                        ptr::null_mut(),
                        outer.x,
                        outer.y,
                        outer.width,
                        outer.height,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    )
                };
            }
        }

        // Restore maximized state via SetWindowPlacement to preserve rcNormalPosition.
        if ok && op.restore_maximized {
            let mut wp: WINDOWPLACEMENT = unsafe { std::mem::zeroed() };
            wp.length = size_of::<WINDOWPLACEMENT>() as u32;
            if unsafe { GetWindowPlacement(hwnd, &mut wp) } != 0 {
                if let Some(normal) = op.normal_bounds {
                    wp.rcNormalPosition = RECT {
                        left: normal.x,
                        top: normal.y,
                        right: normal.x + normal.width,
                        bottom: normal.y + normal.height,
                    };
                }
                wp.showCmd = SW_MAXIMIZE as u32;
                let _ = unsafe { SetWindowPlacement(hwnd, &wp) };
            } else {
                unsafe {
                    ShowWindow(hwnd, SW_MAXIMIZE);
                }
            }
        }

        results.push(WindowOpResult {
            window_id: op.window_id,
            success: ok,
            elevated,
            message: if ok { "已排布".into() } else { err_msg },
        });
    }
    results
}

fn compensate_frame(hwnd: HWND, target_visible: Rect) -> Rect {
    let Some(visible) = visible_bounds(hwnd) else {
        return target_visible;
    };
    let mut outer: RECT = unsafe { std::mem::zeroed() };
    if unsafe { GetWindowRect(hwnd, &mut outer) } == 0 {
        return target_visible;
    }
    let dx = visible.x - outer.left;
    let dy = visible.y - outer.top;
    let dw = (outer.right - outer.left) - visible.width;
    let dh = (outer.bottom - outer.top) - visible.height;
    Rect::new(
        target_visible.x - dx,
        target_visible.y - dy,
        target_visible.width + dw,
        target_visible.height + dh,
    )
}

fn visible_bounds(hwnd: HWND) -> Option<Rect> {
    let mut rect: RECT = unsafe { std::mem::zeroed() };
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&mut rect as *mut RECT).cast::<c_void>(),
            size_of::<RECT>() as u32,
        )
    };
    if hr == 0 {
        return Some(displays::rect_from_win32(rect));
    }
    if unsafe { GetWindowRect(hwnd, &mut rect) } != 0 {
        Some(displays::rect_from_win32(rect))
    } else {
        None
    }
}

fn normal_placement_bounds(hwnd: HWND) -> Option<Rect> {
    let mut wp: WINDOWPLACEMENT = unsafe { std::mem::zeroed() };
    wp.length = size_of::<WINDOWPLACEMENT>() as u32;
    if unsafe { GetWindowPlacement(hwnd, &mut wp) } != 0 {
        Some(displays::rect_from_win32(wp.rcNormalPosition))
    } else {
        None
    }
}

fn read_utf16<F: FnOnce(&mut [u16]) -> i32>(f: F) -> String {
    let mut buf = [0u16; 512];
    let len = f(&mut buf);
    if len <= 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())])
    }
}

unsafe extern "system" fn enum_window_proc(hwnd: HWND, data: LPARAM) -> BOOL {
    let ctx = unsafe { &mut *(data as *mut EnumCtx<'_>) };
    let mut pid: u32 = 0;
    let thread_id = unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid == 0 || pid == ctx.own_pid {
        return 1;
    }
    if unsafe { IsWindowVisible(hwnd) } == 0 {
        return 1;
    }
    let minimized = unsafe { IsIconic(hwnd) } != 0;
    if !unsafe { GetWindow(hwnd, GW_OWNER) }.is_null() {
        return 1;
    }
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32;
    let ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    if (style & WS_THICKFRAME) == 0 || (ex_style & WS_EX_TOOLWINDOW) != 0 {
        return 1;
    }
    let title =
        read_utf16(|buf| unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) });
    if title.trim().is_empty() {
        return 1;
    }
    let mut cloaked: i32 = 0;
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            (&mut cloaked as *mut i32).cast::<c_void>(),
            size_of::<i32>() as u32,
        )
    };
    if hr != 0 || cloaked != 0 {
        return 1;
    }
    if let Some(vdm) = &ctx.vdm
        && !vdm.is_on_current_desktop(hwnd)
    {
        return 1;
    }

    let normal_bounds = normal_placement_bounds(hwnd);
    let bounds = if minimized {
        match normal_bounds.or_else(|| visible_bounds(hwnd)) {
            Some(b) => b,
            None => return 1,
        }
    } else {
        let Some(b) = visible_bounds(hwnd) else {
            return 1;
        };
        b
    };

    let hmon = if minimized {
        if let Some(nb) = normal_bounds {
            let win_rect = RECT {
                left: nb.x,
                top: nb.y,
                right: nb.x + nb.width,
                bottom: nb.y + nb.height,
            };
            unsafe { MonitorFromRect(&win_rect, MONITOR_DEFAULTTONEAREST) }
        } else {
            unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) }
        }
    } else {
        unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) }
    };

    let maximized = !minimized && unsafe { IsZoomed(hwnd) } != 0;
    if !minimized && let Some(mon_info) = displays::monitor_info(hmon) {
        let mon_rect = displays::rect_from_win32(mon_info.rcMonitor);
        if !maximized
            && (style & WS_CAPTION) == 0
            && bounds.x <= mon_rect.x
            && bounds.y <= mon_rect.y
            && bounds.width >= mon_rect.width
            && bounds.height >= mon_rect.height
        {
            return 1;
        }
    }

    let Some(proc_info) = ctx.cache.identity(pid) else {
        return 1;
    };
    let class_name =
        read_utf16(|buf| unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) });

    ctx.out.push(WindowInfo {
        identity: WindowIdentity {
            id: WindowId(hwnd as usize as u64),
            pid,
            thread_id,
            started_ticks: proc_info.started_ticks,
            class_name,
            generation: 0,
        },
        app_name: proc_info.app_name,
        title,
        bounds,
        normal_bounds,
        display_id: DisplayId(hmon as usize as u64),
        maximized,
        minimized,
        elevated: proc_info.elevated,
        hidden_by_paneset: false,
    });
    1
}
