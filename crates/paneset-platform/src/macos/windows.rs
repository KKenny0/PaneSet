use std::collections::{HashMap, HashSet};

use paneset_core::{WindowOp, WindowOpResult};
use paneset_protocol::{
    DisplayArea, DisplayId, HiddenWindowRecord, HideMethod, Point, Rect, WindowId, WindowIdentity,
    WindowInfo,
};

use super::ffi;
use crate::{HideResult, PlatformError};

const MIN_WINDOW_WIDTH: i32 = 120;
const MIN_WINDOW_HEIGHT: i32 = 80;
const MIN_ALPHA: f64 = 0.01;
const AX_MATCH_TOLERANCE_PT: i32 = 4;
const READBACK_TOLERANCE_PT: i32 = 2;

struct CgWindowEntry {
    window_id: u32,
    pid: u32,
    bounds: Rect,
    app_name: String,
    title: String,
}

struct AxWindowMeta {
    window_id: Option<u32>,
    role: String,
    subrole: String,
    title: String,
    minimized: bool,
    fullscreen: bool,
    size_settable: bool,
    bounds: Option<Rect>,
}

impl AxWindowMeta {
    fn is_standard_manageable(&self) -> bool {
        self.role == "AXWindow"
            && self.subrole == "AXStandardWindow"
            && !self.fullscreen
            && (self.size_settable || self.minimized)
    }
}

struct AxPidSnapshot {
    ax_succeeded: bool,
    by_id: HashMap<u32, AxWindowMeta>,
    unmatched: Vec<AxWindowMeta>,
}

fn rect_from_cg(cg_rect: ffi::CGRect) -> Rect {
    Rect::new(
        cg_rect.origin.x.round() as i32,
        cg_rect.origin.y.round() as i32,
        cg_rect.size.width.round() as i32,
        cg_rect.size.height.round() as i32,
    )
}

fn rect_approx_eq(a: Rect, b: Rect, tol: i32) -> bool {
    (a.x - b.x).abs() <= tol
        && (a.y - b.y).abs() <= tol
        && (a.width - b.width).abs() <= tol
        && (a.height - b.height).abs() <= tol
}

fn collect_cg_windows(options: ffi::CGWindowListOption, own_pid: u32) -> Vec<CgWindowEntry> {
    let raw_array = unsafe { ffi::CGWindowListCopyWindowInfo(options, 0) };
    let Some(array) = (unsafe { ffi::CfOwned::from_raw(raw_array) }) else {
        return Vec::new();
    };
    let count = unsafe { ffi::CFArrayGetCount(array.as_ptr()) };
    let mut entries = Vec::with_capacity(count.max(0) as usize);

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
        let win_num = unsafe { ffi::dict_get_i64(dict, "kCGWindowNumber") }.unwrap_or(0) as u32;
        if win_num == 0 {
            continue;
        }
        let alpha = unsafe { ffi::dict_get_f64(dict, "kCGWindowAlpha") }.unwrap_or(1.0);
        if alpha <= MIN_ALPHA {
            continue;
        }
        let Some(cg_rect) = (unsafe { ffi::dict_get_rect(dict, "kCGWindowBounds") }) else {
            continue;
        };
        let app_name = unsafe { ffi::dict_get_string(dict, "kCGWindowOwnerName") }
            .unwrap_or_else(|| format!("PID {pid}"));
        let title = unsafe { ffi::dict_get_string(dict, "kCGWindowName") }.unwrap_or_default();

        entries.push(CgWindowEntry {
            window_id: win_num,
            pid,
            bounds: rect_from_cg(cg_rect),
            app_name,
            title,
        });
    }
    entries
}

