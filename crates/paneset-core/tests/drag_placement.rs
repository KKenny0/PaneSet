use paneset_core::{
    DragPlacementStateMachine, DragThumbSlot, DragToolbar, DragZoneView, ZoneTemplateCatalog, zones,
};
use paneset_protocol::{
    Point, Rect,
    ZoneTemplate::{self, *},
};

const START: Rect = Rect::new(10, 20, 600, 400);
const MOVED: Rect = Rect::new(110, 20, 600, 400);
const SCALED: Rect = Rect::new(110, 20, 900, 600);
const TARGET: Point = Point::new(900, 650);

fn view(x: i32) -> DragZoneView {
    let work_area = Rect::new(x, 0, 1220, 820);
    DragZoneView {
        work_area,
        zones: zones(work_area, TwoColumns, 20).unwrap(),
        toolbar: DragToolbar {
            bounds: Rect::new(x + 328, 8, 564, 66),
            slots: ZoneTemplateCatalog::ORDER
                .into_iter()
                .enumerate()
                .map(|(i, template)| DragThumbSlot {
                    template,
                    rect: Rect::new(x + 338 + 92 * i as i32, 16, 84, 50),
                })
                .collect(),
        },
    }
}

#[test]
fn drag_switches_at_the_pointer_and_commits_the_new_geometry() {
    let mut view = view(0);
    let mut drag = DragPlacementStateMachine::new();
    drag.start(true, false, START);
    drag.sample(true, true, TARGET, MOVED, &view);
    let expected: [(ZoneTemplate, usize, Rect); 6] = [
        (TwoColumns, 1, Rect::new(620, 0, 600, 820)),
        (MainAndSide, 1, Rect::new(820, 0, 400, 820)),
        (Grid, 3, Rect::new(620, 420, 600, 400)),
        (ThreeColumns, 2, Rect::new(826, 0, 394, 820)),
        (TwoRows, 1, Rect::new(0, 420, 1220, 400)),
        (SideAndMain, 1, Rect::new(420, 0, 800, 820)),
    ];
    for (i, (template, zone_index, zone)) in expected.into_iter().enumerate() {
        let choice = ZoneTemplateCatalog::ORDER[i];
        assert_eq!(choice, template);
        assert_eq!(ZoneTemplateCatalog::number(choice), i + 1);
        drag.update_template(Some(choice), TARGET, &mut view, 20);
        assert_eq!(drag.hit_zone_index(), Some(zone_index));
        let drop = drag.should_commit(&view, true, false).unwrap();
        assert_eq!(
            (drop.template, drop.zone_index, drop.zone),
            (template, zone_index, zone)
        );
    }
    assert_eq!(ZoneTemplateCatalog::step(SideAndMain, 1), TwoColumns);
    assert_eq!(ZoneTemplateCatalog::step(TwoColumns, -1), SideAndMain);
}

#[test]
fn drag_hover_and_keyboard_share_the_toolbar_exclusion() {
    let mut view = view(0);
    let mut drag = DragPlacementStateMachine::new();
    drag.start(true, false, START);
    drag.sample(true, true, TARGET, MOVED, &view);
    let slot = Point::new(525, 30);
    drag.update_template(None, slot, &mut view, 20);
    assert_eq!(drag.active_template(), Grid);
    drag.update_template(Some(MainAndSide), slot, &mut view, 20);
    drag.update_template(None, slot, &mut view, 20);
    assert_eq!(drag.active_template(), MainAndSide);
    for pt in [
        slot,
        Point::new(424, 30),
        Point::new(332, 12),
        Point::new(810, 600),
    ] {
        drag.update_template(None, pt, &mut view, 20);
        assert_eq!(drag.hit_zone_index(), None);
        assert!(drag.should_commit(&view, true, false).is_none());
    }
    drag.update_template(None, TARGET, &mut view, 20);
    assert_eq!(drag.hit_zone_index(), Some(1));
    drag.update_template(None, slot, &mut view, 20);
    assert_eq!(drag.active_template(), Grid);
}

