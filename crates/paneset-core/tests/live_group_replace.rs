use std::fs;

use paneset_core::{IndexEvent, PaneSetEngine, SnapshotStack, WindowIndex, WindowOpResult};
use paneset_protocol::{
    ArrangementKind, Command, DisplayArea, DisplayId, PreDragSnapshot, Rect, ResponsePayload,
    SnapshotKind, WindowId, WindowIdentity, WindowInfo,
};

const A: WindowId = WindowId(100);
const B: WindowId = WindowId(200);
const C: WindowId = WindowId(300);
const D: WindowId = WindowId(400);
const SCREEN: DisplayId = DisplayId(1);
const LEFT: DisplayId = DisplayId(2);
const ORIGINAL: Rect = Rect::new(120, 130, 800, 620);
const DRAGGED: Rect = Rect::new(400, 230, 820, 540);
const RIGHT_PANE: Rect = Rect::new(1220, 0, 780, 1100);
const FIXED: Rect = Rect::new(0, 0, 1220, 1100);

fn window(id: WindowId, bounds: Rect) -> WindowInfo {
    WindowInfo {
        identity: WindowIdentity {
            id,
            pid: 5200,
            thread_id: 5400,
            started_ticks: 638700000000000000,
            class_name: "Chrome_WidgetWin_1".into(),
            generation: 0,
        },
        app_name: "msedge".into(),
        title: "合同.pdf".into(),
        bounds,
        normal_bounds: Some(bounds),
        display_id: SCREEN,
        maximized: false,
        minimized: false,
        elevated: false,
        hidden_by_paneset: false,
    }
}

fn pre_drag() -> PreDragSnapshot {
    PreDragSnapshot {
        bounds: Rect::new(-1920, 0, 1920, 1080),
        normal_bounds: Some(Rect::new(-1520, 90, 820, 540)),
        display_id: LEFT,
        maximized: true,
    }
}

fn results(ids: &[WindowId]) -> Vec<WindowOpResult> {
    ids.iter()
        .map(|&window_id| WindowOpResult {
            window_id,
            success: true,
            elevated: false,
            message: String::new(),
        })
        .collect()
}

fn setup(stack: SnapshotStack) -> PaneSetEngine {
    let mut index = WindowIndex::new();
    index.sync_displays(
        [
            (SCREEN, Rect::new(0, 0, 2000, 1100)),
            (LEFT, pre_drag().bounds),
        ]
        .into_iter()
        .map(|(id, bounds)| DisplayArea {
            id,
            name: format!("DISPLAY{}", id.0),
            work_area: bounds,
            bounds,
            scale_factor: 1.0,
            is_primary: id == SCREEN,
        })
        .collect(),
    );
    index.sync_windows(
        vec![
            window(A, Rect::new(80, 80, 650, 700)),
            window(B, ORIGINAL),
            window(C, DRAGGED),
            window(D, Rect::new(40, 40, 500, 650)),
        ],
        Some(C),
    );
    let mut engine = PaneSetEngine::new(index, stack);
    let kind = ArrangementKind::Columns;
    let (plan, display, gap) = engine
        .plan_live_group_create(&[A, B], Some(SCREEN), kind, Some(0))
        .unwrap();
    engine.commit_live_group_create(plan, &results(&[A, B]), &display, kind, gap, 1);
    engine.plan_live_group_resize(0, 6100, 2).unwrap();
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(A, FIXED)));
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(B, RIGHT_PANE)));
    engine.set_live_group_sync_scroll(true).unwrap();
    engine
}

fn replace(engine: &mut PaneSetEngine) {
    let plan = engine
        .plan_live_group_replace(1, B, C, Some(pre_drag()))
        .unwrap();
    assert_eq!(
        plan.ops
            .each_ref()
            .map(|op| (op.window_id, op.target_bounds)),
        [(B, ORIGINAL), (C, RIGHT_PANE)]
    );
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(B, ORIGINAL)));
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(C, RIGHT_PANE)));
    let report = engine.commit_live_group_replace(&plan, &results(&[B, C]));
    assert!(report.all_succeeded(), "{}", report.notice);
}

