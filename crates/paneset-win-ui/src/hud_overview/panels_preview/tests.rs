use super::*;
use paneset_protocol::{StagePhase, StageStatus, WindowIdentity, WindowInfo};

fn view(count: u64) -> Surface1State {
    let displays = [(1, 0), (2, -1920)].map(|(id, x)| DisplayArea {
        id: DisplayId(id),
        name: format!("D{id}"),
        work_area: Rect::new(x, 0, 1920, 1040),
        bounds: Rect::new(x, 0, 1920, 1080),
        scale_factor: 1.,
        is_primary: id == 1,
    });
    let windows = (0..count)
        .map(|id| WindowInfo {
            identity: WindowIdentity {
                id: WindowId(id),
                pid: std::process::id(),
                thread_id: 1,
                started_ticks: 0,
                class_name: "PaneSet".into(),
                generation: 1,
            },
            title: format!("窗口 {id}"),
            app_name: "PaneSet".into(),
            bounds: Rect::new(0, 0, 800, 600),
            normal_bounds: None,
            display_id: DisplayId(if id == 0 { 1 } else { 2 }),
            maximized: false,
            minimized: false,
            elevated: false,
            hidden_by_paneset: false,
        })
        .collect();
    Surface1State::new(
        displays.to_vec(),
        windows,
        Some(WindowId(0)),
        None,
        vec![],
        ArrangementKind::MainAndOthers,
    )
}

#[test]
fn undo_restores_order_across_scope_changes_and_never_commits_composition() {
    let mut state = view(4);
    state.toggle_candidate(1);
    state.toggle_candidate(2);
    state.rotate_selected();
    state.toggle_candidate(1);
    state.set_scope(WindowScope::TargetScreen);
    assert!(state.undo_selection());
    assert_eq!(
        state.selected_window_ids(),
        [WindowId(1), WindowId(2), WindowId(0)]
    );
    assert!(state.undo_selection());
    assert!(state.undo_selection());
    assert_eq!(state.selected_window_ids(), [WindowId(0), WindowId(1)]);
    state.set_target_display(DisplayId(2));
    assert!(
        state
            .evaluate_preview()
            .areas
            .iter()
            .all(|area| area.right() <= 0)
    );
    state.search.start_composition();
    state.search.update_composition("中文".into(), 1);
    assert!(!state.evaluate_preview().can_confirm);
    state.search.end_composition();
    assert!(state.evaluate_preview().can_confirm);
    assert!(state.undo_selection());
    assert!(!state.evaluate_preview().can_confirm);
    assert!(!state.undo_selection());
}

#[test]
fn keys_follow_fully_visible_rows_and_scroll_keeps_the_title_outside_dwm() {
    let mut state = view(30);
    for (width, height, dpi) in [
        (1294, 800, 96),
        (1366, 728, 120),
        (1366, 720, 144),
        (1302, 696, 192),
        (960, 720, 192),
    ] {
        let scale = DpiScale::from_dpi(dpi);
        let bounds = DipRect::new(
            0.,
            0.,
            scale.to_dip(width as f32),
            scale.to_dip(height as f32),
        );
        for offset in [0., 112., f32::MAX] {
            state.scroll_y = offset;
            let (slots, grid) = compute_grid_thumb_slots(bounds, scale, &mut state);
            assert_eq!(slots.len(), 30);
            update_scroll_focus(&mut state, grid);
            let focused = state.focused_filtered_idx;
            let slot = &slots[focused];
            assert_eq!(slot.slot_px.intersect(slot.viewport_px), Some(slot.slot_px));
            assert!(slot.slot_px.bottom + scale.to_px_i32(38.) <= slot.viewport_px.bottom);
            let cols = columns(grid.w);
            let key = keyboard::key_for_cell(cols, focused, state.scroll_y, card_height(grid));
            if offset < f32::MAX {
                assert_eq!(key, Some(b'Q'));
            }
            if width == 1294 {
                assert_eq!(state.max_scroll_y, 1510.);
                if offset == 112. {
                    assert_eq!(focused, 3);
                }
            }
        }
    }
}