#[test]
fn drag_needs_motion_primary_release_and_exact_modifier() {
    let mut view = view(0);
    let mut drag = DragPlacementStateMachine::new();
    drag.start(true, false, START);
    drag.sample(true, true, TARGET, START, &view);
    assert!(!drag.is_dragging());
    drag.update_template(Some(Grid), TARGET, &mut view, 20);
    assert_eq!(drag.active_template(), TwoColumns);
    drag.sample(false, true, TARGET, MOVED, &view);
    assert!(drag.is_dragging());
    assert!(!drag.session_engaged());
    drag.sample(true, true, TARGET, MOVED, &view);
    assert!(drag.should_commit(&view, false, false).is_none());
    assert!(drag.should_commit(&view, true, true).is_none());
    assert!(drag.should_commit(&view, true, false).is_some());
    drag.sample(false, true, TARGET, MOVED, &view);
    assert!(drag.should_commit(&view, true, false).is_none());
    drag.sample(true, true, Point::new(-1, 400), MOVED, &view);
    assert!(!drag.session_engaged());
    drag.end();
    assert!(!drag.is_dragging());
}

#[test]
fn drag_cancellation_and_resize_persist_until_the_next_session() {
    let view = view(0);
    let mut drag = DragPlacementStateMachine::new();
    for (escape, right) in [(true, false), (false, true), (false, false)] {
        drag.start(true, false, START);
        drag.sample(true, true, TARGET, MOVED, &view);
        assert!(drag.session_engaged());
        if escape || right {
            drag.observe_cancel(escape, right);
        } else {
            drag.sample(
                true,
                true,
                TARGET,
                Rect {
                    width: 620,
                    ..MOVED
                },
                &view,
            );
        }
        drag.sample(true, true, TARGET, MOVED, &view);
        assert!(!drag.is_dragging());
        assert!(drag.should_commit(&view, true, false).is_none());
        drag.end();
    }
}

#[test]
fn size_before_dpi_restores_the_hit_only_after_confirmation() {
    let view = view(0);
    let mut drag = DragPlacementStateMachine::new();
    drag.start(true, false, START);
    drag.sample(true, true, TARGET, MOVED, &view);
    drag.sample(true, true, TARGET, SCALED, &view);
    assert!(drag.should_commit(&view, true, false).is_none());
    drag.sample(true, true, TARGET, SCALED, &view);
    drag.rebase_for_dpi_change(SCALED, 96, 144);
    drag.sample(true, true, TARGET, SCALED, &view);
    assert_eq!(drag.hit_zone_index(), Some(1));
    assert!(drag.should_commit(&view, true, false).is_some());
}

#[test]
fn dpi_before_size_waits_for_the_scaled_bounds() {
    let view = view(0);
    let mut drag = DragPlacementStateMachine::new();
    drag.start(true, false, START);
    drag.sample(true, true, TARGET, MOVED, &view);
    drag.rebase_for_dpi_change(MOVED, 96, 144);
    assert!(drag.should_commit(&view, true, false).is_none());
    drag.sample(true, true, TARGET, MOVED, &view);
    assert!(drag.should_commit(&view, true, false).is_none());
    drag.sample(true, true, TARGET, SCALED, &view);
    assert_eq!(drag.hit_zone_index(), Some(1));
    assert!(drag.should_commit(&view, true, false).is_some());
}

#[test]
fn dpi_change_rejects_a_different_scale_factor() {
    let view = view(0);
    let mut drag = DragPlacementStateMachine::new();
    for wrong in [
        Rect::new(110, 20, 750, 500),
        Rect::new(110, 20, 901, 600),
        Rect::new(110, 20, 900, 599),
    ] {
        for (first, at_change) in [(MOVED, wrong), (wrong, wrong), (MOVED, MOVED)] {
            drag.start(true, false, START);
            drag.sample(true, true, TARGET, first, &view);
            drag.rebase_for_dpi_change(at_change, 96, 144);
            drag.sample(true, true, TARGET, wrong, &view);
            assert!(!drag.is_dragging());
            drag.sample(true, true, TARGET, SCALED, &view);
            assert!(drag.should_commit(&view, true, false).is_none());
            drag.rebase_for_dpi_change(MOVED, 144, 96);
            drag.sample(true, true, TARGET, MOVED, &view);
            assert!(drag.should_commit(&view, true, false).is_none());
        }
    }
}