#[test]
fn drag_replaces_one_slot_and_undo_restores_membership_and_cross_display_placement() {
    let mut engine = setup(SnapshotStack::in_memory(8));
    let before = engine.live_group_info().unwrap();
    replace(&mut engine);
    let mut expected = before.clone();
    expected.member_ids[1] = C;
    assert_eq!(engine.live_group_info(), Some(expected.clone()));
    let payload = ResponsePayload::LiveGroup(Some(expected));
    assert_eq!(
        serde_json::to_value(&payload).unwrap()["type"],
        "live-group"
    );
    engine.set_live_group_sync_scroll(false).unwrap();
    let undo = engine.plan_undo().unwrap();
    assert_eq!(undo.ops.len(), 2);
    let restore = undo.ops.iter().find(|op| op.window_id == C).unwrap();
    assert_eq!(restore.target_display, LEFT);
    assert_eq!(restore.normal_bounds, pre_drag().normal_bounds);
    assert_eq!(restore.target_bounds, pre_drag().bounds);
    assert!(restore.restore_maximized);
    assert_eq!(
        undo.ops
            .iter()
            .find(|op| op.window_id == B)
            .unwrap()
            .target_bounds,
        RIGHT_PANE
    );
    let mut original = window(C, pre_drag().bounds);
    original.display_id = LEFT;
    original.maximized = true;
    original.normal_bounds = pre_drag().normal_bounds;
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(original));
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(B, RIGHT_PANE)));
    assert!(engine.commit_undo(undo, &results(&[C, B])).all_succeeded());
    assert_eq!(engine.live_group_info(), Some(before));
    let undo_create = engine.plan_undo().unwrap();
    assert_eq!(undo_create.ops[1].window_id, B);
    assert_eq!(undo_create.ops[1].target_bounds, ORIGINAL);
    assert!(engine.live_group.is_none());
    assert!(engine.snapshots.is_empty());
}

#[test]
fn undo_restores_disabled_scroll_after_enabling_it_for_the_incoming_window() {
    let mut engine = setup(SnapshotStack::in_memory(8));
    engine.set_live_group_sync_scroll(false).unwrap();
    let mut old = window(B, RIGHT_PANE);
    old.app_name = "editor".into();
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(old.clone()));
    assert!(!engine.live_group_info().unwrap().sync_scroll_eligible);
    replace(&mut engine);
    engine.set_live_group_sync_scroll(true).unwrap();
    let mut displaced = old.clone();
    displaced.bounds = ORIGINAL;
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(displaced));
    let undo = engine.plan_undo().unwrap();
    engine.index.apply_event(IndexEvent::WindowUpserted(old));
    let mut source = window(C, pre_drag().bounds);
    source.display_id = LEFT;
    source.maximized = true;
    source.normal_bounds = pre_drag().normal_bounds;
    engine.index.apply_event(IndexEvent::WindowUpserted(source));
    assert!(engine.commit_undo(undo, &results(&[C, B])).all_succeeded());
    assert!(!engine.live_group.as_ref().unwrap().sync_scroll);
    assert_eq!(engine.live_group_info().unwrap().member_ids, [A, B]);
}

fn restore_pair(engine: &mut PaneSetEngine, undo: paneset_core::engine::PlannedUndo) {
    for op in &undo.ops {
        let mut live = window(op.window_id, op.target_bounds);
        live.display_id = op.target_display;
        live.maximized = op.restore_maximized;
        live.normal_bounds = op.normal_bounds;
        engine.index.apply_event(IndexEvent::WindowUpserted(live));
    }
    assert!(engine.commit_undo(undo, &results(&[A, C])).all_succeeded());
    assert!(engine.live_group.is_none());
}

#[test]
fn dissolve_consumes_only_this_groups_history_and_restores_the_current_pair() {
    let mut engine = setup(SnapshotStack::in_memory(8));
    let unrelated = engine
        .snapshots
        .push("单窗", SnapshotKind::SingleDrop, vec![])
        .unwrap();
    replace(&mut engine);
    let undo = engine.plan_live_group_dissolve(true).unwrap().unwrap();
    assert_eq!(undo.ops.len(), 2);
    assert_eq!(undo.ops[0].window_id, A);
    assert_eq!(undo.ops[0].target_bounds, Rect::new(80, 80, 650, 700));
    assert_eq!(undo.ops[1].window_id, C);
    assert_eq!(undo.ops[1].target_bounds, pre_drag().bounds);
    assert_eq!(undo.ops[1].target_display, LEFT);
    assert!(undo.ops[1].restore_maximized);
    assert_eq!(engine.snapshots.len(), 3);
    assert!(engine.live_group.is_some());
    restore_pair(&mut engine, undo);
    assert_eq!(engine.snapshots.len(), 1);
    assert_eq!(engine.snapshots.peek().unwrap().id, unrelated);
}

