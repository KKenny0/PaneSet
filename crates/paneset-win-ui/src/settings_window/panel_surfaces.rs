use super::*;
use crate::settings::{MOD_CTRL_BIT, MOD_SHIFT_BIT};
use crate::state::{HitTarget::*, SettingsTab::*};
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_RETURN, VK_SPACE, VK_TAB};

#[test]
fn settings_controls_are_reachable_in_detached_d2d_frames() {
    let ctx = GraphicsContext::warp().unwrap();
    let mut settings = AppSettings::default();
    settings.hotkeys.summon.combo = HotkeyCombo::new(15, 8);
    settings.drag_modifier = DragModifier::CtrlAltShiftWin;
    let conflicts = [HotkeyConflict {
        action_label: HotkeySlot::SelectScreen.label().into(),
        shortcut: settings.hotkeys.screen_select.display_label(),
        reason: "已被其他程序占用".into(),
    }];
    for (w, h, dpi) in [
        (880, 660, 96),
        (724, 540, 120),
        (480, 390, 144),
        (320, 420, 192),
    ] {
        let mut surface =
            DCompSurface::detached(&ctx, HWND::default(), w * dpi / 96, h * dpi / 96, dpi).unwrap();
        for mode in [ThemeMode::Light, ThemeMode::Paper, ThemeMode::Dark] {
            let pal = Palette::for_mode(mode);
            for tab in [
                General,
                Shortcuts,
                Layout,
                LiveGroup,
                Appearance,
                Diagnostics,
            ] {
                let mut targets = vec![SettingsClose];
                for item in [
                    General,
                    Shortcuts,
                    Layout,
                    LiveGroup,
                    Appearance,
                    Diagnostics,
                ] {
                    targets.push(SettingsTab(item));
                }
                if !matches!(tab, General | Diagnostics) {
                    targets.push(SettingsResetDefaults);
                }
                if matches!(tab, Shortcuts | Layout) {
                    targets.push(SettingsToggleDragEnabled);
                    targets.extend(DragModifier::KEYS.map(SettingsDragModifier));
                }
                match tab {
                    Shortcuts => {
                        for slot in HotkeySlot::ALL {
                            targets.push(SettingsRecordHotkey(slot));
                        }
                        if settings.hotkeys.has_photoshop_undo_conflict() {
                            targets.push(SettingsFixPhotoshopUndo);
                        }
                    }
                    Layout => {
                        targets.extend([0, 6, 12, 16].map(SettingsGap));
                        targets.extend(
                            [
                                ArrangementKind::Automatic,
                                ArrangementKind::Columns,
                                ArrangementKind::MainAndOthers,
                                ArrangementKind::Grid,
                            ]
                            .map(SettingsDefaultLayout),
                        );
                    }
                    Appearance => {
                        targets.extend(
                            [
                                ThemePreference::Light,
                                ThemePreference::Dark,
                                ThemePreference::System,
                            ]
                            .map(SettingsTheme),
                        );
                        targets.extend([
                            SettingsTransparency,
                            SettingsTransparencyStep(-1),
                            SettingsTransparencyStep(1),
                        ]);
                    }
                    LiveGroup => targets.push(SettingsToggleDefaultLiveGroup),
                    _ => {}
                }
                let mut targets = targets
                    .into_iter()
                    .map(SettingsAction::from)
                    .collect::<Vec<_>>();
                match tab {
                    Appearance => targets.push(SettingsAction::TogglePaperWhite),
                    Shortcuts => targets.extend([
                        SettingsAction::TrySelect,
                        SettingsAction::TryDrag,
                        SettingsAction::ShowKeys,
                    ]),
                    Layout => targets.push(SettingsAction::TryDrag),
                    _ => {}
                }
                let view = SettingsView {
                    tab,
                    settings: &settings,
                    status: None,
                    os_conflicts: &conflicts,
                    recording_slot: None,
                    inline_feedback: None,
                    hovered: None,
                    focus: None,
                    practice: Practice::Off,
                };
                let mut scroll = 0.;
                loop {
                    let mut hits = HitMap::default();
                    let mut limit = 0.;
                    surface
                        .render(&ctx, |p| {
                            limit = panels::paint(
                                p,
                                &pal,
                                BackdropKind::Win10DComp,
                                &view,
                                &mut hits,
                                scroll,
                            );
                            if mode == ThemeMode::Light
                                && scroll == 0.
                                && let Some(dir) = std::env::var_os("PANESET_SETTINGS_FRAMES")
                            {
                                let name = format!("{tab:?}_{w}_{dpi}.bgra");
                                std::fs::write(
                                    std::path::PathBuf::from(dir).join(name),
                                    p.frame_bgra().unwrap(),
                                )
                                .unwrap();
                            }
                        })
                        .unwrap();
                    assert!(hits.bounds_for(SettingsToggleStartup).is_none());
                    targets.retain(|&target| {
                        let Some(r) = hits.bounds_for(target) else {
                            return true;
                        };
                        assert!(
                            r.x >= 0.
                                && r.y >= 0.
                                && r.right() <= w as f32
                                && r.bottom() <= h as f32,
                            "{target:?} {r:?}"
                        );
                        assert_eq!(hits.hit_test(r.x + r.w / 2., r.y + r.h / 2.), Some(target));
                        r.h < 22.
                    });
                    if w == 880 && scroll == 0. {
                        match tab {
                            Shortcuts => {
                                assert_eq!(
                                    hits.hit_test(704., 201.),
                                    Some(SettingsRecordHotkey(HotkeySlot::ToggleHud).into())
                                );
                                assert!(
                                    hits.bounds_for(SettingsDragModifier(DragModifier::Win))
                                        .is_some()
                                );
                            }
                            Layout => {
                                for (x, key) in [
                                    (630., DragModifier::Ctrl),
                                    (690., DragModifier::Alt),
                                    (750., DragModifier::Shift),
                                ] {
                                    assert_eq!(
                                        hits.hit_test(x, 378.),
                                        Some(SettingsDragModifier(key).into())
                                    );
                                }
                            }
                            LiveGroup => assert_eq!(
                                hits.hit_test(820., 174.),
                                Some(SettingsToggleDefaultLiveGroup.into())
                            ),
                            Appearance => {
                                for (x, theme) in [
                                    (326., ThemePreference::System),
                                    (535., ThemePreference::Light),
                                    (746., ThemePreference::Dark),
                                ] {
                                    assert_eq!(
                                        hits.hit_test(x, 197.),
                                        Some(SettingsTheme(theme).into())
                                    );
                                }
                                let track = hits.bounds_for(SettingsTransparency).unwrap();
                                assert_eq!(track.x + track.w / 2., 635.);
                                assert_eq!(
                                    hits.hit_test(779., 307.),
                                    Some(SettingsTransparencyStep(1).into())
                                );
                            }
                            _ => {}
                        }
                    }
                    if scroll >= limit {
                        break;
                    }
                    scroll = (scroll + 150.).min(limit);
                }
                assert!(targets.is_empty(), "{w}x{h} {tab:?} {targets:?}");
            }
        }
    }
}

