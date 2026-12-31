use paneset_core::{WindowOp, WindowOpResult};
use paneset_protocol::{
    DisplayArea, DisplayId, HiddenWindowRecord, HideMethod, Point, Rect, WindowId, WindowIdentity,
    WindowInfo,
};

use super::ffi;
use crate::{HideResult, PlatformError};

#[derive(Default)]
pub struct ProcessCache;

impl ProcessCache {
    pub fn started_ticks(&self, pid: u32) -> i64 {
        ffi::pid_start_ticks(pid)
    }
}

pub fn list_windows(
    cache: &ProcessCache,
    displays: &[DisplayArea],
) -> Result<Vec<WindowInfo>, PlatformError> {
    let options = ffi::kCGWindowListOptionOnScreenOnly | ffi::kCGWindowListExcludeDesktopElements;
    let raw_array = unsafe { ffi::CGWindowListCopyWindowInfo(options, 0) };
    let Some(array) = (unsafe { ffi::CfOwned::from_raw(raw_array) }) else {
        return Ok(Vec::new());
    };

    let own_pid = std::process::id();
    let count = unsafe { ffi::CFArrayGetCount(array.as_ptr()) };
    let mut out = Vec::new();
    let trusted = ffi::is_accessibility_trusted();

    for idx in 0..count {
        let dict =
            unsafe { ffi::CFArrayGetValueAtIndex(array.as_ptr(), idx) as ffi::CFDictionaryRef };
        if dict.is_null() {
            continue;
        }
        let layer = unsafe { ffi::dict_get_i64(dict, "kCGWindowLayer") }.unwrap_or(-1);
        if layer != 0 {
            continue;
        }
        let pid = unsafe { ffi::dict_get_i64(dict, "kCGWindowOwnerPID") }.unwrap_or(0) as u32;
        if pid == 0 || pid == own_pid {
            continue;
        }
        let win_num = unsafe { ffi::dict_get_i64(dict, "kCGWindowNumber") }.unwrap_or(0) as u64;
        if win_num == 0 {
            continue;
        }
        let Some(cg_rect) = (unsafe { ffi::dict_get_rect(dict, "kCGWindowBounds") }) else {
            continue;
        };
        let bounds = Rect::new(
            cg_rect.origin.x.round() as i32,
            cg_rect.origin.y.round() as i32,
            cg_rect.size.width.round() as i32,
            cg_rect.size.height.round() as i32,
        );
        // Skip tiny utility/status surfaces
        if bounds.width < 120 || bounds.height < 80 {
            continue;
        }

        let app_name = unsafe { ffi::dict_get_string(dict, "kCGWindowOwnerName") }
            .unwrap_or_else(|| format!("PID {pid}"));
        let mut title = unsafe { ffi::dict_get_string(dict, "kCGWindowName") }.unwrap_or_default();
        // macOS 15+/26 redacts kCGWindowName without Screen Recording; fall back to AXTitle when trusted.
        if title.is_empty()
            && trusted
            && let Some(ax_title) = ax_window_title(pid, win_num as u32)
        {
            title = ax_title;
        }
        if title.is_empty() {
            title = app_name.clone();
        }

        let display_id = display_for_rect(bounds, displays);
        let started_ticks = cache.started_ticks(pid);

        out.push(WindowInfo {
            identity: WindowIdentity {
                id: WindowId(win_num),
                pid,
                thread_id: 0,
                started_ticks,
                class_name: app_name.clone(),
                generation: 0,
            },
            app_name,
            title,
            bounds,
            normal_bounds: None,
            display_id,
            maximized: false,
            minimized: false,
            elevated: false,
            hidden_by_paneset: false,
        });
    }

    Ok(out)
}

pub fn foreground_window() -> Option<WindowId> {
    if !ffi::is_accessibility_trusted() {
        return None;
    }
    let sys_raw = unsafe { ffi::AXUIElementCreateSystemWide() };
    let sys = unsafe { ffi::CfOwned::from_raw(sys_raw) }?;
    let app = ffi::ax_copy_attr(sys.as_mut_ptr(), "AXFocusedApplication")?;
    let win = ffi::ax_copy_attr(app.as_mut_ptr(), "AXFocusedWindow")?;
    ffi::ax_get_window_id(win.as_mut_ptr()).map(|id| WindowId(id as u64))
}

