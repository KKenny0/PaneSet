use super::*;

mod windows_drag;
use crate::replacement::Target;
use paneset_protocol::ReplacementGuard;

fn preview() -> (DragPlacementStateMachine, DragOverlayFrame) {
    let mut machine = DragPlacementStateMachine::new();
    let work_area = Rect::new(0, 0, 1920, 1080);
    let template = machine.active_template();
    let view = DragZoneView {
        work_area,
        zones: zones(work_area, template, 8).unwrap(),
        toolbar: compute_drag_toolbar(work_area, DpiScale::from_dpi(144)),
    };
    machine.start(true, false, Rect::new(0, 0, 600, 480));
    machine.sample(
        true,
        true,
        Point::new(300, 500),
        Rect::new(100, 100, 600, 480),
        &view,
    );
    let frame = DragOverlayFrame {
        work_area,
        dpi: 144,
        view,
        active_template: template,
        hit_zone: machine.hit_zone_index(),
        source_title: String::new(),
        modifier_label: String::new(),
    };
    (machine, frame)
}

#[test]
fn only_the_presented_zone_can_be_dropped() {
    let (machine, frame) = preview();
    let view = &frame.view;
    let mut hooks = HookState::default();
    assert!(hooks.publish_preview(DragDestination::preview(&frame, None)));
    hooks.release = Some((Point::new(410, 600), Instant::now()));
    let expected = machine.should_commit(view, true, false).unwrap();
    assert_eq!(
        hooks.confirmed_drop(&machine, view, None, false),
        Ok(DragDestination::Zone(expected))
    );
    assert!(hooks.confirmed_drop(&machine, view, None, true).is_err());
    for pointer in [
        Point::new(1400, 600),
        Point::new(960, 600),
        Point::new(view.toolbar.bounds.x + 2, view.toolbar.bounds.y + 2),
    ] {
        hooks.release = Some((pointer, Instant::now()));
        assert!(hooks.confirmed_drop(&machine, view, None, false).is_err());
    }
    hooks.release = Some((Point::new(300, 500), Instant::now()));
    assert!(hooks.route(TemplateAction::Select(ZoneTemplate::Grid)));
    assert!(hooks.confirmed_drop(&machine, view, None, false).is_err());
    hooks.pending = None;
    assert!(!hooks.publish_preview(DragDestination::preview(&frame, None)));
    assert!(hooks.confirmed_drop(&machine, view, None, false).is_err());
    hooks.release = None;
    assert!(hooks.publish_preview(DragDestination::preview(&frame, None)));
    hooks.suspend();
    hooks.release = Some((Point::new(300, 500), Instant::now()));
    assert!(hooks.confirmed_drop(&machine, view, None, false).is_err());
}

#[test]
fn replacement_cannot_change_identity_or_fall_back_to_a_zone() {
    let (machine, frame) = preview();
    let view = &frame.view;
    let mut target = Target {
        group_id: 1,
        source_id: WindowId(10),
        target_id: WindowId(20),
        index: 0,
        guard: ReplacementGuard {
            source_instance: 11,
            target_instance: 21,
            target_bounds: view.zones[0],
        },
    };
    let mut hooks = HookState {
        shown: DragDestination::preview(&frame, Some(target)),
        release: Some((Point::new(300, 500), Instant::now())),
        ..Default::default()
    };
    let confirm = |state: &HookState, hit| state.confirmed_drop(&machine, view, hit, false);
    assert_eq!(
        confirm(&hooks, Some(target)),
        Ok(DragDestination::Replace(target))
    );
    assert!(confirm(&hooks, None).is_err());
    target.guard.target_instance += 1;
    assert!(confirm(&hooks, Some(target)).is_err());
    hooks.shown = DragDestination::preview(&frame, None);
    assert!(confirm(&hooks, Some(target)).is_err());
    hooks.release = None;
    hooks.cancelled = true;
    assert!(!hooks.publish_preview(DragDestination::preview(&frame, Some(target))));
    assert!(hooks.shown.is_none());
}

#[test]
fn release_during_repaint_of_an_already_shown_zone() {
    let (machine, frame) = preview();
    let destination = DragDestination::preview(&frame, None).unwrap();
    let mut hooks = HookState::default();
    assert!(hooks.publish_preview(Some(destination.clone())));
    hooks.release = Some((Point::new(310, 510), Instant::now()));
    assert!(!hooks.publish_preview(Some(destination.clone())));
    assert_eq!(
        hooks.confirmed_drop(&machine, &frame.view, None, false),
        Ok(destination)
    );
}

#[test]
fn release_requires_one_current_target_and_excludes_the_entire_toolbar() {
    let (machine, frame) = preview();
    let view = &frame.view;
    let dock = view.toolbar.bounds;
    let destination = DragDestination::preview(&frame, None);
    let mut hooks = HookState::default();
    assert!(hooks.publish_preview(destination.clone()));
    for (point, reason) in [
        (
            Point::new(dock.x + 8, dock.y + dock.height - 3),
            DropBlock::Toolbar,
        ),
        (Point::new(960, 600), DropBlock::Gap),
        (Point::new(-1, 600), DropBlock::Display),
        (Point::new(1100, 600), DropBlock::Changed),
    ] {
        hooks.release = Some((point, Instant::now()));
        assert_eq!(
            hooks.confirmed_drop(&machine, view, None, false),
            Err(reason)
        );
    }
    let point = Point::new(200, 600);
    hooks.release = Some((point, Instant::now() - Duration::from_secs(2)));
    assert_eq!(
        hooks.confirmed_drop(&machine, view, None, false),
        Err(DropBlock::Stale)
    );
    hooks.release = Some((point, Instant::now()));
    assert!(!hooks.publish_preview(None));
    assert_eq!(
        hooks.confirmed_drop(&machine, view, None, false),
        Err(DropBlock::Changed)
    );
    assert!(!hooks.publish_preview(destination));
    assert_eq!(
        hooks.confirmed_drop(&machine, view, None, false),
        Err(DropBlock::Changed)
    );
}
