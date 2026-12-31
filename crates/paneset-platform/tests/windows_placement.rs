#![cfg(windows)]

use std::mem::{size_of, zeroed};
use std::ptr::null_mut;

use paneset_core::{PaneSetEngine, SnapshotStack, WindowIndex};
use paneset_platform::{PlatformDriver, windows::WindowsDriver};
use paneset_protocol::{
    DisplayId, PreDragSnapshot, Rect, WindowId, WindowIdentity, WindowInfo, ZoneTemplate,
};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_GETMINMAXINFO {
        let limits = unsafe { &mut *(lp as *mut MINMAXINFO) };
        limits.ptMinTrackSize.x = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as i32;
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

struct Window(HWND);

impl Drop for Window {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.0) };
    }
}

fn rect(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

impl Window {
    fn new(area: Rect) -> Self {
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: unsafe { GetModuleHandleW(std::ptr::null()) },
            lpszClassName: w!("PaneSetPlacementTest"),
            ..unsafe { zeroed() }
        };
        unsafe { RegisterClassW(&class) };
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class.lpszClassName,
                w!("PaneSetPlacementTest"),
                WS_OVERLAPPEDWINDOW,
                area.x + 56,
                area.y + 85,
                area.width * 3 / 4,
                area.height / 2,
                null_mut(),
                null_mut(),
                class.hInstance,
                null_mut(),
            )
        };
        assert!(!hwnd.is_null());
        unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        Self(hwnd)
    }

    fn set_min_width(&self, width: i32) {
        unsafe { SetWindowLongPtrW(self.0, GWLP_USERDATA, width as isize) };
    }

    fn info(&self) -> WindowInfo {
        let hwnd = self.0;
        let mut bounds: RECT = unsafe { zeroed() };
        let hr = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                std::ptr::from_mut(&mut bounds).cast(),
                size_of::<RECT>() as u32,
            )
        };
        if hr != 0 {
            assert_ne!(unsafe { GetWindowRect(hwnd, &mut bounds) }, 0);
        }
        let mut wp: WINDOWPLACEMENT = unsafe { zeroed() };
        wp.length = size_of::<WINDOWPLACEMENT>() as u32;
        assert_ne!(unsafe { GetWindowPlacement(hwnd, &mut wp) }, 0);
        let mut pid = 0;
        let thread_id = unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        assert_eq!(pid, std::process::id());
        WindowInfo {
            identity: WindowIdentity {
                id: WindowId(hwnd as u64),
                pid,
                thread_id,
                started_ticks: 0,
                class_name: "PaneSetPlacementTest".into(),
                generation: 0,
            },
            app_name: "PaneSetPlacementTest".into(),
            title: "PaneSetPlacementTest".into(),
            bounds: rect(bounds),
            normal_bounds: Some(rect(wp.rcNormalPosition)),
            display_id: DisplayId(
                unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) } as u64
            ),
            maximized: unsafe { IsZoomed(hwnd) != 0 },
            minimized: unsafe { IsIconic(hwnd) != 0 },
            elevated: false,
            hidden_by_paneset: false,
        }
    }
}