fn cg_window_entry_by_id(window_id: u32) -> Option<CgWindowEntry> {
    let raw_array = unsafe {
        ffi::CGWindowListCopyWindowInfo(ffi::kCGWindowListOptionIncludingWindow, window_id)
    };
    let array = unsafe { ffi::CfOwned::from_raw(raw_array) }?;
    let count = unsafe { ffi::CFArrayGetCount(array.as_ptr()) };
    if count <= 0 {
        return None;
    }
    let dict = unsafe { ffi::CFArrayGetValueAtIndex(array.as_ptr(), 0) as ffi::CFDictionaryRef };
    if dict.is_null() {
        return None;
    }
    let pid = unsafe { ffi::dict_get_i64(dict, "kCGWindowOwnerPID") }.unwrap_or(0) as u32;
    let cg_rect = unsafe { ffi::dict_get_rect(dict, "kCGWindowBounds") }?;
    let app_name = unsafe { ffi::dict_get_string(dict, "kCGWindowOwnerName") }
        .unwrap_or_else(|| format!("PID {pid}"));
    let title = unsafe { ffi::dict_get_string(dict, "kCGWindowName") }.unwrap_or_default();
    Some(CgWindowEntry {
        window_id,
        pid,
        bounds: rect_from_cg(cg_rect),
        app_name,
        title,
    })
}

fn fetch_ax_pid_snapshot(pid: u32) -> AxPidSnapshot {
    let Some(app) = ffi::ax_create_application(pid as i32) else {
        return AxPidSnapshot {
            ax_succeeded: false,
            by_id: HashMap::new(),
            unmatched: Vec::new(),
        };
    };
    let Some(windows) = ffi::ax_copy_attr(app.as_mut_ptr(), "AXWindows") else {
        return AxPidSnapshot {
            ax_succeeded: false,
            by_id: HashMap::new(),
            unmatched: Vec::new(),
        };
    };
    if unsafe { ffi::CFGetTypeID(windows.as_ptr()) != ffi::CFArrayGetTypeID() } {
        return AxPidSnapshot {
            ax_succeeded: false,
            by_id: HashMap::new(),
            unmatched: Vec::new(),
        };
    }

    let count = unsafe { ffi::CFArrayGetCount(windows.as_ptr()) };
    let mut by_id = HashMap::new();
    let mut unmatched = Vec::new();

    for i in 0..count {
        let elem =
            unsafe { ffi::CFArrayGetValueAtIndex(windows.as_ptr(), i) as ffi::AXUIElementRef };
        if elem.is_null() {
            continue;
        }
        let window_id = ffi::ax_get_window_id(elem);
        let role = ffi::ax_copy_string(elem, "AXRole").unwrap_or_default();
        let subrole = ffi::ax_copy_string(elem, "AXSubrole").unwrap_or_default();
        let title = ffi::ax_copy_string(elem, "AXTitle").unwrap_or_default();
        let minimized = ffi::ax_copy_bool(elem, "AXMinimized").unwrap_or(false);
        let fullscreen = ffi::ax_copy_bool(elem, "AXFullScreen").unwrap_or(false);
        let size_settable = ffi::ax_is_attribute_settable(elem, "AXSize");
        let bounds = match (
            ffi::ax_get_point(elem, "AXPosition"),
            ffi::ax_get_size(elem, "AXSize"),
        ) {
            (Some(pt), Some(sz)) => Some(Rect::new(
                pt.x.round() as i32,
                pt.y.round() as i32,
                sz.width.round() as i32,
                sz.height.round() as i32,
            )),
            _ => None,
        };
        let meta = AxWindowMeta {
            window_id,
            role,
            subrole,
            title,
            minimized,
            fullscreen,
            size_settable,
            bounds,
        };
        if let Some(wid) = window_id {
            by_id.insert(wid, meta);
        } else {
            unmatched.push(meta);
        }
    }

    AxPidSnapshot {
        ax_succeeded: true,
        by_id,
        unmatched,
    }
}

fn match_unmatched_by_bounds(unmatched: &[AxWindowMeta], bounds: Rect) -> Option<&AxWindowMeta> {
    let mut found = None;
    for meta in unmatched {
        if let Some(ax_bounds) = meta.bounds
            && rect_approx_eq(ax_bounds, bounds, AX_MATCH_TOLERANCE_PT)
        {
            if found.is_some() {
                return None;
            }
            found = Some(meta);
        }
    }
    found
}

