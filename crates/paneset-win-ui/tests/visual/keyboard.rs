use super::*;
#[cfg(feature = "panels-preview")]
use paneset_win_ui::settings::MOD_WIN_BIT as WIN;
use paneset_win_ui::settings::{MOD_ALT_BIT as ALT, MOD_CTRL_BIT as CTRL, MOD_SHIFT_BIT as SHIFT};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

struct ThreadKeys([u8; 256]);

impl Drop for ThreadKeys {
    fn drop(&mut self) {
        unsafe { SetKeyboardState(&self.0) }.unwrap();
    }
}

pub(super) fn press(hwnd: HWND, mods: u32, key: VIRTUAL_KEY) {
    key_down(hwnd, mods, key, false);
}

fn key_down(hwnd: HWND, mods: u32, key: VIRTUAL_KEY, repeat: bool) {
    let mut old = ThreadKeys([0; 256]);
    unsafe { GetKeyboardState(&mut old.0) }.unwrap();
    let mut pressed = [0; 256];
    for (bit, vk) in [
        (ALT, VK_MENU),
        (CTRL, VK_CONTROL),
        (SHIFT, VK_SHIFT),
        #[cfg(feature = "panels-preview")]
        (WIN, VK_LWIN),
    ] {
        if mods & bit != 0 {
            pressed[vk.0 as usize] = 128;
        }
    }
    pressed[key.0 as usize] = 128;
    unsafe {
        SetKeyboardState(&pressed).unwrap();
        let alt = mods & ALT != 0;
        let msg = if alt { WM_SYSKEYDOWN } else { WM_KEYDOWN };
        let flags = 1 | (isize::from(repeat) << 30) | (isize::from(alt) << 29);
        SendMessageW(hwnd, msg, Some(WPARAM(key.0 as usize)), Some(LPARAM(flags)));
        if mods == 0 && (key == VK_SPACE || (VK_A.0..=VK_Z.0).contains(&key.0)) {
            let ch = (key.0 as u8).to_ascii_lowercase();
            SendMessageW(
                hwnd,
                WM_CHAR,
                Some(WPARAM(ch as usize)),
                Some(LPARAM(flags)),
            );
        }
        SendMessageW(
            hwnd,
            if alt { WM_SYSKEYUP } else { WM_KEYUP },
            Some(WPARAM(key.0 as usize)),
            None,
        );
    }
}

fn text(hwnd: HWND, value: &str) {
    for ch in value.encode_utf16() {
        unsafe {
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM(ch as usize)), None);
        }
    }
}