#[test]
fn previous_replacements_survive_eviction_and_keyboard_undo() {
    let mut engine = setup(SnapshotStack::in_memory(2));
    replace(&mut engine);
    let plan = engine.plan_live_group_replace(1, C, D, None).unwrap();
    assert_eq!(plan.ops[0].target_bounds, pre_drag().bounds);
    let mut c = window(C, pre_drag().bounds);
    c.maximized = true;
    c.display_id = LEFT;
    c.normal_bounds = pre_drag().normal_bounds;
    engine.index.apply_event(IndexEvent::WindowUpserted(c));
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(D, RIGHT_PANE)));
    assert!(
        engine
            .commit_live_group_replace(&plan, &results(&[C, D]))
            .all_succeeded()
    );
    assert_eq!(engine.snapshots.len(), 2);
    let undo = engine.plan_undo().unwrap();
    assert_eq!(undo.ops[0].target_bounds, Rect::new(40, 40, 500, 650));
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(C, RIGHT_PANE)));
    engine.index.apply_event(IndexEvent::WindowUpserted(window(
        D,
        Rect::new(40, 40, 500, 650),
    )));
    assert!(engine.commit_undo(undo, &results(&[D, C])).all_succeeded());
    let dissolve = engine.plan_live_group_dissolve(true).unwrap().unwrap();
    assert_eq!(dissolve.ops[1].window_id, C);
    assert_eq!(dissolve.ops[1].target_bounds, pre_drag().bounds);
}

#[test]
fn unavailable_windows_wrong_members_and_reused_handles_fail_before_any_commit() {
    let mut engine = setup(SnapshotStack::in_memory(8));
    for (id, target, new) in [
        (2, B, C),
        (1, C, D),
        (1, A, A),
        (1, A, B),
        (1, B, WindowId(900)),
    ] {
        assert!(
            engine
                .plan_live_group_replace(id, target, new, None)
                .is_err()
        );
    }
    for bad in [
        PreDragSnapshot {
            display_id: DisplayId(7),
            ..pre_drag()
        },
        PreDragSnapshot {
            bounds: Rect::new(i32::MAX, 0, 300, 300),
            ..pre_drag()
        },
    ] {
        assert!(engine.plan_live_group_replace(1, B, C, Some(bad)).is_err());
    }
    for state in 0..4 {
        let mut new = window(C, DRAGGED);
        match state {
            0 => new.minimized = true,
            1 => new.elevated = true,
            2 => new.hidden_by_paneset = true,
            _ => new.app_name = "notepad".into(),
        }
        engine.index.apply_event(IndexEvent::WindowUpserted(new));
        assert!(engine.plan_live_group_replace(1, B, C, None).is_err());
    }
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(C, DRAGGED)));
    engine.index.apply_event(IndexEvent::WindowDestroyed(A));
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(A, FIXED)));
    assert!(engine.plan_live_group_replace(1, B, C, None).is_err());
    assert!(engine.plan_live_group_replace(1, A, C, None).is_err());
    assert_eq!(engine.snapshots.len(), 1);
}

#[test]
fn incomplete_readback_or_rebuilt_window_preserves_history_and_filters_rollback() {
    let mut engine = setup(SnapshotStack::in_memory(8));
    let before = engine.live_group_info();
    let plan = engine.plan_live_group_replace(1, B, C, None).unwrap();
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(B, ORIGINAL)));
    assert!(
        !engine
            .commit_live_group_replace(&plan, &results(&[B, C]))
            .all_succeeded()
    );
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(C, RIGHT_PANE)));
    assert!(
        !engine
            .commit_live_group_replace(&plan, &results(&[B]))
            .all_succeeded()
    );
    engine.index.apply_event(IndexEvent::WindowDestroyed(C));
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(C, RIGHT_PANE)));
    assert!(
        !engine
            .commit_live_group_replace(&plan, &results(&[B, C]))
            .all_succeeded()
    );
    let rollback = plan.rollback_ops(&engine.index);
    assert_eq!(rollback.len(), 1);
    assert_eq!(rollback[0].window_id, B);
    assert_eq!(rollback[0].target_bounds, RIGHT_PANE);
    assert_eq!(engine.live_group_info(), before);
    assert_eq!(engine.snapshots.len(), 1);
}

