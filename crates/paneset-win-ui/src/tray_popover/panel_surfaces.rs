use super::*;
use crate::settings::HotkeyCombo;
use crate::state::{HotkeyConflict, HudNotice};
use paneset_protocol::{SnapshotKind, SnapshotSummary};

#[test]
fn manual_selection_and_all_history_steps_remain_accessible_with_conflicts() {
    use HitTarget::*;
    let ctx = GraphicsContext::warp().unwrap();
    let mut state = TrayPopoverState::default();
    state.hotkeys.screen_select.combo = HotkeyCombo::new(15, 8);
    state.hotkeys.screen_select.enabled = true;
    state.hotkey_conflicts.push(HotkeyConflict {
        action_label: HotkeySlot::SelectScreen.label().into(),
        shortcut: state.hotkeys.screen_select.display_label(),
        reason: "注册失败".into(),
    });
    state.snapshots = (1..=8)
        .rev()
        .map(|id| SnapshotSummary {
            id,
            created_unix_ms: id,
            label: format!("排布 {id}"),
            kind: SnapshotKind::Arrange,
            window_count: 3,
        })
        .collect();
    state.last_notice = Some(HudNotice {
        severity: NoticeSeverity::Warning,
        text: "有一扇窗口已关闭，其余窗口已恢复。".into(),
    });
    for (w, h, dpi, mode) in [
        (368, 500, 96, ThemeMode::Light),
        (290, 348, 192, ThemeMode::Dark),
    ] {
        let mut surface =
            DCompSurface::detached(&ctx, HWND::default(), w * dpi / 96, h * dpi / 96, dpi).unwrap();
        let quick = QuickRows::measure(&state, &ctx, w as f32);
        let mut remaining = vec![
            TraySelectScreen,
            TraySummonHud,
            TrayArrangeScreen,
            TrayMru2,
            TrayUndoLatest,
        ];
        remaining.extend((0..8).map(TrayRestoreSnapshot));
        let limit = compute_popover_height(&state, quick) - h as f32;
        let mut scroll: f32 = 0.;
        loop {
            let mut hits = HitMap::default();
            surface
                .render(&ctx, |p| {
                    paint_popover(
                        p,
                        &Palette::for_mode(mode),
                        BackdropKind::SolidFallback,
                        &state,
                        &mut hits,
                        scroll,
                        quick,
                    )
                })
                .unwrap();
            for t in [TrayOpenSettings, TrayRefresh, TrayQuit] {
                let r = hits.bounds_for(t).unwrap();
                assert_eq!(hits.hit_test(r.x + r.w / 2., r.y + r.h / 2.), Some(t));
            }
            if scroll == 0. {
                assert!(hits.bounds_for(TraySelectScreen).is_some());
            }
            remaining.retain(|&target| {
                let Some(r) = hits.bounds_for(target) else {
                    return true;
                };
                assert_eq!(hits.hit_test(r.x + r.w / 2., r.y + r.h / 2.), Some(target));
                r.h < 32.
            });
            if scroll >= limit {
                break;
            }
            scroll = (scroll + 126.).min(limit);
        }
        assert!(remaining.is_empty(), "{remaining:?}");
    }
}

#[test]
fn tray_keyboard_scrolls_to_history_and_mouse_release_cannot_change_the_command() {
    use HitTarget::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        MSG, PM_REMOVE, PeekMessageW, SendMessageW, WM_LBUTTONDOWN, WM_MOUSEWHEEL,
    };
    let tray = TrayPopover::create(
        HWND::default(),
        Rc::new(GraphicsContext::warp().unwrap()),
        ThemeMode::Dark,
    )
    .unwrap();
    let hwnd = tray.hwnd();
    let state = TrayPopoverState {
        snapshots: (1..=12)
            .rev()
            .map(|id| SnapshotSummary {
                id,
                created_unix_ms: id,
                kind: SnapshotKind::Arrange,
                window_count: 2,
                label: format!("排布记录 {id}"),
            })
            .collect(),
        ..Default::default()
    };
    {
        let mut inner = tray.inner.borrow_mut();
        inner.quick = QuickRows::measure(&state, &inner.graphics, 368.);
        inner.state = state;
        inner.visible = true;
        inner.dpi = 96;
        ensure_surface(&mut inner, hwnd, 368, 380);
        render_popover(hwnd, &mut inner);
    }
    let send = |msg, key, x: isize, y: isize| unsafe {
        SendMessageW(hwnd, msg, Some(WPARAM(key)), Some(LPARAM(x | (y << 16))))
    };
    let key = |vk| {
        send(WM_KEYDOWN, vk, 0, 0);
    };
    let selected = || tray.inner.borrow().state.hovered.unwrap();
    let command = || {
        let mut msg = MSG::default();
        unsafe {
            PeekMessageW(
                &mut msg,
                None,
                WM_APP_POPOVER_ACTION,
                WM_APP_POPOVER_ACTION,
                PM_REMOVE,
            )
        }
        .as_bool()
        .then_some(msg.wParam.0)
    };
    send(WM_LBUTTONDOWN, 0, 80, 89);
    send(WM_LBUTTONUP, 0, 80, 131);
    assert!(tray.is_visible());
    assert_eq!(command(), None);
    key(0x24);
    assert_eq!(selected(), TraySelectScreen);
    key(0x09);
    assert_eq!(selected(), TraySummonHud);
    key(0x23);
    assert_eq!(selected(), TrayQuit);
    key(0x25);
    assert_eq!(selected(), TrayRefresh);
    key(0x27);
    for _ in 0..3 {
        key(0x26);
    }
    assert_eq!(selected(), TrayRestoreSnapshot(11));
    let row = || tray.inner.borrow().hit_map.bounds_for(selected()).unwrap();
    let last = row();
    assert!(last.y >= 58. && last.bottom() <= 320. && last.h >= 54.);
    let y = (last.y + 25.) as isize;
    send(WM_LBUTTONDOWN, 0, 60, y);
    send(WM_MOUSEWHEEL, 120 << 16, 0, 0);
    send(WM_LBUTTONUP, 0, 60, y);
    assert_eq!(command(), None);
    key(0x24);
    key(0x22);
    assert!(matches!(selected(), TrayRestoreSnapshot(_)));
    key(0x21);
    assert_eq!(selected(), TraySelectScreen);
    for _ in 0..10 {
        key(0x28);
    }
    assert_eq!(selected(), TrayRestoreSnapshot(5));
    assert!(row().h >= 54.);
    key(0x20);
    assert_eq!(
        command(),
        Some(PopoverCommand::RestoreSnapshotBase as usize + 5)
    );
    assert!(!tray.is_visible());
}