pub(super) fn check(
    hud: &OverviewHud,
    windows: &[WindowInfo],
    display: &DisplayArea,
    actions: &RefCell<VecDeque<HudAction>>,
) {
    let hwnd = hud.hwnd();
    check_registration(hwnd);
    let id = |i: usize| windows[i].identity.id;
    let state = |n: usize| {
        let mut samples = windows[..n].to_vec();
        samples[1].display_id = DisplayId(2);
        let mut view = Surface1State::new(
            vec![
                display.clone(),
                DisplayArea {
                    id: DisplayId(2),
                    is_primary: false,
                    ..display.clone()
                },
            ],
            samples,
            Some(id(0)),
            None,
            vec![],
            ArrangementKind::Automatic,
        );
        view.gap_px = 0;
        view
    };
    let show = |view| {
        actions.borrow_mut().clear();
        hud.show(view, Instant::now());
        pump(50);
        assert!(hud.is_visible());
    };
    let untouched = || {
        assert!(
            hud.is_visible() && actions.borrow().is_empty(),
            "{:?}",
            actions.borrow()
        )
    };
    let commit = |expected: &[WindowId], layout, display_id| {
        press(hwnd, 0, VK_RETURN);
        assert!(!hud.is_visible(), "提交后总览仍然可见");
        let msg = actions.borrow_mut().pop_front();
        assert!(
            matches!(&msg,Some(HudAction::CommitArrange{window_ids,kind,display_id:display,gap:Some(0),..})
          if window_ids==expected && *display==DisplayId(display_id) && *kind==layout),
            "{msg:?}"
        );
        assert!(actions.borrow().is_empty());
    };

    show(state(6));
    press(hwnd, CTRL, VK_RETURN);
    assert!(matches!(
        actions.borrow_mut().pop_front(),
        Some(HudAction::QuickMru { count: 2, .. })
    ));
    assert!(!hud.is_visible());

    show(state(6));
    press(hwnd, 0, VK_RIGHT);
    press(hwnd, 0, VK_SPACE);
    key_down(hwnd, 0, VK_SPACE, true);
    press(hwnd, CTRL, VK_RETURN);
    untouched();
    press(hwnd, CTRL | ALT, VK_S);
    press(hwnd, SHIFT | ALT, VK_3);
    press(hwnd, ALT, VK_RETURN);
    press(hwnd, CTRL | SHIFT, VK_RETURN);
    key_down(hwnd, 0, VK_RETURN, true);
    untouched();
    commit(&[id(0), id(1)], ArrangementKind::Automatic, 1);

    show(state(6));
    press(hwnd, CTRL, VK_F);
    press(hwnd, CTRL, VK_RETURN);
    untouched();
    press(hwnd, 0, VK_ESCAPE);
    untouched();
    press(hwnd, CTRL, VK_F);
    press(hwnd, SHIFT, VK_RETURN);
    untouched();
    text(hwnd, "工作簿");
    press(hwnd, SHIFT, VK_RETURN);
    text(hwnd, "编辑器");
    press(hwnd, 0, VK_RETURN);
    untouched();
    press(hwnd, 0, VK_DOWN);
    press(hwnd, 0, VK_RETURN);
    untouched();
    press(hwnd, SHIFT, VK_RETURN);
    text(hwnd, "不存在的窗口");
    press(hwnd, SHIFT, VK_RETURN);
    press(hwnd, 0, VK_RETURN);
    press(hwnd, CTRL, VK_RETURN);
    untouched();
    press(hwnd, 0, VK_ESCAPE);
    untouched();
    press(hwnd, ALT, VK_L);
    press(hwnd, ALT, VK_M);
    press(hwnd, ALT, VK_2);
    #[cfg(feature = "panels-preview")]
    {
        press(hwnd, 0, VK_RETURN);
        untouched();
    }
    commit(&[id(0), id(1), id(2)], ArrangementKind::MainAndOthers, 2);

    let mut view = state(6);
    view.toggle_candidate(1);
    show(view);
    unsafe {
        SendMessageW(hwnd, WM_IME_STARTCOMPOSITION, None, None);
        SendMessageW(hwnd, WM_IME_COMPOSITION, None, Some(LPARAM(8)));
    }
    for (mods, key) in [
        (0, VK_SPACE),
        (ALT, VK_3),
        (ALT, VK_G),
        (ALT, VK_S),
        (CTRL, VK_RETURN),
        (0, VK_ESCAPE),
        (0, VK_RETURN),
    ] {
        press(hwnd, mods, key);
        untouched();
    }
    unsafe {
        SendMessageW(hwnd, WM_IME_ENDCOMPOSITION, None, None);
    }
    commit(&[id(0), id(1)], ArrangementKind::Automatic, 1);

    if cfg!(feature = "paper-ui") {
        show(state(6));
        press(hwnd, 0, VK_W);
        key_down(hwnd, 0, VK_W, true);
        press(hwnd, 0, VK_E);
        press(hwnd, ALT, VK_UP);
        press(hwnd, ALT, VK_S);
        press(hwnd, ALT, VK_3);
        press(hwnd, ALT, VK_G);
        key_down(hwnd, ALT, VK_G, true);
        assert!(matches!(
            actions.borrow_mut().pop_front(),
            Some(HudAction::SetDefaultLiveGroup(true))
        ));
        untouched();
        commit(&[id(2), id(1), id(0)], ArrangementKind::Grid, 1);

        let scroll = || {
            unsafe {
                SendMessageW(
                    hwnd,
                    WM_MOUSEWHEEL,
                    Some(WPARAM(((-240i16) as u16 as usize) << 16)),
                    Some(LPARAM(0)),
                );
            }
            finish_scroll(hud);
            assert_eq!(hud.scroll_position(), Some(112.));
        };
        show(state(30));
        scroll();
        press(hwnd, 0, VK_SPACE);
        assert_eq!(
            hud.scroll_position(),
            Some(112.),
            "Space 不应返回离屏的旧候选"
        );
        let first = if cfg!(feature = "panels-preview") {
            4
        } else {
            3
        };
        commit(&[id(0), id(first)], ArrangementKind::Automatic, 1);

        show(state(30));
        scroll();
        press(hwnd, 0, VK_Q);
        press(hwnd, 0, VK_W);
        press(hwnd, ALT, VK_1);
        commit(
            &[id(0), id(first), id(first + 1)],
            ArrangementKind::Columns,
            1,
        );

        show(state(6));
        let mut refreshed = windows[..7].to_vec();
        refreshed[1].identity.pid = refreshed[1].identity.pid.wrapping_add(1);
        refreshed[2].title = "已更新的标题".into();
        refreshed.reverse();
        hud.update_after_undo(
            vec![display.clone()],
            refreshed,
            vec![],
            paneset_win_ui::state::HudNotice {
                severity: paneset_win_ui::state::NoticeSeverity::Info,
                text: "已撤销".into(),
            },
        );
        press(hwnd, 0, VK_W);
        press(hwnd, 0, VK_E);
        commit(&[id(0), id(2)], ArrangementKind::Automatic, 1);

        let mut view = state(6);
        view.set_scope(paneset_win_ui::state::WindowScope::TargetScreen);
        show(view);
        press(hwnd, CTRL, VK_RETURN);
        untouched();
        press(hwnd, 0, VK_W);
        press(hwnd, ALT, VK_L);
        press(hwnd, 0, VK_W);
        commit(&[id(0), id(2), id(1)], ArrangementKind::Automatic, 1);
    }
    #[cfg(feature = "panels-preview")]
    {
        for _ in 0..2 {
            show(state(6));
            press(hwnd, 0, VK_W);
            for extra in [CTRL, SHIFT, WIN] {
                for key in [VK_O, VK_S, VK_UP, VK_G, VK_3, VK_RETURN] {
                    press(hwnd, ALT | extra, key);
                    untouched();
                }
            }
            press(hwnd, ALT, VK_O);
            key_down(hwnd, ALT, VK_O, true);
            click(hwnd, 861, 303);
            press(hwnd, ALT, VK_O);
            click(hwnd, 450, 578);
            commit(&[id(1), id(0)], ArrangementKind::Columns, 1);
            assert!(actions.borrow().is_empty());
        }
        show(state(6));
        press(hwnd, CTRL, VK_F);
        text(hwnd, "浏览器");
        press(hwnd, 0, VK_RETURN);
        untouched();
        press(hwnd, 0, VK_ESCAPE);
        press(hwnd, 0, VK_W);
        press(hwnd, 0, VK_TAB);
        press(hwnd, SHIFT, VK_TAB);
        commit(&[id(0), id(1)], ArrangementKind::Automatic, 1);
    }
    show(state(6));
    press(hwnd, CTRL, VK_F);
    text(hwnd, "资料");
    press(hwnd, 0, VK_ESCAPE);
    untouched();
    press(hwnd, 0, VK_ESCAPE);
    assert!(!hud.is_visible() && actions.borrow().is_empty());
    println!("HUD keyboard input, scope, IME, selection order and cancellation passed");
}