pub fn apply_batch(ops: &[WindowOp]) -> Vec<WindowOpResult> {
    if !ffi::is_accessibility_trusted() {
        return ops
            .iter()
            .map(|op| WindowOpResult {
                window_id: op.window_id,
                success: false,
                elevated: false,
                message: "缺少 macOS 辅助功能（Accessibility）权限，请在系统设置中允许 PaneSet 控制窗口。".into(),
            })
            .collect();
    }

    let mut results = Vec::with_capacity(ops.len());
    for op in ops {
        let Some(ax_win) = find_ax_window(op.pid, op.window_id.0 as u32) else {
            results.push(WindowOpResult {
                window_id: op.window_id,
                success: false,
                elevated: false,
                message: "未能通过 AXUIElement 定位该窗口，窗口可能已关闭。".into(),
            });
            continue;
        };

        let same_size = op.target_bounds.width == op.current_bounds.width
            && op.target_bounds.height == op.current_bounds.height;
        let cross_display = op.source_display != op.target_display;

        let err_pos = ffi::ax_set_point(
            ax_win.as_mut_ptr(),
            "AXPosition",
            op.target_bounds.x as f64,
            op.target_bounds.y as f64,
        );
        let mut err_size = ffi::kAXErrorSuccess;
        if !same_size {
            err_size = ffi::ax_set_size(
                ax_win.as_mut_ptr(),
                "AXSize",
                op.target_bounds.width as f64,
                op.target_bounds.height as f64,
            );
            if cross_display {
                let _ = ffi::ax_set_point(
                    ax_win.as_mut_ptr(),
                    "AXPosition",
                    op.target_bounds.x as f64,
                    op.target_bounds.y as f64,
                );
            }
        }
        if op.raise {
            let _ = ffi::ax_perform_action(ax_win.as_mut_ptr(), "AXRaise");
        }

        let ok = err_pos == ffi::kAXErrorSuccess && err_size == ffi::kAXErrorSuccess;
        results.push(WindowOpResult {
            window_id: op.window_id,
            success: ok,
            elevated: false,
            message: if ok {
                "已排布".into()
            } else {
                format!("AX 调整失败 (pos={err_pos}, size={err_size})")
            },
        });
    }
    results
}

pub fn raise_behind(
    cache: &ProcessCache,
    displays: &[DisplayArea],
    leader: WindowId,
    followers: &[WindowId],
) -> Vec<WindowOpResult> {
    if !ffi::is_accessibility_trusted() || followers.is_empty() {
        return Vec::new();
    }
    let live = list_windows(cache, displays).unwrap_or_default();
    let mut results = Vec::with_capacity(followers.len());
    for &id in followers {
        let Some(win) = live.iter().find(|w| w.identity.id == id) else {
            continue;
        };
        if let Some(ax_win) = find_ax_window(win.identity.pid, id.0 as u32) {
            let err = ffi::ax_perform_action(ax_win.as_mut_ptr(), "AXRaise");
            results.push(WindowOpResult {
                window_id: id,
                success: err == ffi::kAXErrorSuccess,
                elevated: false,
                message: if err == ffi::kAXErrorSuccess {
                    "已同组同浮".into()
                } else {
                    format!("AXRaise 失败 ({err})")
                },
            });
        }
    }
    if let Some(leader_win) = live.iter().find(|w| w.identity.id == leader)
        && let Some(ax_leader) = find_ax_window(leader_win.identity.pid, leader.0 as u32)
    {
        let _ = ffi::ax_perform_action(ax_leader.as_mut_ptr(), "AXRaise");
    }
    results
}

