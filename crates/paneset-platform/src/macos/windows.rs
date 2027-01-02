use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Mutex;

use paneset_core::{SyncScrollStrategy, WindowOp, WindowOpResult};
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

static PARKED_WINDOWS: Mutex<BTreeSet<WindowId>> = Mutex::new(BTreeSet::new());

fn mark_parked(id: WindowId) {
    if let Ok(mut parked) = PARKED_WINDOWS.lock() {
        parked.insert(id);
    }
}

fn unmark_parked(id: WindowId) {
    if let Ok(mut parked) = PARKED_WINDOWS.lock() {
        parked.remove(&id);
    }
}

fn resolve_parked_status(
    parked: &BTreeSet<WindowId>,
    id: WindowId,
    bounds: Rect,
    minimized: bool,
    park_corner: Option<(f64, f64)>,
) -> bool {
    if !parked.contains(&id) {
        return false;
    }
    if !minimized && is_at_park_corner(bounds, park_corner) {
        return true;
    }
    unmark_parked(id);
    false
}

fn is_at_park_corner(bounds: Rect, park_corner: Option<(f64, f64)>) -> bool {
    let Some((px, py)) = park_corner else {
        return false;
    };
    let target_x = px.round() as i32;
    let target_y = py.round() as i32;
    (bounds.x - target_x).abs() <= READBACK_TOLERANCE_PT
        && (bounds.y - target_y).abs() <= READBACK_TOLERANCE_PT
}

fn prune_and_snapshot_parked(live_ids: &BTreeSet<WindowId>) -> BTreeSet<WindowId> {
    let Ok(mut parked) = PARKED_WINDOWS.lock() else {
        return BTreeSet::new();
    };
    parked.retain(|id| live_ids.contains(id));
    parked.clone()
}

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

fn host_ui_pid() -> Option<u32> {
    std::env::var("PANESET_HOST_PID")
        .ok()?
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|&pid| pid != 0)
}

fn is_excluded_self_or_host_pid(pid: u32, own_pid: u32, host_pid: Option<u32>) -> bool {
    pid == 0 || pid == own_pid || host_pid == Some(pid)
}