#[test]
fn navigation_and_content_share_one_surface_and_respect_transparency() {
    let ctx = GraphicsContext::warp().unwrap();
    let mut surface = DCompSurface::detached(&ctx, HWND::default(), 880, 660, 96).unwrap();
    for mode in [ThemeMode::Light, ThemeMode::Paper, ThemeMode::Dark] {
        for percent in [None, Some(0), Some(21), Some(40)] {
            let backdrop = BackdropKind::Win10DComp;
            let palette = Palette::for_mode(mode).with_transparency(percent, backdrop);
            let settings = AppSettings {
                transparency: percent,
                ..AppSettings::default()
            };
            let view = SettingsView {
                tab: Shortcuts,
                settings: &settings,
                status: None,
                os_conflicts: &[],
                recording_slot: None,
                inline_feedback: None,
                hovered: None,
                focus: None,
                practice: Practice::Off,
            };
            surface
                .render(&ctx, |p| {
                    let mut hits = HitMap::default();
                    panels::paint(p, &palette, backdrop, &view, &mut hits, 0.);
                    for slot in HotkeySlot::ALL {
                        assert!(hits.bounds_for(SettingsToggleHotkey(slot)).is_none());
                        assert!(hits.bounds_for(SettingsRecordHotkey(slot)).is_some());
                    }
                    assert!(hits.bounds_for(SettingsAction::TryDrag).is_some());
                    assert!(hits.bounds_for(SettingsAction::TrySelect).is_some());
                    let pixels = p.frame_bgra().unwrap();
                    let rgba = |x: usize, y: usize| {
                        let i = (y * 880 + x) * 4;
                        [pixels[i + 2], pixels[i + 1], pixels[i], pixels[i + 3]]
                    };
                    let base = rgba(205, 140);
                    for (x, y) in [(62, 415), (500, 88), (500, 416), (500, 462), (226, 436)] {
                        assert_eq!(base, rgba(x, y), "{x}, {y}");
                    }
                    for x in [21, 858] {
                        assert_eq!(rgba(x, 436), rgba(5, 300));
                        assert_ne!(rgba(x, 436), base);
                        assert_eq!(rgba(x, 406), base);
                    }
                    assert_eq!(rgba(500, 436), base);
                    let expected = ((100 - percent.unwrap_or(0)) as f32 * 2.55).round() as u8;
                    assert!(expected.abs_diff(base[3]) <= 1);
                    if percent.is_none()
                        && let Some(dir) = std::env::var_os("PANESET_SETTINGS_FRAMES")
                    {
                        let name = format!("shortcuts_{mode:?}_880x660.bgra");
                        std::fs::write(std::path::PathBuf::from(dir).join(name), pixels).unwrap();
                    }
                })
                .unwrap();
        }
    }
}

