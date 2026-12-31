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
                assert_eq!(state.max_scroll_y, 920.);
                if offset == 112. {
                    assert_eq!(focused, 4);
                }
            }
        }
    }
}

#[test]
fn detached_d2d_frames_align_hits_and_badges() {
    let ctx = GraphicsContext::warp().unwrap();
    for (width, height, dpi) in [
        (953, 686, 96),
        (1294, 800, 96),
        (608, 304, 96),
        (736, 348, 96),
        (1920, 1008, 144),
        (960, 608, 192),
        (1366, 728, 120),
        (1302, 696, 192),
        (960, 720, 192),
        (1216, 648, 192),
    ] {
        let mut surface =
            DCompSurface::detached(&ctx, HWND::default(), width, height, dpi).unwrap();
        let mut state = view(6);
        if height <= 648 {
            state.stage = Some(idle_stage());
        }
        state.toggle_candidate(1);
        state.toggle_candidate(2);
        state.set_scope(WindowScope::TargetScreen);
        for expanded in [false, true] {
            state.order_expanded = expanded;
            state.reveal_selected = Some(3);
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
                let mut targets = vec![
                    HitTarget::SearchBox,
                    HitTarget::MruQuick(2),
                    HitTarget::MruQuick(3),
                    HitTarget::ToggleOrder,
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
                    HitTarget::ToggleLiveGroup,
                    HitTarget::CommitArrange,
                ];
                if expanded {
                    targets.extend([HitTarget::RemoveSelected(2), HitTarget::MoveSelected(2, -1)]);
                } else {
                    assert!(hits.bounds_for(HitTarget::RemoveSelected(2)).is_none());
                }
                for target in targets {
                    let r = hits
                        .bounds_for(target)
                        .unwrap_or_else(|| panic!("{width} {target:?}"));
                    assert!(
                        r.w >= 24. && r.h >= 24.,
                        "{width} {height} {expanded} {target:?} {r:?}"
                    );
                    assert!(
                        r.x >= 0.
                            && r.y >= 0.
                            && r.right() <= surface.bounds_dip().right() + 0.01
                            && r.bottom() <= surface.bounds_dip().bottom() + 0.01
                    );
                    for other in hits.targets().filter(|&t| t != target) {
                        if let Some(overlap) = r.intersect(hits.bounds_for(other).unwrap()) {
                            assert!(
                                overlap.w < 0.01 || overlap.h < 0.01,
                                "{width} {height} {expanded} {target:?} {other:?} {overlap:?}"
                            );
                        }
                    }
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
                if width == 953 && expanded {
                    for (x, y, target) in [
                        (739., 238., HitTarget::ToggleOrder),
                        (861., 303., HitTarget::MoveSelected(1, -1)),
                        (889., 269., HitTarget::MoveSelected(0, 1)),
                        (917., 269., HitTarget::RemoveSelected(0)),
                    ] {
                        assert_eq!(hits.hit_test(x, y), Some(target));
                    }
                }
                if !expanded && dpi == 96 && matches!(width, 608 | 736) {
                    let (x, y) = if width == 608 {
                        (287., 198.)
                    } else {
                        (342., 242.)
                    };
                    assert_eq!(
                        hits.hit_test(x, y),
                        Some(HitTarget::LayoutKind(ArrangementKind::Columns))
                    );
                }
                if width == 953 && !expanded {
                    for (x, target) in [
                        (207., HitTarget::ToggleOrder),
                        (277., HitTarget::RotateSelected),
                        (502., HitTarget::LayoutKind(ArrangementKind::MainAndOthers)),
                        (738., HitTarget::ToggleLiveGroup),
                        (852., HitTarget::CommitArrange),
                    ] {
                        assert_eq!(hits.hit_test(x, 578.), Some(target));
                    }
                }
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
    let mut surface = DCompSurface::detached(&ctx, HWND::default(), 953, 726, 96).unwrap();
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
        assert_eq!(hits.hit_test(476., 359.), Some(target));
        assert_eq!(hits.hit_test(871., 706.), Some(HitTarget::EnterStage));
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

#[test]
fn filtered_letters_and_order_follow_visible_windows() {
    let ctx = GraphicsContext::warp().unwrap();
    let mut state = view(30);
    state.toggle_candidate(1);
    let mut surface = DCompSurface::detached(&ctx, HWND::default(), 953, 686, 96).unwrap();
    let draw = |state: &mut Surface1State, surface: &mut DCompSurface| {
        let mut hits = HitMap::default();
        let mut badges = vec![];
        surface
            .render(&ctx, |p| {
                paint(
                    p,
                    &Palette::for_mode(ThemeMode::Light),
                    state,
                    &HashSet::new(),
                    &mut hits,
                    &mut badges,
                );
            })
            .unwrap();
        let keys = badges
            .iter()
            .filter_map(|badge| match badge.label {
                Label::Key(key, i) => Some((key, i)),
                _ => None,
            })
            .collect::<Vec<_>>();
        (keys, suggested_key(state, &badges), hits)
    };
    let mut wide = DCompSurface::detached(&ctx, HWND::default(), 1294, 800, 96).unwrap();
    let (wide_keys, _, _) = draw(&mut state, &mut wide);
    assert_eq!(
        wide_keys.iter().map(|&(key, _)| key).collect::<Vec<_>>(),
        b"QWERASDFZXCV"
    );
    let (keys, hint, _) = draw(&mut state, &mut surface);
    assert_eq!(keys.len(), 6);
    assert_eq!(hint, Some((b'E', true)));
    state.search.on_char('1');
    state.search_changed();
    assert_eq!(draw(&mut state, &mut surface).1, None);
    state.navigate_grid(3);
    let (keys, hint, hits) = draw(&mut state, &mut surface);
    assert_eq!(&keys[..3], &[(b'Q', 1), (b'W', 10), (b'E', 11)]);
    assert_eq!(hint, Some((b'W', true)));
    assert_eq!(hidden_count(&state), 1);
    assert!(hits.bounds_for(HitTarget::PreviewWindow(0)).is_some());
    state.toggle_candidate(10);
    assert!(
        draw(&mut state, &mut surface)
            .2
            .bounds_for(HitTarget::RemoveSelected(10))
            .is_none()
    );
    state.search.on_char('0');
    state.search_changed();
    state.navigate_grid(3);
    let (keys, hint, _) = draw(&mut state, &mut surface);
    assert_eq!(keys, [(b'Q', 10)]);
    assert_eq!(hidden_count(&state), 2);
    assert_eq!(hint, Some((b'Q', false)));
    assert_eq!(
        state.selected_window_ids(),
        [WindowId(0), WindowId(1), WindowId(10)]
    );
}

#[test]
#[ignore = "需在独立非活动桌面运行"]
fn native_overview_routes_keys_to_the_visible_control() {
    use crate::settings::{MOD_ALT_BIT as ALT, MOD_CTRL_BIT as CTRL, MOD_SHIFT_BIT as SHIFT};
    use windows::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::SWP_NOACTIVATE};
    let graphics = Rc::new(GraphicsContext::warp().unwrap());
    let actions = Rc::new(RefCell::new(VecDeque::new()));
    let hud =
        OverviewHud::create(HWND::default(), graphics, actions.clone(), ThemeMode::Light).unwrap();
    let hwnd = hud.hwnd();
    let mut view = view(20);
    let mut samples = view
        .candidates()
        .iter()
        .map(|c| c.info.clone())
        .collect::<Vec<_>>();
    for (i, item) in samples.iter_mut().enumerate() {
        item.title = format!(
            "同应用的多个文档共享很长的标题前缀，需要按修订号区分 · 修订 {i} · 年度预算.xlsx"
        );
        let source = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                w!("STATIC"),
                w!("PaneSet"),
                WS_POPUP,
                0,
                0,
                400,
                320,
                Some(hwnd),
                None,
                None,
                None,
            )
        }
        .unwrap();
        item.identity.id = WindowId(source.0 as u64);
    }
    let ids = samples.iter().map(|w| w.identity.id).collect::<Vec<_>>();
    view = Surface1State::new(
        view.displays,
        samples,
        Some(ids[0]),
        None,
        vec![],
        ArrangementKind::Automatic,
    );
    unsafe { SetWindowPos(hwnd, None, 0, 0, 1294, 800, SWP_SHOWWINDOW | SWP_NOACTIVATE) }.unwrap();
    let mut inner = hud.inner.borrow_mut();
    inner.state = Some(view);
    inner.dpi = 96;
    inner.visible = true;
    ensure_hud_surface(&mut inner, hwnd, 1294, 800);
    render_and_sync_hud(hwnd, &mut inner);
    let press = |inner: &mut HudInner, mods, key| {
        assert!(keyboard::handle_key(hwnd, inner, key, mods, false));
    };
    let focus = |inner: &mut HudInner, target| {
        for _ in 0..64 {
            if inner.state.as_ref().unwrap().focus_zone == FocusZone::Control(target) {
                return;
            }
            press(inner, 0, VK_TAB);
        }
        panic!("无法聚焦 {target:?}");
    };
    press(&mut inner, 0, VK_V);
    assert_eq!(
        inner.state.as_ref().unwrap().selected_window_ids(),
        [ids[0], ids[11]]
    );
    press(&mut inner, CTRL, VK_Z);
    press(&mut inner, 0, VK_Q);
    press(&mut inner, CTRL, VK_Z);
    press(&mut inner, 0, VK_DOWN);
    assert_eq!(inner.state.as_ref().unwrap().focused_candidate(), Some(4));
    press(&mut inner, 0, VK_W);
    keyboard::character(hwnd, &mut inner, 'w');
    assert_eq!(
        inner.state.as_ref().unwrap().selected_window_ids(),
        ids[..2]
    );
    drop(inner);
    unsafe {
        hud_wnd_proc(hwnd, WM_IME_STARTCOMPOSITION, WPARAM(0), LPARAM(0));
        hud_wnd_proc(hwnd, WM_IME_ENDCOMPOSITION, WPARAM(0), LPARAM(0));
    }
    let mut inner = hud.inner.borrow_mut();
    assert_eq!(inner.state.as_ref().unwrap().focus_zone, FocusZone::Grid);
    press(&mut inner, CTRL, VK_F);
    keyboard::character(hwnd, &mut inner, '1');
    press(&mut inner, 0, VK_RETURN);
    assert!(actions.borrow().is_empty());
    press(&mut inner, 0, VK_DOWN);
    press(&mut inner, 0, VK_RETURN);
    assert!(actions.borrow().is_empty());
    assert_eq!(
        inner.state.as_ref().unwrap().focus_zone,
        FocusZone::Control(HitTarget::CommitArrange)
    );
    press(&mut inner, 0, VK_ESCAPE);
    press(&mut inner, 0, VK_ESCAPE);
    press(&mut inner, ALT, VK_O);
    focus(&mut inner, HitTarget::MoveSelected(1, -1));
    press(&mut inner, 0, VK_RETURN);
    assert_eq!(
        inner.state.as_ref().unwrap().selected_window_ids(),
        [ids[1], ids[0]]
    );
    press(&mut inner, 0, VK_DOWN);
    press(&mut inner, ALT, VK_UP);
    assert_eq!(
        inner.state.as_ref().unwrap().selected_window_ids(),
        ids[..2]
    );
    focus(&mut inner, HitTarget::ToggleOrder);
    press(&mut inner, 0, VK_SPACE);
    keyboard::character(hwnd, &mut inner, ' ');
    assert!(!inner.state.as_ref().unwrap().order_expanded);
    press(&mut inner, 0, VK_TAB);
    press(&mut inner, SHIFT, VK_TAB);
    assert_eq!(
        inner.state.as_ref().unwrap().focus_zone,
        FocusZone::Control(HitTarget::ToggleOrder)
    );
    focus(&mut inner, HitTarget::RotateSelected);
    press(&mut inner, 0, VK_RETURN);
    focus(&mut inner, HitTarget::LayoutKind(ArrangementKind::Columns));
    press(&mut inner, 0, VK_RETURN);
    focus(&mut inner, HitTarget::Scope(WindowScope::TargetScreen));
    press(&mut inner, 0, VK_RETURN);
    press(&mut inner, 0, VK_ESCAPE);
    press(&mut inner, 0, VK_RETURN);
    assert!(actions.borrow().is_empty());
    assert!(inner.visible);
    press(&mut inner, 0, VK_RETURN);
    assert!(!inner.visible);
    assert!(
        matches!(actions.borrow_mut().pop_front(), Some(HudAction::CommitArrange {window_ids, kind: ArrangementKind::Columns, ..}) if window_ids == [ids[1],ids[0]])
    );
    assert!(actions.borrow().is_empty());
}

#[test]
fn visible_order_and_focus_have_distinct_outlines() {
    let ctx = GraphicsContext::warp().unwrap();
    for (w, h) in [(953, 686), (608, 304), (480, 304), (1294, 800)] {
        let mut state = view(if w == 1294 { 30 } else { 6 });
        state.toggle_candidate(1);
        state.focus_candidate(1);
        if h == 304 {
            state.stage = Some(idle_stage());
        }
        let mut surface = DCompSurface::detached(&ctx, HWND::default(), w, h, 96).unwrap();
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let pal = Palette::for_mode(mode);
            for expanded in [false, true] {
                state.order_expanded = expanded;
                let mut hits = HitMap::default();
                let mut badges = vec![];
                surface
                    .render(&ctx, |p| {
                        paint_surface1(
                            p,
                            &pal,
                            BackdropKind::SolidFallback,
                            &mut state,
                            &HashSet::new(),
                            &mut hits,
                            &mut badges,
                        );
                        let pixels = p.frame_bgra().unwrap();
                        if let Some(root) = std::env::var_os("PANESET_QA_DIR") {
                            std::fs::write(
                                std::path::PathBuf::from(root)
                                    .join(format!("{w}-{h}-{mode:?}-{expanded}.bgra")),
                                &pixels,
                            )
                            .unwrap();
                        }
                        if w == 953 && !expanded {
                            let sample = |i: usize, offset: f32| {
                                let card = hits.bounds_for(HitTarget::CandidateCard(i)).unwrap();
                                let pos = (card.y as usize + 64) * w as usize
                                    + (card.x + offset).round() as usize;
                                &pixels[pos * 4..pos * 4 + 3]
                            };
                            assert_ne!(sample(0, 0.), sample(2, 0.));
                            assert_ne!(sample(0, -4.), sample(1, -4.));
                        }
                    })
                    .unwrap();
            }
        }
    }
}