fn build_window_info(
    pid_ticks: &mut HashMap<u32, i64>,
    displays: &[DisplayArea],
    entry: CgWindowEntry,
    minimized: bool,
) -> WindowInfo {
    let display_id = display_for_rect(entry.bounds, displays);
    let started_ticks = *pid_ticks
        .entry(entry.pid)
        .or_insert_with(|| ffi::pid_start_ticks(entry.pid));
    WindowInfo {
        identity: WindowIdentity {
            id: WindowId(u64::from(entry.window_id)),
            pid: entry.pid,
            thread_id: 0,
            started_ticks,
            class_name: entry.app_name.clone(),
            generation: 0,
        },
        app_name: entry.app_name,
        title: entry.title,
        bounds: entry.bounds,
        normal_bounds: None,
        display_id,
        maximized: false,
        minimized,
        elevated: false,
        hidden_by_paneset: false,
    }
}

pub fn list_windows(displays: &[DisplayArea]) -> Result<Vec<WindowInfo>, PlatformError> {
    let own_pid = std::process::id();
    let onscreen = collect_cg_windows(
        ffi::kCGWindowListOptionOnScreenOnly | ffi::kCGWindowListExcludeDesktopElements,
        own_pid,
    );
    let trusted = ffi::is_accessibility_trusted();

    let mut live_pids: HashSet<u32> = onscreen.iter().map(|e| e.pid).collect();
    let mut pid_ticks: HashMap<u32, i64> = HashMap::with_capacity(live_pids.len());
    let mut out = Vec::new();

    if !trusted {
        for mut entry in onscreen {
            if entry.bounds.width < MIN_WINDOW_WIDTH || entry.bounds.height < MIN_WINDOW_HEIGHT {
                continue;
            }
            if entry.title.is_empty() {
                entry.title = entry.app_name.clone();
            }
            out.push(build_window_info(&mut pid_ticks, displays, entry, false));
        }
        return Ok(out);
    }

    let all_entries = collect_cg_windows(
        ffi::kCGWindowListOptionAll | ffi::kCGWindowListExcludeDesktopElements,
        own_pid,
    );
    let mut all_by_id: HashMap<u32, CgWindowEntry> = HashMap::with_capacity(all_entries.len());
    let mut app_name_by_pid: HashMap<u32, String> = HashMap::new();
    for entry in all_entries {
        // 全部窗口均已最小化的应用不会出现在 OnScreenOnly 列表中
        if entry.bounds.width >= MIN_WINDOW_WIDTH && entry.bounds.height >= MIN_WINDOW_HEIGHT {
            live_pids.insert(entry.pid);
        }
        app_name_by_pid
            .entry(entry.pid)
            .or_insert_with(|| entry.app_name.clone());
        all_by_id.insert(entry.window_id, entry);
    }

    let mut ax_by_pid: HashMap<u32, AxPidSnapshot> = HashMap::with_capacity(live_pids.len());
    for &pid in &live_pids {
        ax_by_pid.insert(pid, fetch_ax_pid_snapshot(pid));
    }

    let mut seen_ids: HashSet<u32> = HashSet::new();

    for mut entry in onscreen {
        let Some(snapshot) = ax_by_pid.get(&entry.pid) else {
            continue;
        };
        if snapshot.ax_succeeded {
            let meta = snapshot
                .by_id
                .get(&entry.window_id)
                .or_else(|| match_unmatched_by_bounds(&snapshot.unmatched, entry.bounds));
            let Some(meta) = meta else {
                continue;
            };
            if !meta.is_standard_manageable() {
                continue;
            }
            if !meta.minimized
                && (entry.bounds.width < MIN_WINDOW_WIDTH
                    || entry.bounds.height < MIN_WINDOW_HEIGHT)
            {
                continue;
            }
            if entry.title.is_empty() {
                entry.title = if !meta.title.is_empty() {
                    meta.title.clone()
                } else {
                    entry.app_name.clone()
                };
            }
            if seen_ids.insert(entry.window_id) {
                out.push(build_window_info(
                    &mut pid_ticks,
                    displays,
                    entry,
                    meta.minimized,
                ));
            }
        } else {
            if entry.bounds.width < MIN_WINDOW_WIDTH || entry.bounds.height < MIN_WINDOW_HEIGHT {
                continue;
            }
            if entry.title.is_empty() {
                entry.title = entry.app_name.clone();
            }
            if seen_ids.insert(entry.window_id) {
                out.push(build_window_info(&mut pid_ticks, displays, entry, false));
            }
        }
    }

    for (&pid, snapshot) in &ax_by_pid {
        if !snapshot.ax_succeeded {
            continue;
        }
        for meta in snapshot.by_id.values() {
            if !meta.minimized || !meta.is_standard_manageable() {
                continue;
            }
            let Some(wid) = meta.window_id else {
                continue;
            };
            if seen_ids.contains(&wid) {
                continue;
            }
            let cg_entry = all_by_id
                .get(&wid)
                .map(|e| (e.bounds, e.app_name.clone(), e.title.clone()))
                .or_else(|| cg_window_entry_by_id(wid).map(|e| (e.bounds, e.app_name, e.title)));
            let (bounds, app_name, cg_title) = match cg_entry {
                Some(info) => info,
                None => {
                    let Some(ax_bounds) = meta.bounds else {
                        continue;
                    };
                    let app_name = app_name_by_pid
                        .get(&pid)
                        .cloned()
                        .unwrap_or_else(|| format!("PID {pid}"));
                    (ax_bounds, app_name, String::new())
                }
            };
            let title = if !meta.title.is_empty() {
                meta.title.clone()
            } else if !cg_title.is_empty() {
                cg_title
            } else {
                app_name.clone()
            };
            if seen_ids.insert(wid) {
                out.push(build_window_info(
                    &mut pid_ticks,
                    displays,
                    CgWindowEntry {
                        window_id: wid,
                        pid,
                        bounds,
                        app_name,
                        title,
                    },
                    true,
                ));
            }
        }
    }

    Ok(out)
}