/// Parks non-active windows at the bottom-right 1px corner of the primary display (AeroSpace
/// no-SIP model) and records exact restore bounds for crash-safe recovery.
pub fn hide_windows(
    cache: &ProcessCache,
    displays: &[DisplayArea],
    window_ids: &[WindowId],
) -> Vec<HideResult> {
    if !ffi::is_accessibility_trusted() {
        return window_ids
            .iter()
            .map(|&id| HideResult {
                window_id: id,
                record: None,
                success: false,
                message: "缺少 macOS 辅助功能权限，无法停泊窗口。".into(),
            })
            .collect();
    }

    let primary = displays
        .iter()
        .find(|d| d.is_primary)
        .or_else(|| displays.first());
    let Some(primary) = primary else {
        return window_ids
            .iter()
            .map(|&id| HideResult {
                window_id: id,
                record: None,
                success: false,
                message: "未找到可用主显示器。".into(),
            })
            .collect();
    };
    let park_x = (primary.bounds.right() - 1) as f64;
    let park_y = (primary.bounds.bottom() - 1) as f64;

    let live = list_windows(cache, displays).unwrap_or_default();
    window_ids
        .iter()
        .map(|&id| {
            let Some(win) = live.iter().find(|w| w.identity.id == id) else {
                return HideResult {
                    window_id: id,
                    record: None,
                    success: false,
                    message: "窗口不存在或已关闭。".into(),
                };
            };
            let Some(ax_win) = find_ax_window(win.identity.pid, id.0 as u32) else {
                return HideResult {
                    window_id: id,
                    record: None,
                    success: false,
                    message: "无法通过 AXUIElement 定位窗口。".into(),
                };
            };
            let err = ffi::ax_set_point(ax_win.as_mut_ptr(), "AXPosition", park_x, park_y);
            if err == ffi::kAXErrorSuccess {
                HideResult {
                    window_id: id,
                    record: Some(HiddenWindowRecord {
                        window_id: id,
                        pid: win.identity.pid,
                        restore_bounds: Some(win.bounds),
                        method: HideMethod::MacCornerPark,
                    }),
                    success: true,
                    message: "已停泊至屏幕角落".into(),
                }
            } else {
                HideResult {
                    window_id: id,
                    record: None,
                    success: false,
                    message: format!("AX 停泊失败 (code={err})"),
                }
            }
        })
        .collect()
}

pub fn unhide_windows(records: &[HiddenWindowRecord]) -> Vec<WindowOpResult> {
    if !ffi::is_accessibility_trusted() {
        return records
            .iter()
            .map(|r| WindowOpResult {
                window_id: r.window_id,
                success: false,
                elevated: false,
                message: "缺少 macOS 辅助功能权限，无法恢复窗口。".into(),
            })
            .collect();
    }

    records
        .iter()
        .map(|rec| {
            let Some(bounds) = rec.restore_bounds else {
                return WindowOpResult {
                    window_id: rec.window_id,
                    success: false,
                    elevated: false,
                    message: "缺少恢复坐标记录。".into(),
                };
            };
            let Some(ax_win) = find_ax_window(rec.pid, rec.window_id.0 as u32) else {
                return WindowOpResult {
                    window_id: rec.window_id,
                    success: false,
                    elevated: false,
                    message: "窗口已关闭或无法定位。".into(),
                };
            };
            let err = ffi::ax_set_point(
                ax_win.as_mut_ptr(),
                "AXPosition",
                bounds.x as f64,
                bounds.y as f64,
            );
            WindowOpResult {
                window_id: rec.window_id,
                success: err == ffi::kAXErrorSuccess,
                elevated: false,
                message: if err == ffi::kAXErrorSuccess {
                    "已恢复显示".into()
                } else {
                    format!("AX 恢复失败 (code={err})")
                },
            }
        })
        .collect()
}

fn find_ax_window(pid: u32, target_id: u32) -> Option<ffi::CfOwned> {
    let app_raw = unsafe { ffi::AXUIElementCreateApplication(pid as i32) };
    let app = unsafe { ffi::CfOwned::from_raw(app_raw) }?;
    let windows = ffi::ax_copy_attr(app.as_mut_ptr(), "AXWindows")?;
    let count = unsafe { ffi::CFArrayGetCount(windows.as_ptr()) };
    for i in 0..count {
        let elem =
            unsafe { ffi::CFArrayGetValueAtIndex(windows.as_ptr(), i) as ffi::AXUIElementRef };
        if elem.is_null() {
            continue;
        }
        if ffi::ax_get_window_id(elem) == Some(target_id) {
            unsafe {
                ffi::CFRetain(elem as ffi::CFTypeRef);
            }
            return unsafe { ffi::CfOwned::from_raw(elem) };
        }
    }
    None
}

fn ax_window_title(pid: u32, target_id: u32) -> Option<String> {
    let win = find_ax_window(pid, target_id)?;
    let title = ffi::ax_copy_attr(win.as_mut_ptr(), "AXTitle")?;
    unsafe { ffi::cf_string_to_rust(title.as_ptr()) }
}

fn display_for_rect(rect: Rect, displays: &[DisplayArea]) -> DisplayId {
    let center = Point::new(rect.x + rect.width / 2, rect.y + rect.height / 2);
    if let Some(found) = displays.iter().find(|d| d.bounds.contains(center)) {
        return found.id;
    }
    displays
        .iter()
        .find(|d| d.is_primary)
        .or_else(|| displays.first())
        .map_or(DisplayId(0), |d| d.id)
}