#[test]
fn high_dpi_navigation_keeps_the_last_card_and_selected_row_reachable() {
    let ctx = GraphicsContext::warp().unwrap();
    for dpi in [144, 192] {
        let scale = DpiScale::from_dpi(dpi);
        for n in [12, 20] {
            let mut state = view(n);
            state.set_layout_kind(ArrangementKind::Grid);
            state.stage = Some(idle_stage());
            let (w, h) = size(scale.to_dip(1920.), scale.to_dip(1008.), &state);
            let mut surface = DCompSurface::detached(
                &ctx,
                HWND::default(),
                scale.to_px_i32(w) as u32,
                scale.to_px_i32(h) as u32,
                dpi,
            )
            .unwrap();
            let grid = Layout::new(surface.bounds_dip(), &state).grid;
            grid_geometry(grid, &mut state, n as usize);
            for i in 1..n as usize {
                state.navigate_grid(1);
                ensure_focused_card_visible(&mut state, grid);
                state.toggle_focused();
                let (slots, _) = compute_grid_thumb_slots(surface.bounds_dip(), scale, &mut state);
                assert_eq!(
                    slots[i].slot_px.intersect(slots[i].viewport_px),
                    Some(slots[i].slot_px)
                );
                assert_eq!(state.order_of(i), Some(i + 1));
                assert_eq!(Layout::new(surface.bounds_dip(), &state).grid, grid);
            }
            assert!(state.evaluate_preview().can_confirm);
            state.order_expanded = true;
            let mut hits = HitMap::default();
            surface
                .render(&ctx, |p| {
                    paint(
                        p,
                        &Palette::for_mode(ThemeMode::Light),
                        &mut state,
                        &HashSet::new(),
                        &mut hits,
                        &mut vec![],
                    );
                })
                .unwrap();
            assert!(
                hits.bounds_for(HitTarget::RemoveSelected(n as usize - 1))
                    .is_some()
            );
            assert!(
                hits.bounds_for(HitTarget::MoveSelected(n as usize - 1, -1))
                    .is_some()
            );
            assert!(hits.bounds_for(HitTarget::CommitArrange).is_some());
            assert_eq!(
                state.selected_window_ids(),
                (0..n).map(WindowId).collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn overview_pixel_samples() {
    let ctx = GraphicsContext::warp().unwrap();
    for (name, w, h, n) in [
        ("hud", 953, 686, 6),
        ("hud_moved", 953, 686, 6),
        ("hud_reordered", 953, 686, 6),
        ("hud_sidebar", 953, 686, 6),
        ("hud_linked", 953, 686, 6),
        ("hud_sidebar_linked", 953, 686, 6),
        ("hud_compact_608", 608, 304, 2),
        ("hud_compact_736", 736, 348, 2),
        ("hud_stage", 953, 726, 6),
        ("hud_scroll", 1294, 800, 30),
        ("hud_ten", 1294, 800, 30),
        ("hud_sidebar_ten", 1294, 800, 30),
        ("hud_sidebar_scroll", 1294, 800, 30),
    ] {
        let mut state = view(n);
        state.set_layout_kind(ArrangementKind::Automatic);
        state.order_expanded = name.starts_with("hud_sidebar");
        state.create_live_group = name.ends_with("linked");
        if state.create_live_group {
            state.set_layout_kind(ArrangementKind::MainAndOthers);
        }
        if n == 2 || name == "hud_stage" {
            state.stage = Some(idle_stage());
        }
        if n == 2 {
            state.set_layout_kind(ArrangementKind::Columns);
            state.displays.truncate(1);
            state.displays[0].work_area = Rect::new(320, 220, w as i32 + 32, h as i32 + 16);
            state.focus_candidate(usize::from(w == 736));
        }
        if n == 30 {
            state.set_layout_kind(ArrangementKind::Grid);
            if name.ends_with("ten") {
                state.toggle_candidate(0);
                for i in (0..10).rev() {
                    state.toggle_candidate(i);
                }
            } else {
                for i in 1..6 {
                    state.toggle_candidate(i);
                }
                state.scroll_y = 112.;
                state.focus_candidate(4);
            }
        } else {
            state.toggle_candidate(1);
            if name == "hud_reordered"
                || state.order_expanded
                || state.create_live_group
                || w == 608
            {
                state.rotate_selected();
            }
        }
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            let pal = Palette::for_mode(mode);
            let mut surface = DCompSurface::detached(&ctx, HWND::default(), w, h, 96).unwrap();
            surface
                .render(&ctx, |p| {
                    let mut badges = vec![];
                    paint_surface1(
                        p,
                        &pal,
                        BackdropKind::SolidFallback,
                        &mut state,
                        &HashSet::new(),
                        &mut HitMap::default(),
                        &mut badges,
                    );
                    assert!(
                        badges
                            .iter()
                            .any(|b| matches!(b.label, Label::Key(b'Q', _))),
                        "{name}"
                    );
                    p.push_clip(Layout::new(p.bounds_dip, &state).grid);
                    for badge in badges {
                        match badge.label {
                            Label::Key(key, _) => {
                                paper::keycap(p, badge.rect, &char::from(key).to_string(), &pal)
                            }
                            Label::Order(Some(order)) => {
                                crate::badges::order(p, badge.rect, order, &pal)
                            }
                            Label::Order(None) => panic!("缺少顺序编号"),
                        }
                    }
                    p.pop_clip();
                    let pixels = p.frame_bgra().unwrap();
                    assert_eq!(pixels.len(), (w * h * 4) as usize);
                    if let Some(root) = std::env::var_os("PANESET_QA_DIR") {
                        std::fs::write(
                            std::path::PathBuf::from(root)
                                .join(format!("{name}_{suffix}_{w}x{h}.bgra")),
                            pixels,
                        )
                        .unwrap();
                    }
                })
                .unwrap();
        }
    }
}
