use super::*;
use paneset_win_ui::theme::{Palette, Rgba};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_Q, VK_W};

pub(super) fn check(
    hud: &OverviewHud,
    windows: &[WindowInfo],
    display: &DisplayArea,
    actions: &RefCell<VecDeque<HudAction>>,
    suffix: &str,
) {
    let hwnd = hud.hwnd();
    for (width, height, key, x, y) in [(608, 304, VK_Q, 559, 84), (736, 348, VK_W, 684, 112)] {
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
        keyboard::press(hwnd, 0, key);
        click(hwnd, x, y);
        capture(hwnd, &format!("hud_compact_{width}_{suffix}"));
        assert!(actions.borrow().is_empty());
        keyboard::press(hwnd, 0, VK_RETURN);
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
}

pub(super) fn pixels(name: &str, bgra: &[u8], width: i32, height: i32) {
    let pal = Palette::for_mode(if name.ends_with("_dark") {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    });
    let (focus, centers, y, card_key) = match (width, height) {
        (608, 304) => (10, [405, 457], 98, 29),
        (736, 348) => (238, [506, 570], 131, 259),
        _ => panic!("{name}: {width}×{height}"),
    };
    assert!(name.starts_with(&format!("hud_compact_{width}_")));
    let pixel = |x: i32, y: i32| {
        let i = ((y * width + x) * 4) as usize;
        [bgra[i + 2], bgra[i + 1], bgra[i]]
    };
    let distance = |a: [u8; 3], b: [u8; 3]| -> usize {
        a.into_iter()
            .zip(b)
            .map(|(a, b)| usize::from(a.abs_diff(b)))
            .sum()
    };
    let rgb = |color: Rgba| {
        let [r, g, b, _] = color.to_abgr_u32().to_le_bytes();
        [r, g, b]
    };
    for (x, y, color) in [
        (focus - 4, 100, pal.accent_ring),
        (focus + 60, 53, pal.accent_ring),
        (focus, 100, pal.accent),
        (card_key, 68, pal.kbd_bg),
        (21, height - 77, pal.kbd_bg),
    ] {
        assert!(distance(pixel(x, y), rgb(color)) < 12, "{name} ({x},{y})");
    }
    for x in centers {
        assert!(
            distance(pixel(x - 12, y), rgb(pal.hud_bg_solid)) < 12,
            "{name} preview {x}"
        );
        let ink = (-6..=6)
            .flat_map(|dy| (-5..=5).map(move |dx| (dx, dy)))
            .filter(|&(dx, dy)| distance(pixel(x + dx, y + dy), rgb(pal.hud_bg_solid)) > 300)
            .count();
        assert!(ink > 5, "{name} preview number {x}");
    }
    let mark = |x, y| distance(pixel(x, y), rgb(pal.kbd_bg)) > 300;
    let mut ink = 0;
    let mut differences = [0_usize; 4];
    for dy in -7..=7 {
        for dx in -7..=7 {
            let card = mark(card_key + dx, 77 + dy);
            ink += usize::from(card);
            for (i, mismatch) in differences.iter_mut().enumerate() {
                let footer = mark(21 + i as i32 + dx, height - 68 + dy);
                *mismatch += usize::from(card != footer);
            }
        }
    }
    assert!(
        ink > 10 && differences.into_iter().any(|d| d * 2 < ink),
        "{name} key mismatch {differences:?}/{ink}"
    );
}