#[test]
fn replacement_file_loads_legacy_snapshots_and_rolls_back_failed_writes() {
    let dir = std::env::temp_dir().join(format!("paneset-replace-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("snapshots.json");
    fs::write(&path, r#"{"version":1,"next_id":2,"entries":[{"id":1,"created_unix_ms":1,"label":"旧排布","kind":"arrange","windows":[]}]}"#).unwrap();
    let (stack, warning) = SnapshotStack::load_or_create(path.clone(), 8);
    assert!(warning.is_none());
    let mut engine = setup(stack);
    replace(&mut engine);
    let saved = fs::read(&path).unwrap();
    let copy = dir.join("reload.json");
    fs::write(&copy, &saved).unwrap();
    let (mut loaded, warning) = SnapshotStack::load_or_create(copy.clone(), 8);
    assert!(warning.is_none());
    assert_eq!(loaded.len(), 3);
    let origin = loaded.take_by_id(2).unwrap().unwrap();
    assert_eq!(origin.windows[1].identity.id, C);
    assert_eq!(origin.windows[1].bounds, pre_drag().bounds);
    assert_eq!(loaded.peek().unwrap().label, "旧排布");
    let before = engine.live_group_info();
    let blocked = path.with_file_name(format!("snapshots.json.tmp.{}", std::process::id()));
    fs::create_dir(&blocked).unwrap();
    let plan = engine.plan_live_group_replace(1, A, D, None).unwrap();
    engine.index.apply_event(IndexEvent::WindowUpserted(window(
        A,
        Rect::new(80, 80, 650, 700),
    )));
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(D, FIXED)));
    assert!(
        !engine
            .commit_live_group_replace(&plan, &results(&[A, D]))
            .all_succeeded()
    );
    assert_eq!(engine.live_group_info(), before);
    assert_eq!(engine.snapshots.len(), 3);
    let pending = engine.plan_live_group_dissolve(true).unwrap().unwrap();
    assert_eq!(engine.live_group_info(), before);
    let report = engine.commit_undo(pending, &[]);
    assert!(!report.all_succeeded());
    assert!(report.notice.contains("保留原快照"), "{}", report.notice);
    assert_eq!(engine.snapshots.len(), 3);
    assert_eq!(fs::read(&path).unwrap(), saved);
    fs::remove_dir(&blocked).unwrap();
    let checkpoint = plan.rollback_checkpoint(&engine.snapshots).unwrap();
    let (mut resumed, warning) = SnapshotStack::load_or_create(path.clone(), 8);
    assert!(warning.is_none());
    assert_eq!(resumed.summaries(), checkpoint.summaries());
    assert_eq!(resumed.peek().unwrap().windows.len(), 2);
    resumed.retain_unrestored(&[A]).unwrap();
    let (retry, warning) = SnapshotStack::load_or_create(path.clone(), 8);
    assert!(warning.is_none());
    let remaining = retry.peek().unwrap();
    assert!(remaining.requires_readback());
    assert_eq!(remaining.windows.len(), 1);
    assert_eq!(remaining.windows[0].identity.id, D);
    assert_eq!(remaining.windows[0].bounds, Rect::new(40, 40, 500, 650));
    assert_eq!(retry.summaries()[1..], engine.snapshots.summaries());
    fs::remove_file(copy).unwrap();
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn three_members_keep_their_slots_across_two_replacements_and_undo_retry() {
    let mut engine = setup(SnapshotStack::in_memory(8));
    let kind = ArrangementKind::MainAndOthers;
    let (plan, display, gap) = engine
        .plan_live_group_create(&[A, B, C], Some(SCREEN), kind, Some(0))
        .unwrap();
    engine.commit_live_group_create(plan, &results(&[A, B, C]), &display, kind, gap, 3);
    engine.plan_live_group_resize(0, 6100, 4).unwrap();
    let upper = Rect::new(1220, 0, 780, 550);
    let lower = Rect::new(1220, 550, 780, 550);
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(B, upper)));
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(C, lower)));
    let original = engine.set_live_group_sync_scroll(true).unwrap();
    assert_eq!(original.member_bounds, [FIXED, upper, lower]);
    let first = engine.plan_live_group_replace(2, C, D, None).unwrap();
    assert_eq!(first.ops[0].target_bounds, DRAGGED);
    assert_eq!(first.ops[1].target_bounds, lower);
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(C, DRAGGED)));
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(D, lower)));
    assert!(
        engine
            .commit_live_group_replace(&first, &results(&[C, D]))
            .all_succeeded()
    );
    let mut expected = original.clone();
    expected.member_ids[2] = D;
    assert_eq!(engine.live_group_info(), Some(expected.clone()));

    let second = engine.plan_live_group_replace(2, B, C, None).unwrap();
    assert_eq!(second.ops[0].target_bounds, RIGHT_PANE);
    assert_eq!(second.ops[1].target_bounds, upper);
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(B, RIGHT_PANE)));
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(C, upper)));
    assert!(
        engine
            .commit_live_group_replace(&second, &results(&[B, C]))
            .all_succeeded()
    );
    let current = engine.live_group_info().unwrap();
    assert_eq!(current.member_ids, [A, C, D]);
    let undo = engine.plan_undo().unwrap();
    let snapshots = engine.snapshots.summaries();
    assert!(!engine.commit_undo(undo, &[]).all_succeeded());
    assert_eq!(engine.snapshots.summaries(), snapshots);
    assert_eq!(engine.live_group_info(), Some(current));
    let retry = engine.plan_undo().unwrap();
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(C, DRAGGED)));
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(B, upper)));
    assert!(engine.commit_undo(retry, &results(&[C, B])).all_succeeded());
    assert_eq!(engine.live_group_info(), Some(expected));
    let undo_first = engine.plan_undo().unwrap();
    engine.index.apply_event(IndexEvent::WindowUpserted(window(
        D,
        Rect::new(40, 40, 500, 650),
    )));
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(C, lower)));
    assert!(
        engine
            .commit_undo(undo_first, &results(&[D, C]))
            .all_succeeded()
    );
    assert_eq!(engine.live_group_info(), Some(original));
}

