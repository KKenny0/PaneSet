use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use paneset_core::{SyncScrollStrategy, WindowOp, WindowOpResult};
use paneset_protocol::{DisplayId, Rect, WindowId, WindowIdentity, WindowInfo};
use windows_sys::Win32::Foundation::{
    BOOL, ERROR_ACCESS_DENIED, GetLastError, HWND, LPARAM, POINT, RECT, WPARAM,
};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    ClientToScreen, HMONITOR, MONITOR_DEFAULTTONEAREST, MonitorFromRect, MonitorFromWindow,
    ScreenToClient,
};
use windows_sys::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BeginDeferWindowPos, CWP_SKIPDISABLED, CWP_SKIPINVISIBLE, CWP_SKIPTRANSPARENT,
    ChildWindowFromPointEx, DeferWindowPos, EndDeferWindowPos, EnumWindows, GW_HWNDNEXT, GW_OWNER,
    GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetClientRect, GetForegroundWindow, GetWindow,
    GetWindowLongPtrW, GetWindowPlacement, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
    IsIconic, IsWindow, IsWindowVisible, IsZoomed, PostMessageW, SW_MAXIMIZE, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPlacement, SetWindowPos,
    ShowWindow, WINDOWPLACEMENT, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WS_CAPTION, WS_EX_TOOLWINDOW,
    WS_THICKFRAME,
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

pub struct ComApartment(std::marker::PhantomData<*mut ()>);