#[test]
#[ignore = "仅在隔离的非活动 Windows 桌面运行"]
fn constrained_drop_reports_failure_and_undo_restores_pre_drag() {
    let dir = std::path::PathBuf::from(std::env::var_os("PANESET_QA_DIR").unwrap());
    let load_stack = || {
        let (stack, warning) =
            SnapshotStack::load_or_create(dir.join("placement-snapshots.json"), 4);
        assert!(warning.is_none(), "{warning:?}");
        stack
    };
    let driver = WindowsDriver::new();
    let displays = driver.list_displays().unwrap();
    let area = displays[0].work_area;
    let window = Window::new(area);
    let original = window.info();
    let before = PreDragSnapshot {
        bounds: original.bounds,
        normal_bounds: original.normal_bounds,
        display_id: original.display_id,
        maximized: original.maximized,
    };
    window.set_min_width(area.width * 2 / 3);
    let ok = unsafe {
        SetWindowPos(
            window.0,
            null_mut(),
            area.x + 100,
            area.y + 120,
            area.width / 2,
            area.height / 2,
            SWP_NOACTIVATE | SWP_NOZORDER,
        )
    };
    let current = window.info();
    eprintln!(
        "SetWindowPos={ok}，请求外框宽度 {}，实际可见矩形 {:?}",
        area.width / 2,
        current.bounds
    );
    assert_ne!(ok, 0);
    assert!(current.bounds.width > area.width / 2);
    let mut index = WindowIndex::new();
    index.sync_displays(displays);
    index.sync_windows(vec![current.clone()], None);
    let mut engine = PaneSetEngine::new(index, load_stack());
    let plan = engine
        .plan_place_with_options(
            current.identity.id,
            current.display_id,
            ZoneTemplate::TwoColumns,
            0,
            None,
            Some(before),
        )
        .unwrap();
    let target = plan.ops[0].target_bounds;
    let results = driver.apply_batch(&plan.ops);
    let actual = window.info();
    engine.index.sync_windows(vec![actual.clone()], None);
    let report = engine.commit_operation(plan, &results);
    eprintln!("目标 {target:?}，实际 {:?}，结果 {report:?}", actual.bounds);
    assert_ne!(current.bounds, actual.bounds);
    assert!(actual.bounds.width > target.width);
    assert!(!results[0].success);
    assert!(!results[0].elevated);
    assert!(!report.all_succeeded());
    assert!(report.notice.contains("撤销"));
    let saved = report.snapshot_id.unwrap();
    let mut engine = PaneSetEngine::new(engine.index, load_stack());
    assert_eq!(engine.snapshots.peek().unwrap().id, saved);
    engine.index.sync_windows(vec![actual.clone()], None);

    let retry = engine
        .plan_place(
            current.identity.id,
            current.display_id,
            ZoneTemplate::TwoColumns,
            0,
        )
        .unwrap();
    let results = driver.apply_batch(&retry.ops);
    engine.index.sync_windows(vec![window.info()], None);
    let report = engine.commit_operation(retry, &results);
    assert_eq!(window.info(), actual);
    assert!(!report.all_succeeded());
    assert!(report.snapshot_id.is_none());
    assert_eq!(engine.snapshots.peek().unwrap().id, saved);

    window.set_min_width(area.width * 7 / 8);
    let undo = engine.plan_undo().unwrap();
    let results = driver.apply_batch(&undo.ops);
    assert_ne!(window.info().bounds, original.bounds);
    assert!(!engine.commit_undo(undo, &results).all_succeeded());

    let mut engine = PaneSetEngine::new(engine.index, load_stack());
    assert_eq!(engine.snapshots.peek().unwrap().id, saved);
    window.set_min_width(0);
    engine.index.sync_windows(vec![window.info()], None);
    let undo = engine.plan_undo().unwrap();
    let results = driver.apply_batch(&undo.ops);
    let report = engine.commit_undo(undo, &results);
    assert!(report.all_succeeded(), "{report:?}");
    assert_eq!(window.info(), original);
    assert!(load_stack().is_empty());
}

#[test]
#[ignore = "仅在隔离的非活动 Windows 桌面运行"]
fn normal_and_maximized_round_trip() {
    assert!(std::env::var_os("PANESET_QA_DIR").is_some());
    let driver = WindowsDriver::new();
    let displays = driver.list_displays().unwrap();
    for source in &displays {
        for dest in &displays {
            for maximized in [false, true] {
                let window = Window::new(source.work_area);
                if maximized {
                    unsafe { ShowWindow(window.0, SW_MAXIMIZE) };
                }
                let original = window.info();
                assert_eq!(original.display_id, source.id);
                assert_eq!(original.maximized, maximized);
                let mut index = WindowIndex::new();
                index.sync_displays(displays.clone());
                index.sync_windows(vec![original.clone()], None);
                let mut engine = PaneSetEngine::new(index, SnapshotStack::in_memory(4));
                let plan = engine
                    .plan_place(original.identity.id, dest.id, ZoneTemplate::TwoColumns, 1)
                    .unwrap();
                let target = plan.ops[0].target_bounds;
                let results = driver.apply_batch(&plan.ops);
                let report = engine.commit_operation(plan, &results);
                let actual = window.info();
                eprintln!(
                    "投放 {:?} 至 {:?}，原最大化状态 {maximized}",
                    source.id, dest.id
                );
                assert!(report.all_succeeded(), "{report:?}");
                assert_eq!(actual.bounds, target);
                assert_eq!(actual.display_id, dest.id);
                assert!(!actual.maximized);
                engine.index.sync_windows(vec![actual], None);
                let undo = engine.plan_undo().unwrap();
                let results = driver.apply_batch(&undo.ops);
                let report = engine.commit_undo(undo, &results);
                assert!(report.all_succeeded(), "{report:?}");
                assert_eq!(window.info(), original);
                assert!(engine.snapshots.is_empty());
            }
        }
    }
}