fn collect_cg_windows(options: ffi::CGWindowListOption, own_pid: u32) -> Vec<CgWindowEntry> {
    let host_pid = host_ui_pid();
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
        if is_excluded_self_or_host_pid(pid, own_pid, host_pid) {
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
    hidden_by_paneset: bool,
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
        hidden_by_paneset,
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
        let park_corner = safe_park_corner(displays);
        let live_ids: BTreeSet<WindowId> = onscreen
            .iter()
            .map(|e| WindowId(u64::from(e.window_id)))
            .collect();
        let parked = prune_and_snapshot_parked(&live_ids);
        for mut entry in onscreen {
            if entry.bounds.width < MIN_WINDOW_WIDTH || entry.bounds.height < MIN_WINDOW_HEIGHT {
                continue;
            }
            if entry.title.is_empty() {
                entry.title = entry.app_name.clone();
            }
            let hidden = resolve_parked_status(
                &parked,
                WindowId(u64::from(entry.window_id)),
                entry.bounds,
                false,
                park_corner,
            );
            out.push(build_window_info(
                &mut pid_ticks,
                displays,
                entry,
                false,
                hidden,
            ));
        }
        return Ok(out);
    }

    let park_corner = safe_park_corner(displays);
    let all_entries = collect_cg_windows(
        ffi::kCGWindowListOptionAll | ffi::kCGWindowListExcludeDesktopElements,
        own_pid,
    );
    let mut live_ids: BTreeSet<WindowId> = onscreen
        .iter()
        .map(|e| WindowId(u64::from(e.window_id)))
        .collect();
    let mut all_by_id: HashMap<u32, CgWindowEntry> = HashMap::with_capacity(all_entries.len());
    let mut app_name_by_pid: HashMap<u32, String> = HashMap::new();
    for entry in all_entries {
        live_ids.insert(WindowId(u64::from(entry.window_id)));
        // 全部窗口均已最小化的应用不会出现在 OnScreenOnly 列表中
        if entry.bounds.width >= MIN_WINDOW_WIDTH && entry.bounds.height >= MIN_WINDOW_HEIGHT {
            live_pids.insert(entry.pid);
        }
        app_name_by_pid
            .entry(entry.pid)
            .or_insert_with(|| entry.app_name.clone());
        all_by_id.insert(entry.window_id, entry);
    }
    let parked = prune_and_snapshot_parked(&live_ids);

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
                let hidden = resolve_parked_status(
                    &parked,
                    WindowId(u64::from(entry.window_id)),
                    entry.bounds,
                    meta.minimized,
                    park_corner,
                );
                out.push(build_window_info(
                    &mut pid_ticks,
                    displays,
                    entry,
                    meta.minimized,
                    hidden,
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
                let hidden = resolve_parked_status(
                    &parked,
                    WindowId(u64::from(entry.window_id)),
                    entry.bounds,
                    false,
                    park_corner,
                );
                out.push(build_window_info(
                    &mut pid_ticks,
                    displays,
                    entry,
                    false,
                    hidden,
                ));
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
                let hidden = resolve_parked_status(
                    &parked,
                    WindowId(u64::from(wid)),
                    bounds,
                    true,
                    park_corner,
                );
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
                    hidden,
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
    let wid = ffi::ax_get_window_id(win.as_mut_ptr())?;
    if let Some(entry) = cg_window_entry_by_id(wid)
        && is_excluded_self_or_host_pid(entry.pid, std::process::id(), host_ui_pid())
    {
        return None;
    }
    Some(WindowId(u64::from(wid)))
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
        // Why: a window parked at (px, py) extends rightward and downward into [px, +inf) x [py, +inf);
        // ensure no other display overlaps that quadrant so the window cannot spill onto a third screen.
        !displays.iter().any(|other| {
            other.id != d.id && other.bounds.right() > px && other.bounds.bottom() > py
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

fn ax_windows_by_pid(
    pids: impl IntoIterator<Item = u32>,
) -> BTreeMap<u32, BTreeMap<u32, ffi::CfOwned>> {
    let unique_pids: BTreeSet<u32> = pids.into_iter().filter(|&pid| pid != 0).collect();
    let mut out = BTreeMap::new();
    for pid in unique_pids {
        let Some(app) = ffi::ax_create_application(pid as i32) else {
            continue;
        };
        let Some(windows) = ffi::ax_copy_attr(app.as_mut_ptr(), "AXWindows") else {
            continue;
        };
        if unsafe { ffi::CFGetTypeID(windows.as_ptr()) != ffi::CFArrayGetTypeID() } {
            continue;
        }
        let count = unsafe { ffi::CFArrayGetCount(windows.as_ptr()) };
        let mut by_id = BTreeMap::new();
        for i in 0..count {
            let elem =
                unsafe { ffi::CFArrayGetValueAtIndex(windows.as_ptr(), i) as ffi::AXUIElementRef };
            if elem.is_null() {
                continue;
            }
            if let Some(wid) = ffi::ax_get_window_id(elem) {
                unsafe {
                    ffi::CFRetain(elem as ffi::CFTypeRef);
                }
                if let Some(owned) = unsafe { ffi::CfOwned::from_raw(elem) } {
                    by_id.insert(wid, owned);
                }
            }
        }
        out.insert(pid, by_id);
    }
    out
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
    let live_by_id: HashMap<WindowId, &WindowInfo> =
        live.iter().map(|w| (w.identity.id, w)).collect();
    let ax_by_pid = ax_windows_by_pid(
        window_ids
            .iter()
            .filter_map(|id| live_by_id.get(id).map(|w| w.identity.pid)),
    );

    window_ids
        .iter()
        .map(|&id| {
            let Some(win) = live_by_id.get(&id) else {
                return HideResult {
                    window_id: id,
                    record: None,
                    success: false,
                    message: "窗口不存在或已关闭。".into(),
                };
            };
            let Some(ax_win) = ax_by_pid
                .get(&win.identity.pid)
                .and_then(|wins| wins.get(&(id.0 as u32)))
            else {
                return HideResult {
                    window_id: id,
                    record: None,
                    success: false,
                    message: "无法通过 AXUIElement 定位窗口。".into(),
                };
            };
            let err = ffi::ax_set_point(ax_win.as_mut_ptr(), "AXPosition", park_x, park_y);
            if err == ffi::kAXErrorSuccess {
                mark_parked(id);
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

    let ax_by_pid = ax_windows_by_pid(records.iter().filter_map(|rec| {
        (!matches!(rec.method, HideMethod::MacAppHide) && rec.restore_bounds.is_some())
            .then_some(rec.pid)
    }));
    let mut app_unhide_results: BTreeMap<u32, Result<(), String>> = BTreeMap::new();

    records
        .iter()
        .map(|rec| {
            if matches!(rec.method, HideMethod::MacAppHide) {
                let res = app_unhide_results
                    .entry(rec.pid)
                    .or_insert_with(|| {
                        if rec.pid == 0 || ffi::pid_start_ticks(rec.pid) <= 0 {
                            return Ok(());
                        }
                        let Some(app) = ffi::ax_create_application(rec.pid as i32) else {
                            return Err("无法定位应用进程。".into());
                        };
                        let err = ffi::ax_set_bool(app.as_mut_ptr(), "AXHidden", false);
                        if err == ffi::kAXErrorSuccess {
                            Ok(())
                        } else {
                            Err(format!("AX 取消隐藏失败 (code={err})"))
                        }
                    })
                    .clone();
                return match res {
                    Ok(()) => {
                        unmark_parked(rec.window_id);
                        WindowOpResult {
                            window_id: rec.window_id,
                            success: true,
                            elevated: false,
                            message: "已恢复显示".into(),
                        }
                    }
                    Err(message) => WindowOpResult {
                        window_id: rec.window_id,
                        success: false,
                        elevated: false,
                        message,
                    },
                };
            }

            let Some(bounds) = rec.restore_bounds else {
                return WindowOpResult {
                    window_id: rec.window_id,
                    success: false,
                    elevated: false,
                    message: "缺少恢复坐标记录。".into(),
                };
            };
            let Some(ax_win) = ax_by_pid
                .get(&rec.pid)
                .and_then(|wins| wins.get(&(rec.window_id.0 as u32)))
            else {
                let confirmed_gone = rec.pid == 0
                    || ffi::pid_start_ticks(rec.pid) <= 0
                    || cg_window_entry_by_id(rec.window_id.0 as u32).is_none();
                if confirmed_gone {
                    unmark_parked(rec.window_id);
                    return WindowOpResult {
                        window_id: rec.window_id,
                        success: true,
                        elevated: false,
                        message: "窗口已关闭，无需恢复。".into(),
                    };
                }
                return WindowOpResult {
                    window_id: rec.window_id,
                    success: false,
                    elevated: false,
                    message: "窗口仍存在但无法通过 AX 定位。".into(),
                };
            };
            let err = ffi::ax_set_point(
                ax_win.as_mut_ptr(),
                "AXPosition",
                f64::from(bounds.x),
                f64::from(bounds.y),
            );
            if err == ffi::kAXErrorSuccess {
                unmark_parked(rec.window_id);
            }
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

pub(crate) fn encode_scroll_wheel_axes(delta: i16, horizontal: bool) -> (i32, i32) {
    if delta == 0 {
        return (0, 0);
    }
    let wide = i32::from(delta);
    let lines = if wide.abs() >= 120 { wide / 40 } else { wide };
    if horizontal { (0, lines) } else { (lines, 0) }
}

fn collect_all_visible_cg_rects() -> Vec<(u32, u32, Rect)> {
    let options = ffi::kCGWindowListOptionOnScreenOnly | ffi::kCGWindowListExcludeDesktopElements;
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
        if layer < 0 {
            continue;
        }
        let alpha = unsafe { ffi::dict_get_f64(dict, "kCGWindowAlpha") }.unwrap_or(1.0);
        if alpha <= MIN_ALPHA {
            continue;
        }
        let win_num = unsafe { ffi::dict_get_i64(dict, "kCGWindowNumber") }.unwrap_or(0) as u32;
        let pid = unsafe { ffi::dict_get_i64(dict, "kCGWindowOwnerPID") }.unwrap_or(0) as u32;
        let Some(cg_rect) = (unsafe { ffi::dict_get_rect(dict, "kCGWindowBounds") }) else {
            continue;
        };
        if win_num != 0 {
            entries.push((win_num, pid, rect_from_cg(cg_rect)));
        }
    }
    entries
}

pub(crate) fn target_center_unoccluded(
    onscreen_front_to_back: &[(u32, Rect)],
    target_wid: u32,
) -> Option<(Point, Rect)> {
    let target_pos = onscreen_front_to_back
        .iter()
        .position(|&(wid, _)| wid == target_wid)?;
    let (_, bounds) = onscreen_front_to_back[target_pos];
    if bounds.width <= 0 || bounds.height <= 0 {
        return None;
    }
    let center = Point::new(bounds.x + bounds.width / 2, bounds.y + bounds.height / 2);
    let occluded = onscreen_front_to_back[..target_pos]
        .iter()
        .any(|&(_, higher)| higher.contains(center));
    if occluded {
        return None;
    }
    Some((center, bounds))
}

pub fn is_paneset_injected_scroll_user_data(user_data: i64) -> bool {
    user_data == ffi::PANESET_SYNC_SCROLL_EVENT_MAGIC
}

pub fn send_unfocused_wheel(
    target: WindowId,
    delta: i16,
    horizontal: bool,
    _strategy: SyncScrollStrategy,
) -> Result<(), PlatformError> {
    if !ffi::is_accessibility_trusted() {
        return Err(PlatformError::PermissionDenied(
            "缺少 macOS 辅助功能权限，无法投递非聚焦滚动事件。".into(),
        ));
    }
    if delta == 0 {
        return Ok(());
    }
    let target_wid = u32::try_from(target.0)
        .map_err(|_| PlatformError::OsError("无效的 macOS 窗口编号。".into()))?;
    let onscreen = collect_all_visible_cg_rects();
    let z_rects: Vec<(u32, Rect)> = onscreen
        .iter()
        .map(|&(wid, _, bounds)| (wid, bounds))
        .collect();
    let Some((center, _)) = target_center_unoccluded(&z_rects, target_wid) else {
        return Err(PlatformError::OsError(
            "目标窗口不可见或中心区域被遮挡，已拒绝非聚焦滚动以避免误投递给前台窗口。".into(),
        ));
    };
    let pid = onscreen
        .iter()
        .find(|&&(wid, _, _)| wid == target_wid)
        .map(|&(_, pid, _)| pid)
        .filter(|&p| !is_excluded_self_or_host_pid(p, std::process::id(), host_ui_pid()))
        .ok_or_else(|| PlatformError::OsError("无法定位目标窗口所属进程。".into()))?;

    let (wheel1, wheel2) = encode_scroll_wheel_axes(delta, horizontal);
    let raw_event = unsafe {
        ffi::CGEventCreateScrollWheelEvent2(
            std::ptr::null(),
            ffi::kCGScrollEventUnitLine,
            2,
            wheel1,
            wheel2,
            0,
        )
    };
    let Some(event) = (unsafe { ffi::CfOwned::from_raw(raw_event) }) else {
        return Err(PlatformError::OsError("创建 CGEvent 滚动事件失败。".into()));
    };
    unsafe {
        ffi::CGEventSetLocation(
            event.as_mut_ptr(),
            ffi::CGPoint {
                x: f64::from(center.x),
                y: f64::from(center.y),
            },
        );
        // Why: stamp a dedicated user-data marker so active monitors drop reflected events.
        ffi::CGEventSetIntegerValueField(
            event.as_mut_ptr(),
            ffi::kCGEventSourceUserData,
            ffi::PANESET_SYNC_SCROLL_EVENT_MAGIC,
        );
        ffi::CGEventPostToPid(pid as i32, event.as_mut_ptr());
    }
    Ok(())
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
        assert_eq!(
            safe_park_corner(&[primary.clone(), left]),
            Some((1727.0, 1116.0))
        );

        let l_right = disp(5, Rect::new(1728, 0, 1280, 900), false);
        let l_diag = disp(6, Rect::new(2150, 900, 1920, 1080), false);
        assert_eq!(
            safe_park_corner(&[primary, l_right, l_diag]),
            Some((4069.0, 1979.0))
        );
    }

    #[test]
    fn parked_window_drifting_out_of_corner_clears_hidden_flag_for_rehide() {
        let corner = Some((1727.0, 1116.0));
        let wid = WindowId(990_001);
        mark_parked(wid);
        let snapshot = prune_and_snapshot_parked(&[wid].into_iter().collect());
        assert!(resolve_parked_status(
            &snapshot,
            wid,
            Rect::new(1726, 1116, 800, 600),
            false,
            corner,
        ));
        assert!(!resolve_parked_status(
            &snapshot,
            wid,
            Rect::new(240, 180, 800, 600),
            false,
            corner,
        ));
        let after_escape = prune_and_snapshot_parked(&[wid].into_iter().collect());
        assert!(!after_escape.contains(&wid));
    }

    #[test]
    fn excludes_daemon_and_ui_host_pids_from_window_candidates() {
        assert!(is_excluded_self_or_host_pid(0, 5001, Some(5000)));
        assert!(is_excluded_self_or_host_pid(5001, 5001, Some(5000)));
        assert!(is_excluded_self_or_host_pid(5000, 5001, Some(5000)));
        assert!(!is_excluded_self_or_host_pid(6002, 5001, Some(5000)));
        assert!(!is_excluded_self_or_host_pid(5000, 5001, None));
    }

    #[test]
    fn encodes_vertical_horizontal_and_reversed_scroll_axes() {
        assert_eq!(encode_scroll_wheel_axes(0, false), (0, 0));
        assert_eq!(encode_scroll_wheel_axes(-120, false), (-3, 0));
        assert_eq!(encode_scroll_wheel_axes(120, false), (3, 0));
        assert_eq!(encode_scroll_wheel_axes(-120, true), (0, -3));
        assert_eq!(encode_scroll_wheel_axes(120, true), (0, 3));
        assert_eq!(encode_scroll_wheel_axes(-2, false), (-2, 0));
        assert_eq!(encode_scroll_wheel_axes(4, true), (0, 4));
        assert_eq!(encode_scroll_wheel_axes(i16::MIN, false), (-819, 0));
        assert_eq!(encode_scroll_wheel_axes(i16::MAX, true), (0, 819));
    }

    #[test]
    fn rejects_occluded_target_center_and_accepts_unoccluded_window() {
        let target = Rect::new(0, 0, 400, 400);
        let covering = Rect::new(150, 150, 300, 300);
        let side = Rect::new(420, 0, 400, 400);

        let occluded = vec![(10, covering), (20, target)];
        assert_eq!(target_center_unoccluded(&occluded, 20), None);

        let unoccluded_with_lower = vec![(30, side), (20, target), (10, covering)];
        assert_eq!(
            target_center_unoccluded(&unoccluded_with_lower, 20),
            Some((Point::new(200, 200), target))
        );
        assert_eq!(target_center_unoccluded(&unoccluded_with_lower, 99), None);
    }

    #[test]
    fn detects_paneset_injected_scroll_echo_marker() {
        assert!(is_paneset_injected_scroll_user_data(
            ffi::PANESET_SYNC_SCROLL_EVENT_MAGIC
        ));
        assert!(!is_paneset_injected_scroll_user_data(0));
        assert!(!is_paneset_injected_scroll_user_data(
            ffi::PANESET_SYNC_SCROLL_EVENT_MAGIC + 1
        ));
    }
}
