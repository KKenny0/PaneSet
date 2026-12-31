use super::*;
use crate::state::{HitTarget::*, SettingsTab::*};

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
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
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
                            targets
                                .extend([SettingsRecordHotkey(slot), SettingsToggleHotkey(slot)]);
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
                let view = SettingsView {
                    tab,
                    settings: &settings,
                    status: None,
                    os_conflicts: &conflicts,
                    recording_slot: None,
                    inline_feedback: None,
                    hovered: None,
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
                                    Some(SettingsRecordHotkey(HotkeySlot::ToggleHud))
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
                                        Some(SettingsDragModifier(key))
                                    );
                                }
                            }
                            LiveGroup => assert_eq!(
                                hits.hit_test(820., 174.),
                                Some(SettingsToggleDefaultLiveGroup)
                            ),
                            Appearance => {
                                for (x, theme) in [
                                    (326., ThemePreference::System),
                                    (535., ThemePreference::Light),
                                    (746., ThemePreference::Dark),
                                ] {
                                    assert_eq!(hits.hit_test(x, 197.), Some(SettingsTheme(theme)));
                                }
                                let track = hits.bounds_for(SettingsTransparency).unwrap();
                                assert_eq!(track.x + track.w / 2., 635.);
                                assert_eq!(
                                    hits.hit_test(779., 307.),
                                    Some(SettingsTransparencyStep(1))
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
fn settings_canvas_preserves_the_joint_and_explicit_transparency() {
    let ctx = GraphicsContext::warp().unwrap();
    let mut surface = DCompSurface::detached(&ctx, HWND::default(), 880, 660, 96).unwrap();
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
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
            };
            surface
                .render(&ctx, |p| {
                    let mut hits = HitMap::default();
                    panels::paint(p, &palette, backdrop, &view, &mut hits, 0.);
                    let pixels = p.frame_bgra().unwrap();
                    let rgba = |x: usize, y: usize| {
                        let i = (y * 880 + x) * 4;
                        [pixels[i + 2], pixels[i + 1], pixels[i], pixels[i + 3]]
                    };
                    let base = rgba(205, 140);
                    let first = rgba(500, 88);
                    assert_eq!(first, rgba(500, 436));
                    assert_eq!(first, rgba(500, 462));
                    assert_eq!(first[3], 255);
                    assert_eq!(base, rgba(226, 436));
                    let expected = ((100 - percent.unwrap_or(0)) as f32 * 2.55).round() as u8;
                    assert!(expected.abs_diff(base[3]) <= 1);
                    if percent.is_none() {
                        for (a, b) in base[..3].iter().zip(first) {
                            assert!((6..=15).contains(&a.abs_diff(b)), "{base:?} {first:?}");
                        }
                        if let Some(dir) = std::env::var_os("PANESET_SETTINGS_FRAMES") {
                            let name = format!("shortcuts_{mode:?}_880x660.bgra");
                            std::fs::write(std::path::PathBuf::from(dir).join(name), pixels)
                                .unwrap();
                        }
                    }
                })
                .unwrap();
        }
    }
}
