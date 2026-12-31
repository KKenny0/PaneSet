#![cfg(windows)]

use paneset_protocol::Rect;
use paneset_protocol::ZoneTemplate::*;
use paneset_win_ui::drag_monitor::{DragTemplateInput, TemplateAction::*};
use paneset_win_ui::drag_overlay::TemplateShortcuts::*;
use paneset_win_ui::layout_box::{DpiScale, compute_drag_toolbar};
use paneset_win_ui::settings::DragModifier::{self, *};

use windows::Win32::UI::WindowsAndMessaging::{KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED};

fn key(vk: u32) -> KBDLLHOOKSTRUCT {
    KBDLLHOOKSTRUCT {
        vkCode: vk,
        ..Default::default()
    }
}

#[test]
fn numpad_release_tracks_the_same_physical_key_and_ignores_injection() {
    let mut input = DragTemplateInput::default();
    let numpad = KBDLLHOOKSTRUCT {
        scanCode: 0x4f,
        ..key(0x61)
    };
    let end = KBDLLHOOKSTRUCT {
        scanCode: 0x4f,
        ..key(0x23)
    };
    let injected = KBDLLHOOKSTRUCT {
        flags: LLKHF_INJECTED,
        ..numpad
    };
    let extended = KBDLLHOOKSTRUCT {
        flags: LLKHF_EXTENDED,
        ..end
    };
    assert_eq!(input.key(&end, true, false, DigitsAndWheel), Pass);
    assert_eq!(input.key(&injected, true, false, DigitsAndWheel), Pass);
    assert_eq!(
        input.key(&numpad, true, false, DigitsAndWheel),
        Select(TwoColumns)
    );
    assert_eq!(input.key(&injected, false, false, Hover), Pass);
    assert_eq!(input.key(&extended, false, false, Hover), Pass);
    assert_eq!(input.key(&end, false, false, Hover), Consume);
    assert_eq!(input.key(&end, false, false, Hover), Pass);
}

#[test]
fn ctrl_shift_numbers_have_one_effect_and_a_paired_release() {
    let mut input = DragTemplateInput::default();
    let enabled = DragTemplateInput::shortcuts(CtrlShift, false);
    for (i, template) in [
        TwoColumns,
        MainAndSide,
        Grid,
        ThreeColumns,
        TwoRows,
        SideAndMain,
    ]
    .into_iter()
    .enumerate()
    {
        for vk in [0x31 + i as u32, 0x61 + i as u32] {
            assert_eq!(input.key(&key(vk), true, false, enabled), Select(template));
            assert_eq!(input.key(&key(vk), true, true, enabled), Consume);
            assert_eq!(input.key(&key(vk), true, false, Hover), Consume);
            assert_eq!(input.key(&key(vk), false, false, Hover), Consume);
            assert_eq!(input.key(&key(vk), false, false, enabled), Pass);
        }
    }
}

#[test]
fn preexisting_presses_and_unrelated_keys_remain_with_their_owner() {
    let mut input = DragTemplateInput::default();
    for vk in [0x30, 0x37, 0x60, 0x67, 0x41, 0xe5, 0xe7, 0x1b] {
        assert_eq!(input.key(&key(vk), true, false, DigitsAndWheel), Pass);
        assert_eq!(input.key(&key(vk), false, false, DigitsAndWheel), Pass);
    }
    assert_eq!(input.key(&key(0x31), true, true, DigitsAndWheel), Pass);
    assert_eq!(input.key(&key(0x31), false, false, DigitsAndWheel), Pass);
    assert_eq!(input.key(&key(0x31), true, false, Hover), Pass);
    assert_eq!(input.key(&key(0x31), true, false, DigitsAndWheel), Pass);
    assert_eq!(input.key(&key(0x31), false, false, DigitsAndWheel), Pass);
    assert_eq!(
        input.key(&key(0x31), true, false, DigitsAndWheel),
        Select(TwoColumns)
    );
    assert_eq!(
        input.key(&key(0x61), true, false, DigitsAndWheel),
        Select(TwoColumns)
    );
    assert_eq!(input.key(&key(0x31), false, false, Hover), Consume);
    assert_eq!(input.key(&key(0x61), false, false, Hover), Consume);
}