fn detached_settings(width: u32, height: u32, dpi: u32) -> SettingsWindow {
    let ctx = Rc::new(GraphicsContext::warp().unwrap());
    let window = SettingsWindow::create(
        HWND::default(),
        ctx.clone(),
        ThemeMode::Light,
        AppSettings::default(),
    )
    .unwrap();
    {
        let mut inner = window.inner.borrow_mut();
        inner.host_hwnd = window.hwnd();
        inner.dpi = dpi;
        inner.visible = true;
        inner.surface = Some(
            DCompSurface::detached(
                &ctx,
                window.hwnd(),
                width * dpi / 96,
                height * dpi / 96,
                dpi,
            )
            .unwrap(),
        );
        render_settings(window.hwnd(), &mut inner);
    }
    window
}

fn key(window: &SettingsWindow, key: VIRTUAL_KEY, mods: u32) {
    assert!(interaction::keydown(
        window.hwnd(),
        &mut window.inner.borrow_mut(),
        key.0.into(),
        false,
        mods
    ));
}

fn focus(window: &SettingsWindow, target: impl Into<SettingsAction>) {
    let target = target.into();
    for _ in 0..35 {
        key(window, VK_TAB, 0);
        let inner = window.inner.borrow();
        let focus = inner.focus.unwrap();
        let r = inner
            .hit_map
            .bounds_for(focus)
            .unwrap_or_else(|| panic!("焦点不可见 {focus:?}"));
        assert!(r.h >= 22., "{focus:?} {r:?}");
        if focus == target {
            return;
        }
    }
    panic!("无法聚焦 {target:?}");
}

