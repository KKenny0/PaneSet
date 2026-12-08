use std::fs;
use std::path::PathBuf;

use paneset_core::{
    DEFAULT_GAP, IndexEvent, LayoutError, OverviewSelection, PaneSetEngine, SnapshotStack,
    WindowIndex, WindowOpResult, arrange,
};
use paneset_protocol::{
    ArrangementKind, DisplayArea, DisplayId, Rect, SnapshotKind, WindowId, WindowIdentity,
    WindowInfo,
};

fn display(id: u64, x: i32) -> DisplayArea {
    DisplayArea {
        id: DisplayId(id),
        name: format!("显示器 {id}"),
        work_area: Rect::new(x, 40, 2560, 1400),
        bounds: Rect::new(x, 0, 2560, 1440),
        scale_factor: 1.0,
        is_primary: id == 1,
    }
}

fn win(id: u64, pid: u32, title: &str, display_id: u64, x: i32, maximized: bool) -> WindowInfo {
    WindowInfo {
        identity: WindowIdentity {
            id: WindowId(id),
            pid,
            thread_id: 1,
            started_ticks: 500_000,
            class_name: "TestWin".into(),
            generation: 0,
        },
        app_name: "App".into(),
        title: title.into(),
        bounds: Rect::new(x, 100, 900, 700),
        normal_bounds: Some(Rect::new(x, 100, 900, 700)),
        display_id: DisplayId(display_id),
        maximized,
        minimized: false,
        elevated: false,
        hidden_by_paneset: false,
    }
}