fn check_registration(hwnd: HWND) {
    use paneset_win_ui::{
        hotkeys::HotkeyManager,
        settings::{HotkeyCombo, HotkeyConfig, HotkeySlot},
    };
    let mut config = HotkeyConfig::default();
    for (i, slot) in HotkeySlot::ALL.into_iter().enumerate() {
        let b = config.binding_mut(slot);
        b.enabled = true;
        b.combo = HotkeyCombo::new(CTRL | SHIFT | ALT, VK_F13.0 as u32 + i as u32);
    }
    let slot = HotkeySlot::SelectScreen;
    let combo = config.binding(slot).combo;
    let packet = (combo.vk << 16) | combo.modifiers;
    let mut manager = HotkeyManager::register_from_config(hwnd, &config);
    assert_eq!(manager.registered_count(), 5, "{:?}", manager.conflicts());
    assert_eq!(manager.resolve(5, packet), Some(slot));
    assert_eq!(manager.resolve(5, packet ^ SHIFT), None);
    assert_eq!(manager.resolve(5, packet ^ (1 << 16)), None);
    assert_eq!(manager.resolve(2, packet), None);
    let mut second = config.clone();
    for s in HotkeySlot::ALL {
        second.binding_mut(s).enabled = s == slot;
    }
    let mut contender = HotkeyManager::register_from_config(HWND::default(), &second);
    assert!(contender.conflict_for(slot).is_some());
    assert_eq!(contender.resolve(5, packet), None);
    config.binding_mut(slot).enabled = false;
    manager.rebind(&config);
    assert_eq!(manager.resolve(5, packet), None);
    assert_eq!(manager.registered_count(), 4);
    contender.rebind(&second);
    assert_eq!(
        contender.registered_count(),
        1,
        "{:?}",
        contender.conflicts()
    );
    drop(contender);
    config.binding_mut(slot).enabled = true;
    for _ in 0..3 {
        manager.rebind(&config);
        assert_eq!(manager.registered_count(), 5);
        assert!(manager.conflicts().is_empty());
    }
}