#[test]
fn detached_d2d_frames_align_hits_and_badges() {
    let ctx = GraphicsContext::warp().unwrap();
    for (width, height, dpi) in [
        (1294, 590, 96),
        (1366, 728, 120),
        (1302, 696, 192),
        (960, 720, 192),
        (1216, 648, 192),
    ] {
        let mut surface =
            DCompSurface::detached(&ctx, HWND::default(), width, height, dpi).unwrap();
        let mut state = view(6);
        if height == 648 {
            state.stage = Some(idle_stage());
        }
        state.toggle_candidate(1);
        state.toggle_candidate(2);
        state.set_scope(WindowScope::TargetScreen);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            state.create_live_group = mode == ThemeMode::Dark;
            let mut hits = HitMap::default();
            let mut badges = Vec::new();
            let scale = DpiScale::from_dpi(dpi);
            let (slots, _) = compute_grid_thumb_slots(surface.bounds_dip(), scale, &mut state);
            let mut caret = POINT::default();
            surface
                .render(&ctx, |p| {
                    caret = paint_surface1(
                        p,
                        &Palette::for_mode(mode),
                        BackdropKind::SolidFallback,
                        &mut state,
                        &HashSet::new(),
                        &mut hits,
                        &mut badges,
                    );
                })
                .unwrap();
            let search = hits.bounds_for(HitTarget::SearchBox).unwrap();
            assert!((search.x..search.right()).contains(&scale.to_dip(caret.x as f32)));
            let card = hits.bounds_for(HitTarget::CandidateCard(0)).unwrap();
            assert_eq!(badges.len(), 2);
            assert!(
                badges
                    .iter()
                    .all(|b| card.intersect(b.rect) == Some(b.rect))
            );
            assert_eq!(
                slots[0].slot_px.intersect(card.to_px(scale)),
                Some(slots[0].slot_px)
            );
            for target in [
                HitTarget::SearchBox,
                HitTarget::Scope(WindowScope::AllScreens),
                HitTarget::Scope(WindowScope::TargetScreen),
                HitTarget::DisplayTile(DisplayId(1)),
                HitTarget::DisplayTile(DisplayId(2)),
                HitTarget::OpenSettings,
                HitTarget::CloseHud,
                HitTarget::CandidateCard(0),
                HitTarget::LayoutKind(ArrangementKind::Automatic),
                HitTarget::LayoutKind(ArrangementKind::Columns),
                HitTarget::LayoutKind(ArrangementKind::MainAndOthers),
                HitTarget::LayoutKind(ArrangementKind::Grid),
                HitTarget::RotateSelected,
                HitTarget::RemoveSelected(2),
                HitTarget::MoveSelected(2, -1),
                HitTarget::ToggleLiveGroup,
                HitTarget::CommitArrange,
            ] {
                let r = hits
                    .bounds_for(target)
                    .unwrap_or_else(|| panic!("{width} {target:?}"));
                assert!(r.w >= 24. && r.h >= 24., "{target:?} {r:?}");
                assert_eq!(
                    hits.hit_test(r.x + r.w * 0.5, r.y + r.h * 0.5),
                    Some(target)
                );
            }
            if state.stage.is_some() {
                let stage = hits.bounds_for(HitTarget::EnterStage).unwrap();
                let commit = hits.bounds_for(HitTarget::CommitArrange).unwrap();
                assert!(stage.y >= commit.bottom());
            }
            if dpi == 96 {
                for (x, y, target) in [
                    (43., 103., HitTarget::CandidateCard(0)),
                    (292., 103., HitTarget::CandidateCard(0)),
                    (268., 162., HitTarget::CandidateCard(0)),
                    (1172., 431., HitTarget::MoveSelected(1, -1)),
                    (1200., 397., HitTarget::MoveSelected(0, 1)),
                    (1228., 397., HitTarget::RemoveSelected(0)),
                    (
                        996.,
                        297.,
                        HitTarget::LayoutKind(ArrangementKind::Automatic),
                    ),
                    (1066., 297., HitTarget::LayoutKind(ArrangementKind::Columns)),
                    (
                        1137.,
                        297.,
                        HitTarget::LayoutKind(ArrangementKind::MainAndOthers),
                    ),
                    (1207., 297., HitTarget::LayoutKind(ArrangementKind::Grid)),
                    (1089., 44., HitTarget::DisplayTile(DisplayId(1))),
                    (1159., 44., HitTarget::DisplayTile(DisplayId(2))),
                    (187., 44., HitTarget::Scope(WindowScope::AllScreens)),
                    (237., 44., HitTarget::Scope(WindowScope::TargetScreen)),
                    (400., 44., HitTarget::SearchBox),
                ] {
                    assert_eq!(hits.hit_test(x, y), Some(target));
                }
                assert_eq!(hits.hit_test(1224., 360.), Some(HitTarget::ToggleLiveGroup));
                assert_eq!(hits.hit_test(1204., 548.), Some(HitTarget::CommitArrange));
            }
        }
    }
}

fn idle_stage() -> StageStatus {
    StageStatus {
        sources: vec![],
        phase: StagePhase::Idle,
        allowed: vec![],
        hidden: vec![],
        blocked: vec![],
    }
}

#[test]
fn empty_actions_and_stage_remain_clickable() {
    let ctx = GraphicsContext::warp().unwrap();
    let mut state = view(1);
    state.stage = Some(idle_stage());
    let mut surface = DCompSurface::detached(&ctx, HWND::default(), 1294, 630, 96).unwrap();
    state.set_scope(WindowScope::TargetScreen);
    state.set_target_display(DisplayId(2));
    for target in [
        HitTarget::Scope(WindowScope::AllScreens),
        HitTarget::SearchClear,
    ] {
        let mut hits = HitMap::default();
        surface
            .render(&ctx, |p| {
                paint(
                    p,
                    &Palette::for_mode(ThemeMode::Light),
                    &mut state,
                    &HashSet::new(),
                    &mut hits,
                    &mut Vec::new(),
                );
            })
            .unwrap();
        assert_eq!(hits.hit_test(468., 358.), Some(target));
        assert_eq!(hits.hit_test(1200., 606.), Some(HitTarget::EnterStage));
        assert_eq!(hits.bounds_for(HitTarget::CommitArrange), None);
        state.search.on_char('空');
        state.search_changed();
    }
}

#[test]
fn layout_joints_only_span_shared_edges() {
    use paneset_protocol::ArrangementKind::*;
    let work_area = Rect::new(-1919, 26, 1919, 1039);
    for gap in [0, 12] {
        for (layout, count, expected) in [
            (Columns, 3, vec![(0, 1), (1, 2)]),
            (MainAndOthers, 3, vec![(0, 1), (0, 2), (1, 2)]),
            (Grid, 5, vec![(0, 1), (0, 3), (1, 2), (1, 4), (3, 4)]),
        ] {
            let areas = paneset_core::layout::arrange(work_area, count, layout, gap).unwrap();
            assert_eq!(
                inspector::neighbors(&areas, gap).collect::<Vec<_>>(),
                expected
            );
        }
    }
}