#[test]
fn finding_5_persisted_undo_survives_restart_with_changed_z_order() {
    let dir = std::env::temp_dir().join(format!("paneset-reg5-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let path = dir.join("snapshots.json");

    let w1 = win(101, 1001, "Doc A", 1, 100, false);
    let w2 = win(102, 1002, "Doc B", 1, 300, false);

    {
        let mut idx = WindowIndex::new();
        idx.sync_displays(vec![display(1, 0)]);
        idx.sync_windows(vec![w1.clone(), w2.clone()], Some(WindowId(101)));
        let (stack, _) = SnapshotStack::load_or_create(path.clone(), 16);
        let mut engine = PaneSetEngine::new(idx, stack);

        let plan = engine
            .plan_arrange(
                &[WindowId(101), WindowId(102)],
                None,
                ArrangementKind::Columns,
                None,
            )
            .unwrap();
        let results: Vec<_> = plan
            .ops
            .iter()
            .map(|op| WindowOpResult {
                window_id: op.window_id,
                success: true,
                elevated: false,
                message: "已排布".into(),
            })
            .collect();
        engine.commit_operation(plan, &results);
    }

    // Restart with reversed Z-order and a new unrelated window 103
    {
        let mut idx = WindowIndex::new();
        idx.sync_displays(vec![display(1, 0)]);
        let w3 = win(103, 1003, "New", 1, 500, false);
        idx.sync_windows(vec![w3, w2, w1], Some(WindowId(103)));
        let (stack, warn) = SnapshotStack::load_or_create(path.clone(), 16);
        assert!(warn.is_none());
        let mut engine = PaneSetEngine::new(idx, stack);

        let undo = engine.plan_undo().unwrap();
        assert_eq!(
            undo.ops.len(),
            2,
            "both live windows must restore after Z-order shift"
        );
        assert!(undo.skipped.is_empty());
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn finding_6_huge_count_does_not_panic_in_layout_or_mru() {
    let area = Rect::new(0, 0, 2560, 1440);
    assert_eq!(
        arrange(area, usize::MAX, ArrangementKind::Columns, DEFAULT_GAP),
        Err(LayoutError::TooManyWindows)
    );
    let mut idx = WindowIndex::new();
    idx.sync_windows(
        vec![win(1, 10, "A", 1, 0, false), win(2, 20, "B", 1, 100, false)],
        Some(WindowId(1)),
    );
    let mru = idx.mru_targets(usize::MAX, None);
    assert_eq!(mru.len(), 2);
}

#[test]
fn finding_10_snapshot_pop_rolls_back_when_persist_fails() {
    let dir = std::env::temp_dir().join(format!("paneset-reg10-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    // Point snapshot path at a directory so writing temp/renaming onto it fails.
    let target_is_dir = dir.join("snapshots.json");
    fs::create_dir_all(&target_is_dir).unwrap();

    let (mut stack, _) = SnapshotStack::load_or_create(target_is_dir.clone(), 8);
    // Inject one entry via in-memory push on a writable file, then swap path by testing pop failure:
    // Actually push() itself rolls back on persist failure too — verify push rollback first!
    let snap = paneset_protocol::WindowStateSnapshot {
        identity: win(1, 10, "A", 1, 0, false).identity,
        title: "A".into(),
        bounds: Rect::new(0, 0, 800, 600),
        normal_bounds: None,
        display_id: DisplayId(1),
        maximized: false,
        was_hidden: false,
    };
    assert!(
        stack
            .push("fail", SnapshotKind::Arrange, vec![snap.clone()])
            .is_err()
    );
    assert!(stack.is_empty(), "push must roll back on persist error");

    // Now write a valid snapshot file, make its parent read-only (on Unix) or replace target with a dir
    let file_path = dir.join("real.json");
    let (mut stack2, _) = SnapshotStack::load_or_create(file_path.clone(), 8);
    stack2
        .push("ok", SnapshotKind::Arrange, vec![snap])
        .unwrap();
    assert_eq!(stack2.len(), 1);

    // Replace file_path with a non-empty directory so rename/remove fails on pop
    fs::remove_file(&file_path).unwrap();
    fs::create_dir_all(file_path.join("blocker")).unwrap();
    assert!(stack2.pop().is_err());
    assert_eq!(stack2.len(), 1, "pop must roll back on persist error");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn finding_11_u64_max_snapshot_id_does_not_panic_on_load() {
    let dir = std::env::temp_dir().join(format!("paneset-reg11-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path: PathBuf = dir.join("snapshots.json");
    fs::write(
        &path,
        r#"{"version":1,"next_id":1,"entries":[{"id":18446744073709551615,"created_unix_ms":0,"label":"max","kind":"arrange","windows":[]}]}"#,
    )
    .unwrap();

    let (stack, warn) = SnapshotStack::load_or_create(path, 16);
    assert!(warn.is_some());
    assert!(stack.is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn finding_23_undo_maximized_window_across_displays_unmaximizes_first() {
    let mut idx = WindowIndex::new();
    idx.sync_displays(vec![display(1, 0), display(2, 2560)]);
    let orig = win(101, 1001, "Excel", 2, 2600, true);
    idx.sync_windows(vec![orig], Some(WindowId(101)));

    let mut engine = PaneSetEngine::new(idx, SnapshotStack::in_memory(8));
    let plan = engine
        .plan_place(
            WindowId(101),
            DisplayId(1),
            paneset_protocol::ZoneTemplate::TwoColumns,
            0,
        )
        .unwrap();
    engine.commit_operation(
        plan,
        &[WindowOpResult {
            window_id: WindowId(101),
            success: true,
            elevated: false,
            message: "ok".into(),
        }],
    );

    // User maximizes window 101 on Display 1 before Undo
    let mut moved_max = win(101, 1001, "Excel", 1, 0, true);
    moved_max.identity.generation = engine
        .index
        .window(WindowId(101))
        .unwrap()
        .identity
        .generation;
    engine
        .index
        .sync_windows(vec![moved_max], Some(WindowId(101)));

    let undo = engine.plan_undo().unwrap();
    assert_eq!(undo.ops.len(), 1);
    assert!(
        undo.ops[0].unmaximize,
        "must unmaximize when moving across displays"
    );
    assert!(undo.ops[0].restore_maximized);
    assert!(undo.ops[0].normal_bounds.is_some());
}

#[test]
fn finding_26_mru_preserves_focus_for_newly_opened_window() {
    let mut idx = WindowIndex::new();
    let w1 = win(101, 1, "A", 1, 0, false);
    let w2 = win(102, 2, "B", 1, 100, false);
    let w3 = win(103, 3, "New", 1, 200, false);
    idx.sync_windows(vec![w1.clone(), w2.clone()], Some(WindowId(101)));

    // FocusChanged arrives for w3 before sync_windows learns about w3
    idx.apply_event(IndexEvent::FocusChanged(WindowId(103)));
    idx.apply_event(IndexEvent::FocusChanged(WindowId(102)));
    idx.sync_windows(vec![w1, w2, w3], Some(WindowId(102)));

    let mru = idx.mru_targets(2, None);
    assert_eq!(mru[0].identity.id, WindowId(102));
    assert_eq!(mru[1].identity.id, WindowId(103));
}

#[test]
fn finding_28_overview_move_selected_extreme_delta_does_not_panic() {
    let w1 = win(1, 1, "A", 1, 0, false);
    let w2 = win(2, 2, "B", 1, 100, false);
    let mut sel =
        OverviewSelection::new(vec![w1, w2], Some(WindowId(1)), Rect::new(0, 0, 1920, 1080));
    sel.set_selected(1, true);
    sel.move_selected(1, isize::MAX);
    sel.move_selected(1, isize::MIN);
    assert_eq!(sel.selected().len(), 2);
}