#[cfg(feature = "panels-preview")]
pub(super) fn compact(
    hud: &OverviewHud,
    windows: &[WindowInfo],
    display: &DisplayArea,
    actions: &RefCell<VecDeque<HudAction>>,
    suffix: &str,
) {
    let hwnd = hud.hwnd();
    for (width, height, key, x, y) in [(608, 304, VK_Q, 287, 198), (736, 348, VK_W, 342, 242)] {
        let work = Rect::new(320, 220, width + 32, height + 16);
        let mut state = Surface1State::new(
            vec![DisplayArea {
                bounds: work,
                work_area: work,
                ..display.clone()
            }],
            windows[..2].to_vec(),
            None,
            Some(display.id),
            vec![],
            ArrangementKind::Automatic,
        );
        state.stage = Some(StageStatus {
            phase: StagePhase::Idle,
            sources: vec![],
            allowed: vec![],
            hidden: vec![],
            blocked: vec![],
        });
        let first = usize::from(key == VK_Q);
        state.toggle_candidate(first);
        assert!(actions.borrow().is_empty());
        hud.show(state, Instant::now());
        finish_scroll(hud);
        pump(100);
        assert!(hud.is_visible());
        press(hwnd, 0, key);
        click(hwnd, x, y);
        capture(hwnd, &format!("hud_compact_{width}_{suffix}"));
        assert!(actions.borrow().is_empty());
        press(hwnd, 0, VK_RETURN);
        assert!(
            !hud.is_visible(),
            "compact {width} {suffix} {key:?} actions {:?}",
            actions.borrow()
        );
        let expected = [windows[first].identity.id, windows[1 - first].identity.id];
        let action = actions.borrow_mut().pop_front();
        assert!(
            matches!(&action, Some(HudAction::CommitArrange {
            window_ids, kind: ArrangementKind::Columns, ..
        }) if window_ids == &expected),
            "{action:?}"
        );
    }

    for width in [480, 608, 736] {
        let work = Rect::new(320, 220, width + 32, 320);
        let mut view = Surface1State::new(
            vec![DisplayArea {
                bounds: work,
                work_area: work,
                ..display.clone()
            }],
            windows.to_vec(),
            Some(windows[0].identity.id),
            None,
            vec![],
            ArrangementKind::Columns,
        );
        view.stage = Some(StageStatus {
            phase: StagePhase::Idle,
            sources: vec![],
            allowed: vec![],
            hidden: vec![],
            blocked: vec![],
        });
        hud.show(view, Instant::now());
        finish_scroll(hud);
        assert_eq!(hud.scroll_position(), Some(0.));
        let cols = if width == 736 { 3 } else { 2 };
        for i in 1..=2 {
            unsafe {
                SendMessageW(
                    hwnd,
                    WM_MOUSEWHEEL,
                    Some(WPARAM(((-120i16) as u16 as usize) << 16)),
                    Some(LPARAM(0)),
                );
            }
            finish_scroll(hud);
            assert_eq!(hud.scroll_position(), Some(128. * i as f32));
        }
        press(hwnd, 0, VK_W);
        press(hwnd, ALT, VK_O);
        press(hwnd, ALT, VK_UP);
        press(hwnd, ALT, VK_O);
        press(hwnd, 0, VK_RETURN);
        assert!(!hud.is_visible(), "窄屏 {width} 未确认排布");
        let action = actions.borrow_mut().pop_front();
        assert!(
            matches!(&action, Some(HudAction::CommitArrange{window_ids,kind:ArrangementKind::Columns,..}) if window_ids==&[windows[2*cols+1].identity.id,windows[0].identity.id]),
            "{width} {action:?}"
        );
        assert!(actions.borrow().is_empty());
    }
}