impl ComApartment {
    pub fn enter_mta() -> Option<Self> {
        let hr = unsafe { CoInitializeEx(ptr::null(), COINIT_MULTITHREADED as u32) };
        (hr >= 0).then(|| Self(std::marker::PhantomData))
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

struct VirtualDesktopGuard {
    ptr: *mut IVirtualDesktopManagerRaw,
    _apartment: Option<ComApartment>,
}

const REGDB_E_CLASSNOTREG: HRESULT = 0x8004_0154u32 as i32;
static VDM_UNREGISTERED: AtomicBool = AtomicBool::new(false);

impl VirtualDesktopGuard {
    fn try_new() -> Option<Self> {
        if VDM_UNREGISTERED.load(Ordering::Relaxed) {
            return None;
        }
        unsafe {
            let apartment = ComApartment::enter_mta();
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
                    _apartment: apartment,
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

#[derive(Clone, Copy)]
pub enum BoundsMode {
    Visible,
    HudOrder,
    Stage,
}

struct EnumCtx<'a> {
    mode: BoundsMode,
    cache: &'a ProcessCache,
    vdm: Option<VirtualDesktopGuard>,
    own_pid: u32,
    out: Vec<WindowInfo>,
}

pub fn list_windows(
    cache: &ProcessCache,
    mode: BoundsMode,
) -> Result<Vec<WindowInfo>, PlatformError> {
    let mut ctx = EnumCtx {
        mode,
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

        if ops.len() == 1 {
            let actual = visible_bounds(hwnd);
            let maximized = unsafe { IsZoomed(hwnd) != 0 };
            // 贴靠窗口的还原位置可能与可见边框不同，仅在恢复最大化时校验还原位置。
            let normal_matches = !op.restore_maximized
                || op.normal_bounds.is_none()
                || normal_placement_bounds(hwnd) == op.normal_bounds;
            let matches = actual == Some(op.target_bounds)
                && maximized == op.restore_maximized
                && normal_matches;
            if ok && !matches {
                ok = false;
                err_msg = "窗口位置、大小或显示状态与目标不符。".into();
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

/// Low-latency single-batch `DeferWindowPos` path for 60 fps interactive Vernier Gutter resize.
/// Skips per-window readback retries unless the batch commit itself fails.
pub fn apply_batch_fast(ops: &[WindowOp]) -> Vec<WindowOpResult> {
    if ops.is_empty() {
        return Vec::new();
    }
    let hdwp = unsafe { BeginDeferWindowPos(ops.len() as i32) };
    if !hdwp.is_null() {
        let mut current = hdwp;
        for op in ops {
            let hwnd = op.window_id.0 as usize as HWND;
            if unsafe { IsWindow(hwnd) } == 0 {
                continue;
            }
            let outer = compensate_frame(hwnd, op.target_bounds);
            let next = unsafe {
                DeferWindowPos(
                    current,
                    hwnd,
                    ptr::null_mut(),
                    outer.x,
                    outer.y,
                    outer.width,
                    outer.height,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                )
            };
            if next.is_null() {
                current = ptr::null_mut();
                break;
            }
            current = next;
        }
        if !current.is_null() && unsafe { EndDeferWindowPos(current) } != 0 {
            return ops
                .iter()
                .map(|op| WindowOpResult {
                    window_id: op.window_id,
                    success: true,
                    elevated: false,
                    message: "已联动缩放".into(),
                })
                .collect();
        }
    }
    apply_batch(ops)
}

/// Raises `followers` directly behind `leader` in Z-order using `SWP_NOACTIVATE` without stealing
/// keyboard focus. Skips Win32 calls if followers are already immediately behind `leader`.
pub fn raise_behind(leader: WindowId, followers: &[WindowId]) -> Vec<WindowOpResult> {
    let leader_hwnd = leader.0 as usize as HWND;
    if followers.is_empty() || unsafe { IsWindow(leader_hwnd) == 0 || IsIconic(leader_hwnd) != 0 } {
        return Vec::new();
    }

    let valid_followers: Vec<(WindowId, HWND)> = followers
        .iter()
        .filter_map(|&id| {
            let hwnd = id.0 as usize as HWND;
            if hwnd != leader_hwnd
                && unsafe {
                    IsWindow(hwnd) != 0 && IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0
                }
            {
                Some((id, hwnd))
            } else {
                None
            }
        })
        .collect();

    if valid_followers.is_empty() {
        return Vec::new();
    }

    // Fast pre-check: if every follower is already immediately behind the previous window in Z-order
    // (ignoring invisible and tool windows), avoid issuing redundant SetWindowPos calls.
    if is_z_chain_in_order(leader_hwnd, &valid_followers) {
        return valid_followers
            .iter()
            .map(|&(id, _)| WindowOpResult {
                window_id: id,
                success: true,
                elevated: false,
                message: "已在同层".into(),
            })
            .collect();
    }

    let mut batch_ok = false;
    let hdwp = unsafe { BeginDeferWindowPos(valid_followers.len() as i32) };
    if !hdwp.is_null() {
        let mut current = hdwp;
        let mut insert_after = leader_hwnd;
        for &(_, hwnd) in &valid_followers {
            let next = unsafe {
                DeferWindowPos(
                    current,
                    hwnd,
                    insert_after,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                )
            };
            if next.is_null() {
                current = ptr::null_mut();
                break;
            }
            current = next;
            insert_after = hwnd;
        }
        if !current.is_null() && unsafe { EndDeferWindowPos(current) } != 0 {
            batch_ok = true;
        }
    }

    if batch_ok {
        return valid_followers
            .iter()
            .map(|&(id, _)| WindowOpResult {
                window_id: id,
                success: true,
                elevated: false,
                message: "已同组同浮".into(),
            })
            .collect();
    }

    let mut results = Vec::with_capacity(valid_followers.len());
    let mut insert_after = leader_hwnd;
    for &(id, hwnd) in &valid_followers {
        let ok = unsafe {
            SetWindowPos(
                hwnd,
                insert_after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            ) != 0
        };
        if ok {
            insert_after = hwnd;
            results.push(WindowOpResult {
                window_id: id,
                success: true,
                elevated: false,
                message: "已同组同浮".into(),
            });
        } else {
            let code = unsafe { GetLastError() };
            results.push(WindowOpResult {
                window_id: id,
                success: false,
                elevated: code == ERROR_ACCESS_DENIED,
                message: format!("同组同浮失败 (Win32 error {code})"),
            });
        }
    }
    results
}

fn is_z_chain_in_order(leader: HWND, followers: &[(WindowId, HWND)]) -> bool {
    let mut cursor = leader;
    for &(_, expected) in followers {
        let mut next = unsafe { GetWindow(cursor, GW_HWNDNEXT) };
        while !next.is_null() {
            if next == expected {
                break;
            }
            let visible = unsafe { IsWindowVisible(next) != 0 };
            let ex_style = unsafe { GetWindowLongPtrW(next, GWL_EXSTYLE) } as u32;
            let is_tool = (ex_style & WS_EX_TOOLWINDOW) != 0;
            if visible && !is_tool {
                return false;
            }
            next = unsafe { GetWindow(next, GW_HWNDNEXT) };
        }
        if next != expected {
            return false;
        }
        cursor = expected;
    }
    true
}

/// Delivers a non-activating mouse-wheel message to an unfocused window via `PostMessageW`.
pub fn send_unfocused_wheel(
    target: WindowId,
    delta: i16,
    horizontal: bool,
    strategy: SyncScrollStrategy,
) -> Result<(), PlatformError> {
    let hwnd = target.0 as usize as HWND;
    if unsafe { IsWindow(hwnd) == 0 || IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 } {
        return Err(PlatformError::OsError("目标窗口不可见或已最小化".into()));
    }
    let mut client: RECT = unsafe { std::mem::zeroed() };
    if unsafe { GetClientRect(hwnd, &mut client) } == 0 {
        return Err(PlatformError::OsError("GetClientRect 失败".into()));
    }
    let mut center_screen = POINT {
        x: (client.left + client.right) / 2,
        y: (client.top + client.bottom) / 2,
    };
    if unsafe { ClientToScreen(hwnd, &mut center_screen) } == 0 {
        return Err(PlatformError::OsError("ClientToScreen 失败".into()));
    }

    let dest = match strategy {
        SyncScrollStrategy::TopLevel => hwnd,
        SyncScrollStrategy::ChildAtCenter => deepest_child_at_screen_point(hwnd, center_screen),
    };

    let msg = if horizontal {
        WM_MOUSEHWHEEL
    } else {
        WM_MOUSEWHEEL
    };
    let wparam: WPARAM = ((delta as u16) as usize) << 16;
    let lparam: LPARAM = (((center_screen.y as i16 as u16) as isize) << 16)
        | ((center_screen.x as i16 as u16) as isize);

    let ok = unsafe { PostMessageW(dest, msg, wparam, lparam) };
    if ok == 0 {
        let code = unsafe { GetLastError() };
        if code == ERROR_ACCESS_DENIED {
            return Err(PlatformError::PermissionDenied(
                "目标窗口受 UIPI 提权保护，拒绝接收滚动消息".into(),
            ));
        }
        return Err(PlatformError::OsError(format!(
            "PostMessageW 失败 (Win32 error {code})"
        )));
    }
    Ok(())
}

/// Resolves the deepest visible child HWND under `screen_pt` (e.g. `Chrome_RenderWidgetHostHWND`
/// inside Chromium/Edge, or `Edit`/`RichEditD2DPT` inside Notepad).
pub fn deepest_child_at_screen_point(root: HWND, screen_pt: POINT) -> HWND {
    let mut current = root;
    let flags = CWP_SKIPINVISIBLE | CWP_SKIPDISABLED | CWP_SKIPTRANSPARENT;
    for _ in 0..8 {
        let mut local = screen_pt;
        if unsafe { ScreenToClient(current, &mut local) } == 0 {
            break;
        }
        let child = unsafe { ChildWindowFromPointEx(current, local, flags) };
        if child.is_null() || child == current {
            break;
        }
        current = child;
    }
    current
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
    outer_bounds(hwnd)
}

fn outer_bounds(hwnd: HWND) -> Option<Rect> {
    let mut rect = unsafe { std::mem::zeroed() };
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
    let stage = matches!(ctx.mode, BoundsMode::Stage);
    if !stage && !unsafe { GetWindow(hwnd, GW_OWNER) }.is_null() {
        return 1;
    }
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32;
    let ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    if (style & WS_THICKFRAME == 0 && !(stage && style & WS_CAPTION == WS_CAPTION))
        || ex_style & WS_EX_TOOLWINDOW != 0
    {
        return 1;
    }
    let title =
        read_utf16(|buf| unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) });
    if title.trim().is_empty() && !(stage && style & WS_CAPTION == WS_CAPTION) {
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
        let rect = match ctx.mode {
            BoundsMode::HudOrder if style & WS_CAPTION != 0 => outer_bounds(hwnd),
            _ => visible_bounds(hwnd),
        };
        let Some(b) = rect else {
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

    let proc_info = match ctx.cache.identity(pid) {
        Some(info) => info,
        None if stage => super::process_cache::CachedProcess {
            started_ticks: 0,
            app_name: String::new(),
            elevated: true,
        },
        None => return 1,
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