#[test]
fn invalid_or_unchanged_dpi_cannot_confirm_a_resize() {
    let view = view(0);
    let mut drag = DragPlacementStateMachine::new();
    for (from, to) in [(0, 144), (96, 0), (96, 96)] {
        drag.start(true, false, START);
        drag.sample(true, true, TARGET, SCALED, &view);
        drag.rebase_for_dpi_change(SCALED, from, to);
        drag.sample(true, true, TARGET, SCALED, &view);
        assert!(drag.should_commit(&view, true, false).is_none());
    }
}

#[test]
fn dpi_change_cannot_erase_an_earlier_resize() {
    let view = view(0);
    let mut drag = DragPlacementStateMachine::new();
    let resized = Rect::new(110, 20, 620, 400);
    for sizes in [
        &[resized][..],
        &[resized, MOVED],
        &[resized, SCALED],
        &[SCALED, MOVED],
    ] {
        drag.start(true, false, START);
        for &bounds in sizes {
            drag.sample(true, true, TARGET, bounds, &view);
        }
        drag.rebase_for_dpi_change(SCALED, 96, 144);
        drag.sample(true, true, TARGET, SCALED, &view);
        assert!(!drag.is_dragging());
        assert!(drag.should_commit(&view, true, false).is_none());
    }
}

#[test]
fn dpi_change_cannot_erase_a_cancellation() {
    let view = view(0);
    let mut drag = DragPlacementStateMachine::new();
    for (escape, right) in [(true, false), (false, true)] {
        drag.start(true, false, START);
        drag.sample(true, true, TARGET, SCALED, &view);
        drag.observe_cancel(escape, right);
        drag.rebase_for_dpi_change(SCALED, 96, 144);
        drag.sample(true, true, TARGET, SCALED, &view);
        assert!(drag.cancelled());
        assert!(drag.should_commit(&view, true, false).is_none());
    }
}

#[test]
fn dpi_round_trip_uses_the_last_confirmed_size_and_preserves_motion_checks() {
    let view = view(0);
    let mut drag = DragPlacementStateMachine::new();
    let start = Rect::new(10, 20, 601, 403);
    let scaled = Rect::new(10, 20, 751, 504);
    drag.start(true, false, start);
    drag.rebase_for_dpi_change(scaled, 96, 120);
    drag.sample(true, true, TARGET, scaled, &view);
    assert!(!drag.is_dragging());
    let moved = Rect { x: 110, ..scaled };
    drag.sample(true, true, TARGET, moved, &view);
    assert_eq!(drag.hit_zone_index(), Some(1));
    drag.rebase_for_dpi_change(moved, 120, 96);
    drag.sample(true, true, TARGET, moved, &view);
    assert!(drag.hit_zone_index().is_none());
    drag.sample(true, true, TARGET, start, &view);
    assert_eq!(
        drag.should_commit(&view, true, false).unwrap().zone_index,
        1
    );
}

#[test]
fn restoring_a_maximized_window_establishes_the_size_for_dpi_changes() {
    let view = view(0);
    let mut drag = DragPlacementStateMachine::new();
    drag.start(true, true, view.work_area);
    drag.sample(true, true, TARGET, MOVED, &view);
    assert!(drag.is_dragging());
    drag.sample(true, true, TARGET, SCALED, &view);
    drag.rebase_for_dpi_change(SCALED, 96, 144);
    drag.sample(true, true, TARGET, SCALED, &view);
    assert_eq!(drag.hit_zone_index(), Some(1));
}

#[test]
fn drag_across_displays_uses_the_new_work_area_and_gap() {
    let mut drag = DragPlacementStateMachine::new();
    drag.start(true, false, START);
    drag.sample(true, true, TARGET, MOVED, &view(0));
    let mut other = view(-1220);
    let pointer = Point::new(-300, 650);
    let scaled = Rect::new(-600, 20, 900, 600);
    drag.rebase_for_dpi_change(scaled, 96, 144);
    drag.sample(true, true, pointer, scaled, &other);
    drag.update_template(Some(Grid), pointer, &mut other, 20);
    let drop = drag.should_commit(&other, true, false).unwrap();
    assert_eq!(drop.work_area, Rect::new(-1220, 0, 1220, 820));
    assert_eq!(drop.zone, Rect::new(-600, 420, 600, 400));
}