#[test]
fn undo_rejects_a_same_title_recreation_and_keeps_dissolve_available() {
    let mut engine = setup(SnapshotStack::in_memory(8));
    replace(&mut engine);
    engine.index.apply_event(IndexEvent::WindowDestroyed(B));
    engine
        .index
        .apply_event(IndexEvent::WindowUpserted(window(B, ORIGINAL)));
    assert!(engine.plan_undo().is_err());
    assert_eq!(engine.snapshots.len(), 2);
    let dissolve = engine.plan_live_group_dissolve(true).unwrap().unwrap();
    assert!(dissolve.ops.iter().all(|op| op.window_id != B));
    assert_eq!(engine.snapshots.len(), 2);
    restore_pair(&mut engine, dissolve);
    assert!(engine.snapshots.is_empty());
}

#[test]
fn replacement_rpc_accepts_keyboard_and_drag_payloads() {
    let raw = r#"{"type":"live-group-replace","group_id":1,"target_id":200,"window_id":300}"#;
    let keyboard: Command = serde_json::from_str(raw).unwrap();
    assert_eq!(
        keyboard,
        Command::LiveGroupReplace {
            guard: None,
            group_id: 1,
            target_id: B,
            window_id: C,
            pre_drag: None
        }
    );
    let drag = Command::LiveGroupReplace {
        guard: Some(paneset_protocol::ReplacementGuard {
            source_instance: 41,
            target_instance: 42,
            target_bounds: Rect::new(240, 0, 400, 500),
        }),
        group_id: 1,
        target_id: B,
        window_id: C,
        pre_drag: Some(pre_drag()),
    };
    let bytes = serde_json::to_vec(&drag).unwrap();
    assert_eq!(serde_json::from_slice::<Command>(&bytes).unwrap(), drag);
}