#[test]
fn keyboard_record_cancel_disable_and_reenable_at_double_scale() {
    let window = detached_settings(320, 420, 192);
    let slot = HotkeySlot::SelectScreen;
    let initial = window.current_settings();
    key(&window, VK_TAB, 0);
    key(&window, VK_RETURN, 0);
    assert_eq!(window.inner.borrow().recording_slot, Some(slot));
    key(&window, VK_ESCAPE, 0);
    assert!(window.is_visible());
    assert_eq!(window.current_settings(), initial);
    key(&window, VK_SPACE, 0);
    key(&window, VK_TAB, 0);
    key(&window, VK_SPACE, 0);
    assert!(!window.current_settings().hotkeys.screen_select.enabled);
    assert!(interaction::keydown(
        window.hwnd(),
        &mut window.inner.borrow_mut(),
        VK_SPACE.0.into(),
        true,
        0
    ));
    assert!(!window.current_settings().hotkeys.screen_select.enabled);
    key(&window, VK_RETURN, 0);
    assert_eq!(window.current_settings(), initial);
    key(&window, VK_TAB, MOD_SHIFT_BIT);
    key(&window, VK_RETURN, 0);
    assert!(window.capture_hotkey(initial.hotkeys.summon.combo));
    assert_eq!(window.current_settings(), initial);
    assert!(
        window
            .inner
            .borrow()
            .inline_feedback
            .as_ref()
            .unwrap()
            .contains("打开窗口总览")
    );
    key(&window, VK_SPACE, MOD_CTRL_BIT);
    assert_eq!(
        window.current_settings().hotkeys.screen_select.combo,
        HotkeyCombo::new(MOD_CTRL_BIT, VK_SPACE.0.into())
    );
    for slot in HotkeySlot::ALL {
        focus(&window, SettingsToggleHotkey(slot));
        key(&window, VK_SPACE, 0);
        assert!(!window.current_settings().hotkeys.binding(slot).enabled);
        key(&window, VK_RETURN, 0);
        assert!(window.current_settings().hotkeys.binding(slot).enabled);
    }
    focus(&window, SettingsRecordHotkey(HotkeySlot::Undo));
    key(&window, VK_SPACE, 0);
    unsafe {
        settings_wnd_proc(
            window.hwnd(),
            windows::Win32::UI::WindowsAndMessaging::WM_KILLFOCUS,
            WPARAM(0),
            LPARAM(0),
        );
    }
    assert!(!window.capture_hotkey(initial.hotkeys.summon.combo));
    key(&window, VK_ESCAPE, 0);
    assert!(!window.is_visible());
}

#[test]
fn keyboard_reaches_all_pages_paper_white_and_drag_practice() {
    let window = detached_settings(480, 390, 144);
    let original = window.current_settings();
    for tab in [General, Layout, LiveGroup, Diagnostics, Appearance] {
        focus(&window, SettingsTab(tab));
        key(&window, VK_SPACE, 0);
        assert_eq!(window.inner.borrow().tab, tab);
    }
    assert!(!original.paper_white);
    focus(&window, SettingsAction::TogglePaperWhite);
    key(&window, VK_RETURN, 0);
    assert!(window.current_settings().paper_white);
    focus(&window, SettingsResetDefaults);
    key(&window, VK_SPACE, 0);
    assert_eq!(window.current_settings(), original);
    focus(&window, SettingsTab(Shortcuts));
    key(&window, VK_RETURN, 0);
    focus(&window, SettingsAction::TryDrag);
    key(&window, VK_RETURN, 0);
    focus(&window, SettingsAction::Zone(1));
    key(&window, VK_RETURN, 0);
    assert_eq!(window.inner.borrow().practice, Practice::Ready);
    key(&window, VK_RETURN, original.drag_modifier as u32);
    assert_eq!(window.inner.borrow().practice, Practice::Placed(1));
    key(&window, VK_ESCAPE, 0);
    assert!(window.is_visible());
    assert_eq!(window.current_settings(), original);
    focus(&window, SettingsAction::TrySelect);
    key(&window, VK_RETURN, 0);
    assert!(!window.is_visible());
    use crate::tray_popover::{PopoverCommand, WM_APP_POPOVER_ACTION};
    use windows::Win32::UI::WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW};
    let mut msg = MSG::default();
    assert!(
        unsafe {
            PeekMessageW(
                &mut msg,
                Some(window.hwnd()),
                WM_APP_POPOVER_ACTION,
                WM_APP_POPOVER_ACTION,
                PM_REMOVE,
            )
        }
        .as_bool()
    );
    assert_eq!(msg.wParam.0, PopoverCommand::SelectScreen as usize);
}