pub fn foreground_window() -> Option<WindowId> {
    if !ffi::is_accessibility_trusted() {
        return None;
    }
    let sys = ffi::ax_create_system_wide()?;
    let app = ffi::ax_copy_attr(sys.as_mut_ptr(), "AXFocusedApplication")?;
    let win = ffi::ax_copy_attr(app.as_mut_ptr(), "AXFocusedWindow")?;
    ffi::ax_get_window_id(win.as_mut_ptr()).map(|id| WindowId(u64::from(id)))
}

fn readback_ax_bounds(ax_win: ffi::AXUIElementRef) -> Option<Rect> {
    let pt = ffi::ax_get_point(ax_win, "AXPosition")?;
    let sz = ffi::ax_get_size(ax_win, "AXSize")?;
    Some(Rect::new(
        pt.x.round() as i32,
        pt.y.round() as i32,
        sz.width.round() as i32,
        sz.height.round() as i32,
    ))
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

    let single_op = ops.len() == 1;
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
            f64::from(op.target_bounds.x),
            f64::from(op.target_bounds.y),
        );
        let mut err_size = ffi::kAXErrorSuccess;
        if !same_size {
            err_size = ffi::ax_set_size(
                ax_win.as_mut_ptr(),
                "AXSize",
                f64::from(op.target_bounds.width),
                f64::from(op.target_bounds.height),
            );
            if cross_display {
                let _ = ffi::ax_set_point(
                    ax_win.as_mut_ptr(),
                    "AXPosition",
                    f64::from(op.target_bounds.x),
                    f64::from(op.target_bounds.y),
                );
            }
        }
        if op.raise {
            let _ = ffi::ax_perform_action(ax_win.as_mut_ptr(), "AXRaise");
        }

        if err_pos != ffi::kAXErrorSuccess || err_size != ffi::kAXErrorSuccess {
            results.push(WindowOpResult {
                window_id: op.window_id,
                success: false,
                elevated: false,
                message: format!("AX 调整失败 (pos={err_pos}, size={err_size})"),
            });
            continue;
        }

        let (success, message) = match readback_ax_bounds(ax_win.as_mut_ptr()) {
            Some(actual) => {
                let size_mismatch = (actual.width - op.target_bounds.width).abs()
                    > READBACK_TOLERANCE_PT
                    || (actual.height - op.target_bounds.height).abs() > READBACK_TOLERANCE_PT;
                let pos_mismatch = (actual.x - op.target_bounds.x).abs() > READBACK_TOLERANCE_PT
                    || (actual.y - op.target_bounds.y).abs() > READBACK_TOLERANCE_PT;
                if !size_mismatch && !pos_mismatch {
                    (true, "已排布".into())
                } else if single_op {
                    // 单窗路径与 Windows 端一致：回读不符即返回失败，由上层 partial_drop 保留撤销快照
                    (
                        false,
                        format!(
                            "窗口受应用最小尺寸或边界限制，未能达到目标范围（目标 {}×{}，实际 {}×{}）。",
                            op.target_bounds.width,
                            op.target_bounds.height,
                            actual.width,
                            actual.height
                        ),
                    )
                } else if actual == op.current_bounds && op.current_bounds != op.target_bounds {
                    (
                        false,
                        "窗口位置与大小未发生变化，可能受应用最小尺寸或权限限制。".into(),
                    )
                } else {
                    // 多窗排布窗口已实际移动，保持 success=true 以确保进入快照栈支持 undo，同时附带实际尺寸提示
                    (
                        true,
                        format!(
                            "已排布（受应用最小尺寸或边界限制，实际为 {}×{}）",
                            actual.width, actual.height
                        ),
                    )
                }
            }
            None => (true, "已排布".into()),
        };

        results.push(WindowOpResult {
            window_id: op.window_id,
            success,
            elevated: false,
            message,
        });
    }
    results
}