#[test]
fn all_modifier_chords_require_exact_match_and_preserve_win_digits() {
    let modifiers: [DragModifier; 15] = [
        Alt,
        Ctrl,
        CtrlAlt,
        Shift,
        AltShift,
        CtrlShift,
        CtrlAltShift,
        Win,
        AltWin,
        CtrlWin,
        CtrlAltWin,
        ShiftWin,
        AltShiftWin,
        CtrlShiftWin,
        CtrlAltShiftWin,
    ];
    for (i, modifier) in modifiers.into_iter().enumerate() {
        for mask in 0..16 {
            assert_eq!(
                DragTemplateInput::matches_modifier(
                    modifier,
                    mask & 2 != 0,
                    mask & 1 != 0,
                    mask & 4 != 0,
                    mask & 8 != 0,
                    false
                ),
                mask == i + 1
            );
        }
        assert!(!DragTemplateInput::matches_modifier(
            modifier, true, true, false, false, true
        ));
        let mut input = DragTemplateInput::default();
        let shortcuts = DragTemplateInput::shortcuts(modifier, false);
        assert_eq!(
            input.key(&key(0x32), true, false, shortcuts),
            if i < 7 { Select(MainAndSide) } else { Pass }
        );
        assert_eq!(
            input.key(&key(0x32), false, false, shortcuts),
            if i < 7 { Consume } else { Pass }
        );
        assert_eq!(
            input.scroll(120, TwoColumns, shortcuts),
            Select(MainAndSide)
        );
        let ime = DragTemplateInput::shortcuts(modifier, true);
        assert_eq!(input.key(&key(0x33), true, false, ime), Pass);
        assert_eq!(input.key(&key(0x33), false, false, ime), Pass);
        assert_eq!(input.scroll(120, TwoColumns, ime), Pass);
    }
}

#[test]
fn high_resolution_wheel_reverses_wraps_and_resets_when_inactive() {
    let mut input = DragTemplateInput::default();
    assert_eq!(input.scroll(90, TwoColumns, Wheel), Consume);
    assert_eq!(input.scroll(-60, TwoColumns, Wheel), Consume);
    assert_eq!(input.scroll(-60, TwoColumns, Wheel), Select(SideAndMain));
    assert_eq!(input.scroll(240, SideAndMain, Wheel), Select(MainAndSide));
    assert_eq!(input.scroll(90, TwoColumns, Wheel), Consume);
    assert_eq!(input.scroll(45, TwoColumns, Hover), Pass);
    assert_eq!(input.scroll(30, TwoColumns, Wheel), Consume);
    assert_eq!(input.scroll(90, TwoColumns, Wheel), Select(MainAndSide));
}

#[test]
fn thumbnail_order_matches_the_digit_actions_at_each_scale() {
    for dpi in [96, 120, 144, 192] {
        let work = Rect::new(-1920, 40, 1920, 1040);
        let toolbar = compute_drag_toolbar(work, DpiScale::from_dpi(dpi));
        let slots = &toolbar.slots;
        let mut input = DragTemplateInput::default();
        assert_eq!(slots.len(), 6);
        for (i, slot) in slots.iter().enumerate() {
            assert_eq!(
                input.key(&key(0x31 + i as u32), true, false, DigitsAndWheel),
                Select(slot.template)
            );
        }
        assert_eq!(slots[2].template, Grid);
        assert_eq!(slots[5].template, SideAndMain);
    }
}

#[test]
fn toolbar_fits_small_work_areas_at_high_dpi() {
    for width in [720, 960, 1280, 1920] {
        for dpi in [96, 120, 144, 168, 192, 240] {
            let work = Rect::new(-width, -720, width, 720);
            let toolbar = compute_drag_toolbar(work, DpiScale::from_dpi(dpi));
            let slots = &toolbar.slots;
            let b = toolbar.bounds;
            assert!(
                b.x >= work.x
                    && b.right() <= work.right()
                    && b.y >= work.y
                    && b.bottom() <= work.bottom()
            );
            assert_eq!(slots.len(), 6);
            for (i, slot) in slots.iter().enumerate() {
                let r = slot.rect;
                assert!(r.x > b.x && r.right() < b.right() && r.y > b.y && r.bottom() < b.bottom());
                assert!(
                    r.x > work.x
                        && r.right() < work.right()
                        && r.y > work.y
                        && r.bottom() < work.bottom(),
                    "{width}@{dpi} {r:?}"
                );
                assert!(
                    slots[..i].iter().all(
                        |s| s.rect.right() < i64::from(r.x) || s.rect.bottom() < i64::from(r.y)
                    )
                );
            }
        }
    }
}