#[test]
fn registration_conflicts_offer_independent_replacements() {
    let window = detached_settings(880, 660, 96);
    let prefs = window.current_settings();
    let slots = [HotkeySlot::SelectScreen, HotkeySlot::ToggleHud];
    let conflicts = slots.map(|slot| HotkeyConflict {
        action_label: slot.label().into(),
        shortcut: prefs.hotkeys.binding(slot).display_label(),
        reason: "已被其他程序占用".into(),
    });
    window.sync_runtime_status(prefs.clone(), conflicts.to_vec(), None, None);
    let alt = HotkeyCombo::new(7, b'2' as u32);
    focus(&window, SettingsAction::Suggest(slots[0], alt));
    key(&window, VK_RETURN, 0);
    let updated = window.current_settings();
    assert_eq!(updated.hotkeys.screen_select.combo, alt);
    assert_eq!(updated.hotkeys.summon, prefs.hotkeys.summon);
    assert!(
        window
            .inner
            .borrow()
            .hit_map
            .bounds_for(SettingsAction::Suggest(
                slots[1],
                HotkeyCombo::ctrl_shift(VK_SPACE.0.into())
            ))
            .is_some()
    );
    focus(&window, SettingsFixPhotoshopUndo);
    key(&window, VK_SPACE, 0);
    assert_eq!(
        window.current_settings().hotkeys.undo.combo,
        HotkeyCombo::ctrl_shift(b'Z' as u32)
    );
}

#[test]
fn hovering_or_recording_reveals_only_the_active_toggle() {
    let ctx = GraphicsContext::warp().unwrap();
    let mut surface = DCompSurface::detached(&ctx, HWND::default(), 880, 660, 96).unwrap();
    let prefs = AppSettings::default();
    let slot = HotkeySlot::SelectScreen;
    for recording in [false, true] {
        let view = SettingsView {
            tab: Shortcuts,
            settings: &prefs,
            status: None,
            os_conflicts: &[],
            recording_slot: recording.then_some(slot),
            inline_feedback: None,
            hovered: (!recording).then_some(SettingsRecordHotkey(slot).into()),
            focus: recording.then_some(SettingsRecordHotkey(slot).into()),
            practice: Practice::Off,
        };
        let mut hits = HitMap::default();
        surface
            .render(&ctx, |p| {
                panels::paint(
                    p,
                    &Palette::for_mode(ThemeMode::Light),
                    BackdropKind::Win10DComp,
                    &view,
                    &mut hits,
                    0.,
                );
                if let Some(dir) = std::env::var_os("PANESET_SETTINGS_FRAMES") {
                    let name = if recording {
                        "edit_880x660.bgra"
                    } else {
                        "hover_880x660.bgra"
                    };
                    std::fs::write(
                        std::path::PathBuf::from(dir).join(name),
                        p.frame_bgra().unwrap(),
                    )
                    .unwrap();
                }
            })
            .unwrap();
        let toggle = SettingsToggleHotkey(slot);
        let r = hits.bounds_for(toggle).unwrap();
        assert_eq!(
            hits.hit_test(r.x + r.w / 2., r.y + r.h / 2.),
            Some(toggle.into())
        );
        assert_eq!(
            hits.hit_test(704., 140.),
            Some(SettingsRecordHotkey(slot).into())
        );
        assert!(
            hits.bounds_for(SettingsToggleHotkey(HotkeySlot::ToggleHud))
                .is_none()
        );
    }
}

#[test]
fn practice_cancels_outside_the_zones_and_requires_exact_modifiers() {
    let window = detached_settings(880, 660, 96);
    let settings = window.current_settings();
    let mods = settings.drag_modifier as u32;
    let mut inner = window.inner.borrow_mut();
    interaction::activate(window.hwnd(), &mut inner, SettingsAction::TryDrag, false);
    let right = inner.hit_map.bounds_for(SettingsAction::Zone(1)).unwrap();
    let hit = inner.hit_map.hit_test(right.x + 10., right.y + 10.);
    for (target, keys, outcome) in [
        (hit, mods | crate::settings::MOD_WIN_BIT, Practice::Ready),
        (None, mods, Practice::Ready),
        (hit, mods, Practice::Placed(1)),
    ] {
        inner.practice = Practice::Dragging;
        interaction::drop_sample(window.hwnd(), &mut inner, target, keys);
        assert_eq!(inner.practice, outcome);
        assert_eq!(inner.settings, settings);
    }
}