pub fn raise_behind(
    displays: &[DisplayArea],
    leader: WindowId,
    followers: &[WindowId],
) -> Vec<WindowOpResult> {
    if !ffi::is_accessibility_trusted() || followers.is_empty() {
        return Vec::new();
    }
    let live = list_windows(displays).unwrap_or_default();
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

fn safe_park_corner(displays: &[DisplayArea]) -> Option<(f64, f64)> {
    if displays.is_empty() {
        return None;
    }
    let unblocked = |d: &DisplayArea| {
        let px = d.bounds.right() - 1;
        let py = d.bounds.bottom() - 1;
        let probes = [(px + 1, py), (px, py + 1), (px + 1, py + 1)];
        !displays.iter().any(|other| {
            other.id != d.id
                && probes.iter().any(|&(qx, qy)| {
                    if let (Ok(x), Ok(y)) = (i32::try_from(qx), i32::try_from(qy)) {
                        other.bounds.contains(Point::new(x, y))
                    } else {
                        false
                    }
                })
        })
    };
    let chosen = displays
        .iter()
        .find(|d| d.is_primary && unblocked(d))
        .or_else(|| {
            displays
                .iter()
                .filter(|d| unblocked(d))
                .max_by_key(|d| (d.bounds.right(), d.bounds.bottom()))
        })
        .or_else(|| {
            displays
                .iter()
                .max_by_key(|d| (d.bounds.right(), d.bounds.bottom()))
        })?;
    Some((
        (chosen.bounds.right() - 1) as f64,
        (chosen.bounds.bottom() - 1) as f64,
    ))
}

pub fn hide_windows(displays: &[DisplayArea], window_ids: &[WindowId]) -> Vec<HideResult> {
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

    let Some((park_x, park_y)) = safe_park_corner(displays) else {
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

    let live = list_windows(displays).unwrap_or_default();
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
                f64::from(bounds.x),
                f64::from(bounds.y),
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
    let app = ffi::ax_create_application(pid as i32)?;
    let windows = ffi::ax_copy_attr(app.as_mut_ptr(), "AXWindows")?;
    if unsafe { ffi::CFGetTypeID(windows.as_ptr()) != ffi::CFArrayGetTypeID() } {
        return None;
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn disp(id: u64, bounds: Rect, is_primary: bool) -> DisplayArea {
        DisplayArea {
            id: DisplayId(id),
            name: format!("D{id}"),
            work_area: bounds,
            bounds,
            scale_factor: 2.0,
            is_primary,
        }
    }

    #[test]
    fn safe_park_corner_avoids_adjacent_right_or_bottom_monitors() {
        let primary = disp(1, Rect::new(0, 0, 1728, 1117), true);
        let right = disp(2, Rect::new(1728, 0, 2560, 1440), false);
        assert_eq!(
            safe_park_corner(&[primary.clone(), right]),
            Some((4287.0, 1439.0))
        );

        let below = disp(3, Rect::new(0, 1117, 1728, 1080), false);
        assert_eq!(
            safe_park_corner(&[primary.clone(), below]),
            Some((1727.0, 2196.0))
        );

        let left = disp(4, Rect::new(-2560, 0, 2560, 1440), false);
        assert_eq!(safe_park_corner(&[primary, left]), Some((1727.0, 1116.0)));
    }
}
