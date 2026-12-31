use paneset_core::layout::zones;
use paneset_protocol::{
    ArrangementKind, DisplayArea, DisplayId, Rect, WindowId, WindowIdentity, WindowInfo,
    ZoneTemplate,
};
use paneset_win_ui::{
    settings::{AppSettings, DragModifier, HotkeyCombo, HotkeySlot},
    state::{Surface1State, TrayPopoverState, WindowScope},
};

#[test]
fn settings_and_tray_agree_on_enabled_selection_and_drag_keys() {
    let settings = AppSettings::default();
    let tray = TrayPopoverState::default();
    assert_eq!(tray.hotkeys, settings.hotkeys);
    for (slot, label) in [
        (HotkeySlot::SelectScreen, "Ctrl+Shift+2"),
        (HotkeySlot::ToggleHud, "Ctrl+Alt+Space"),
        (HotkeySlot::ArrangeScreen, "Ctrl+Shift+1"),
        (HotkeySlot::ArrangeMru2, "Ctrl+Alt+2"),
        (HotkeySlot::Undo, "Ctrl+Alt+Z"),
    ] {
        assert_eq!(settings.hotkeys.binding(slot).display_label(), label);
    }
    assert_eq!(
        HotkeyCombo::new(15, 0x08).format_label(),
        "Ctrl+Alt+Shift+Win+Backspace"
    );
    assert!(settings.drag_enabled);
    let keys = settings.drag_modifier;
    assert_eq!(keys.label(), "Alt");
    assert!(keys.matches_exact(false, true, false, false));
    assert!(!keys.matches_exact(false, false, true, false));
    assert!(!keys.matches_exact(true, true, false, false));
    assert!(!keys.matches_exact(false, true, true, false));
    assert!(!keys.matches_exact(false, true, false, true));
    assert_eq!(keys.toggle(DragModifier::Alt), None);
    let edited = keys.toggle(DragModifier::Ctrl).unwrap();
    assert_eq!(edited.label(), "Ctrl+Alt");
}

#[test]
fn reordered_selection_uses_the_same_main_and_side_regions_as_dragging() {
    let area = Rect::new(0, 40, 1920, 1040);
    let display = DisplayArea {
        id: DisplayId(1),
        name: "主屏".into(),
        work_area: area,
        bounds: area,
        scale_factor: 1.,
        is_primary: true,
    };
    let windows = (1..=3)
        .map(|id| WindowInfo {
            identity: WindowIdentity {
                id: WindowId(id),
                pid: std::process::id(),
                thread_id: 1,
                started_ticks: 1,
                class_name: "Static".into(),
                generation: 1,
            },
            title: format!("项目资料 {id}"),
            app_name: "PaneSet".into(),
            bounds: area,
            normal_bounds: None,
            display_id: DisplayId(if id == 3 { 2 } else { 1 }),
            maximized: false,
            minimized: false,
            elevated: false,
            hidden_by_paneset: false,
        })
        .collect();
    let other = DisplayArea {
        id: DisplayId(2),
        is_primary: false,
        ..display.clone()
    };
    let mut hud = Surface1State::new(
        vec![display, other],
        windows,
        Some(WindowId(1)),
        None,
        vec![],
        ArrangementKind::Automatic,
    );
    hud.set_scope(WindowScope::TargetScreen);
    assert_eq!(hud.filtered_candidate_indices(), [0, 1]);
    hud.toggle_candidate(1);
    assert_eq!(
        hud.evaluate_preview().areas,
        [Rect::new(0, 40, 954, 1040), Rect::new(966, 40, 954, 1040)]
    );
    hud.toggle_candidate(0);
    assert!(!hud.evaluate_preview().can_confirm);
    hud.toggle_candidate(0);
    hud.set_layout_kind(ArrangementKind::MainAndOthers);
    hud.create_live_group = true;
    assert_eq!(hud.selected_window_ids(), [WindowId(2), WindowId(1)]);
    assert_eq!((hud.order_of(0), hud.order_of(1)), (Some(2), Some(1)));
    let preview = hud.evaluate_preview();
    assert!(preview.can_confirm);
    assert_eq!(
        preview.areas,
        [Rect::new(0, 40, 1272, 1040), Rect::new(1284, 40, 636, 1040)]
    );
    assert_eq!(
        preview.areas,
        zones(area, ZoneTemplate::MainAndSide, hud.gap_px).unwrap()
    );
    assert!(hud.search.on_char('空'));
    hud.search_changed();
    assert!(hud.filtered_candidate_indices().is_empty());
    assert!(!hud.evaluate_preview().can_confirm);
    hud.search.clear();
    hud.search_changed();
    assert!(hud.evaluate_preview().can_confirm);
    assert_eq!(hud.selected_window_ids(), [WindowId(2), WindowId(1)]);
}
