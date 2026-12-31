use super::*;
use paneset_win_ui::{
    live_group_chrome::LiveGroupAction,
    settings::HotkeySlot,
    state::HotkeyConflict,
    theme::{Palette, Rgba},
    tray_popover::{PopoverCommand, WM_APP_POPOVER_ACTION},
};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_END, VK_HOME, VK_UP};

struct Frame<'a> {
    name: &'a str,
    pixels: &'a [u8],
    width: i32,
    height: i32,
    pal: Palette,
}

fn rgb(c: Rgba) -> [u8; 3] {
    let [r, g, b, _] = c.to_abgr_u32().to_le_bytes();
    [r, g, b]
}

fn difference(a: [u8; 3], b: [u8; 3]) -> usize {
    a.into_iter()
        .zip(b)
        .map(|(x, y)| usize::from(x.abs_diff(y)))
        .sum()
}

impl Frame<'_> {
    fn pixel(&self, x: i32, y: i32) -> [u8; 3] {
        assert!(
            (0..self.width).contains(&x) && (0..self.height).contains(&y),
            "{} ({x},{y})",
            self.name
        );
        let i = ((y * self.width + x) * 4) as usize;
        [self.pixels[i + 2], self.pixels[i + 1], self.pixels[i]]
    }

    #[track_caller]
    fn fill(&self, x: i32, y: i32, c: Rgba) {
        let actual = self.pixel(x, y);
        let expected = rgb(c);
        assert!(
            actual
                .into_iter()
                .zip(expected)
                .all(|(a, b)| a.abs_diff(b) < 9),
            "{} ({x},{y}) {actual:?} expected {expected:?}",
            self.name
        );
    }

    fn contrast(&self, x: i32, y: i32, w: i32, h: i32, bg: Rgba) -> usize {
        (y..y + h)
            .map(|v| {
                (x..x + w)
                    .filter(|&u| difference(self.pixel(u, v), rgb(bg)) > 360)
                    .count()
            })
            .sum()
    }

    fn badge_pixels(&self, x: i32, y: i32, c: Rgba) -> usize {
        (y - 10..y + 10)
            .map(|v| {
                (x - 10..x + 10)
                    .filter(|&u| {
                        self.pixel(u, v)
                            .into_iter()
                            .zip(rgb(c))
                            .all(|(a, b)| a.abs_diff(b) < 12)
                    })
                    .count()
            })
            .sum()
    }

    fn glyph_distance(&self, x: i32, y: i32, other_x: i32, other_y: i32) -> usize {
        (-1..=1)
            .map(|offset| {
                (-7..=7)
                    .flat_map(|dy| (-7..=7).map(move |dx| (dx, dy)))
                    .map(|(dx, dy)| {
                        difference(
                            self.pixel(x + dx + offset, y + dy),
                            self.pixel(other_x + dx, other_y + dy),
                        )
                    })
                    .sum()
            })
            .min()
            .unwrap()
    }

    fn hud(&self, surface: &str) {
        let pal = &self.pal;
        let scroll = surface == "hud_scroll";
        let tall = scroll || surface == "hud_ten";
        let linked = surface == "hud_linked";
        let stage = surface == "hud_stage";
        let body_height = if tall { 800 } else { 590 };
        assert_eq!(
            (self.width, self.height),
            (1294, body_height + if stage { 40 } else { 0 }),
            "{}",
            self.name
        );
        let y = if scroll { 207 } else { 103 };
        let orders = match surface {
            "hud_reordered" | "hud_linked" => [2, 1],
            "hud_scroll" => [4, 5],
            "hud_ten" => [10, 9],
            "hud" | "hud_moved" | "hud_stage" => [1, 2],
            _ => panic!("unknown HUD capture {surface}"),
        };
        let xs = if tall { [288, 586] } else { [292, 594] };
        let keys = if tall { [43, 342, 638] } else { [43, 346, 646] };
        for x in keys {
            assert!(
                self.badge_pixels(x, y, pal.kbd_bg) > 200,
                "{} key at ({x},{y})",
                self.name
            );
            assert!(
                self.contrast(x - 8, y - 8, 16, 16, pal.kbd_bg) > 8,
                "{} blank key at ({x},{y})",
                self.name
            );
        }
        let first = if surface == "hud_ten" { 2 } else { 1 };
        for (x, n) in xs.into_iter().zip(orders) {
            let count = self.badge_pixels(x, y, pal.accent);
            assert!(
                count > 200,
                "{} missing badge {n} at ({x},{y}): {count}",
                self.name
            );
            assert!(
                self.contrast(x - 7, y - 7, 14, 14, pal.accent) > 5,
                "{} blank badge {n}",
                self.name
            );
            assert!(
                self.badge_pixels(973, 397 + 34 * (n - first), pal.accent) > 200,
                "{} queue {n}",
                self.name
            );
            if scroll {
                assert!(
                    self.badge_pixels(x, 103, pal.accent) < 10,
                    "{} stale badge at {x}",
                    self.name
                );
            }
        }
        let [a, b] = orders.map(|n| n - first);
        let [left, right] = xs;
        let order_distance = |x, row| self.glyph_distance(x, y, 973, 397 + 34 * row);
        assert!(
            order_distance(left, a) < order_distance(left, b)
                && order_distance(right, b) < order_distance(right, a),
            "{} card order differs from queue {orders:?}",
            self.name
        );
        self.fill(29, 48, pal.accent);
        self.fill(44, 38, pal.accent);
        self.fill(170, 44, pal.hud_bg_solid);
        self.fill(
            if tall || stage { 1132 } else { 1062 },
            44,
            pal.hud_bg_solid,
        );
        if stage {
            self.fill(1143, 606, pal.accent_soft);
        }
        self.fill(942, 98, pal.rail_bg);
        self.fill(963, 91, pal.rail_bg);
        self.fill(1102, 332, pal.hud_bg_solid);
        self.fill(1146, body_height - 42, pal.primary);
        assert!(
            self.contrast(1152, body_height - 52, 108, 20, pal.primary) > 50,
            "{} confirm label",
            self.name
        );
        let layout_x = if tall {
            1180
        } else if linked {
            1110
        } else {
            970
        };
        self.fill(layout_x, 297, pal.hud_bg_solid);
        self.fill(if linked { 970 } else { 1110 }, 297, pal.rail_bg);
        if tall {
            return;
        }
        for x in [200, 501] {
            self.fill(x, 257, pal.accent_soft);
        }
        for (x, y) in [(969, 151), (1010, 147), (1202, 262)] {
            self.scene(x, y);
        }
        if linked {
            self.fill(1102, 206, pal.hud_bg_solid);
        } else {
            self.scene(1102, 206);
        }
        if linked {
            self.fill(1144, 206, pal.hud_bg_solid);
            self.scene(1144, 163);
            self.fill(1213, 360, pal.accent);
            self.fill(1232, 360, pal.hud_bg_solid);
        } else {
            self.fill(1216, 360, pal.hud_bg_solid);
            self.fill(1232, 360, pal.border_strong);
        }
    }

    #[cfg(precompiled_logo)]
    fn scene(&self, x: i32, y: i32) {
        const SCENE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/scene.bgra"));
        assert_eq!(u32::from_le_bytes(SCENE[..4].try_into().unwrap()), 560);
        assert_eq!(u32::from_le_bytes(SCENE[4..8].try_into().unwrap()), 300);
        let u = (x - 962) * 2 + 1;
        let v = (y - 142) * 2 + (300 - 2 * 128) / 2 + 1;
        let i = 8 + (u + v * 560) as usize * 4;
        let bgra = u32::from_le_bytes(SCENE[i..i + 4].try_into().unwrap());
        self.fill(x, y, Rgba::from_hex(bgra, 1.));
    }

    #[cfg(not(precompiled_logo))]
    fn scene(&self, x: i32, y: i32) {
        use paneset_win_ui::panels::{
            color,
            paneset_tokens::{dark, light},
        };
        self.fill(
            x,
            y,
            color(self.pal.mode, light::PREVIEW_CLOUD, dark::PREVIEW_CLOUD),
        );
    }

    fn keycaps(&self, right: i32, y: i32, expected: usize) {
        self.keycaps_on(right, y, expected, self.pal.kbd_bg);
    }

    fn keycaps_on(&self, right: i32, y: i32, expected: usize, background: Rgba) {
        let bg = rgb(background);
        let mut count = 0;
        let mut run = 0;
        for x in (right - 265..right).rev() {
            if difference(self.pixel(x, y - 9), bg) < 4 {
                run += 1;
                continue;
            }
            if run >= 14 {
                let ink = (y - 8..y + 8)
                    .map(|row| {
                        (x + 1..=x + run)
                            .filter(|&u| difference(self.pixel(u, row), bg) > 200)
                            .count()
                    })
                    .sum::<usize>();
                assert!(ink > 5, "{} empty keycap ({x},{y})", self.name);
                count += 1;
            }
            run = 0;
        }
        assert_eq!(count, expected, "{} keycaps y={y}", self.name);
    }

    fn default_shortcuts(&self, right: i32, y: i32, stride: i32) {
        for row in 0..5 {
            self.keycaps(right, y + row * stride, 3);
        }
        let compare = |x, row| self.glyph_distance(x, y, x, y + row * stride);
        let digit = right - 11;
        let modifier = right - 43;
        assert!(
            compare(digit, 3) < compare(digit, 2) && compare(modifier, 2) < compare(modifier, 3),
            "{} Ctrl+Shift+2, Ctrl+Shift+1, Ctrl+Alt+2",
            self.name
        );
    }

    fn brand(&self, y: i32) {
        self.fill(25, y + 4, self.pal.accent);
        self.fill(38, y - 5, self.pal.accent);
        self.fill(138, y - 9, self.pal.accent_soft);
        assert!(
            self.contrast(125, y - 8, 38, 16, self.pal.accent_soft) > 30,
            "{} preview label",
            self.name
        );
    }

    fn settings(&self, tab: usize) {
        let pal = &self.pal;
        assert_eq!((self.width, self.height), (880, 660));
        let y = [97, 143, 189, 235, 281, 619][tab];
        self.fill(205, 140, paneset_win_ui::panels::settings_canvas(pal));
        self.fill(155, y, pal.hud_bg_solid);
        self.fill(22, y, pal.accent);
        let letters = self.contrast(48, y - 10, 90, 20, pal.hud_bg_solid);
        assert!(letters > 50, "{} navigation {letters}", self.name);
        self.brand(33);
        if let Some(&y) = [210, 436, 264, 228, 248].get(tab) {
            self.fill(537, y, pal.hud_bg_solid);
        }
        match tab {
            1 => {
                for y in [140, 192, 244, 296, 348] {
                    self.fill(807, y, pal.accent);
                    self.fill(826, y, pal.hud_bg_solid);
                    assert!(
                        difference(self.pixel(807, y), self.pixel(826, y)) > 360,
                        "{} switch at {y}",
                        self.name
                    );
                }
                self.default_shortcuts(758, 140, 52);
                self.modifiers(246, 72, 500, false);
            }
            2 => {
                self.fill(519, 135, pal.elevated);
                self.fill(681, 199, pal.elevated);
                self.modifiers(600, 63, 371, false);
            }
            3 => {
                self.fill(810, 181, pal.hud_bg_solid);
                self.fill(826, 181, pal.border_strong);
            }
            4 => {
                self.fill(250, 195, pal.accent_soft);
                self.fill(420, 218, pal.accent_soft);
                for (x, mode) in [
                    (260, ThemeMode::Light),
                    (380, ThemeMode::Dark),
                    (485, ThemeMode::Light),
                    (708, ThemeMode::Dark),
                ] {
                    self.fill(x, 128, Palette::for_mode(mode).rail_bg);
                }
                assert!(
                    difference(self.pixel(485, 128), self.pixel(708, 128)) > 540,
                    "{} theme separation",
                    self.name
                );
            }
            _ => {}
        }
    }

    fn modifiers(&self, x: i32, stride: i32, y: i32, edited: bool) {
        for (idx, on) in [true, edited, !edited, false].into_iter().enumerate() {
            self.fill(
                x + stride * idx as i32,
                y,
                if on {
                    self.pal.accent_soft
                } else {
                    self.pal.hud_bg_solid
                },
            );
        }
    }
}

thread_local! {
    static MISMATCHES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn record(name: &str, pixels: &[u8], width: i32, height: i32) {
    if std::panic::catch_unwind(|| check(name, pixels, width, height)).is_err() {
        MISMATCHES.with_borrow_mut(|frames| frames.push(name.to_owned()));
    }
}

pub(super) fn finish() {
    let frames = MISMATCHES.take();
    assert!(frames.is_empty(), "原生视觉不一致的画面 {frames:?}");
}

fn check(name: &str, pixels: &[u8], width: i32, height: i32) {
    let (surface, theme) = name.rsplit_once('_').unwrap();
    let pal = Palette::for_mode(match theme {
        "dark" => ThemeMode::Dark,
        "light" => ThemeMode::Light,
        _ => panic!("{name}"),
    });
    let frame = Frame {
        name,
        pixels,
        width,
        height,
        pal,
    };
    match surface {
        s if s.starts_with("hud") => frame.hud(s),
        s if s.starts_with("settings") => frame.settings(s[8..].parse().unwrap()),
        "key_long" => frame.keycaps(758, 348, 5),
        "key_modifier" => frame.modifiers(246, 72, 500, true),
        "key_record" => frame.fill(655, 140, pal.accent_soft),
        "modifier" => frame.modifiers(600, 63, 371, true),
        "tray" | "tray_long" | "history" | "tray_conflict" => {
            assert_eq!(width, 368);
            frame.brand(29);
            if surface == "tray_conflict" {
                frame.fill(33, 83, pal.amber_soft);
                frame.fill(27, 140, pal.accent_soft);
                frame.keycaps_on(338, 154, 3, pal.kbd_bg.mix(pal.ink_primary, 0.035));
            } else if surface == "tray_long" {
                frame.keycaps(338, 89, 3);
                frame.keycaps(338, height - 190, 5);
            } else {
                frame.default_shortcuts(338, 89, 42);
            }
        }
        "toast" | "toast_long" => {
            assert_eq!(height, 54);
            frame.keycaps(width - 56, 27, if surface == "toast" { 3 } else { 5 });
        }
        "restored" => assert_eq!((width, height), (340, 54)),
        "drop" => {
            assert_eq!((width, height), (1280, 720));
            for i in 0..6 {
                frame.fill(
                    375 + i * 92,
                    41,
                    if i == 1 {
                        pal.primary
                    } else {
                        pal.hud_bg_solid
                    },
                );
            }
            assert!(
                frame.contrast(464, 47, 76, 16, pal.primary) > 30,
                "{name} active layout caption"
            );
            for x in [839, 840] {
                frame.fill(x, 360, pal.accent);
            }
            assert!(
                difference(frame.pixel(841, 360), rgb(pal.accent)) > 60,
                "{name} 投放框超出边界"
            );
            frame.fill(360, 360, pal.hud_bg_solid);
            frame.fill(1035, 360, pal.hud_bg_solid);
            assert!(
                frame.contrast(490, 679, 300, 18, pal.hud_bg_solid) > 100,
                "{name} drag hint"
            );
        }
        "group" => {
            let x = width * 161 / 252;
            frame.fill(x, height / 2, pal.hud_bg_solid);
            frame.fill(width / 4, height / 2, pal.hud_bg_solid);
            frame.fill(width * 208 / 252, height / 2, pal.hud_bg_solid);
        }
        _ => {}
    }
}

fn activate(tray: &TrayPopover, command: usize) {
    keyboard::press(tray.hwnd(), 0, VK_RETURN);
    assert!(!tray.is_visible());
    let mut msg = MSG::default();
    assert!(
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
    );
    assert_eq!(msg.wParam.0, command);
}

pub(super) fn manual_selection(tray: &TrayPopover, suffix: &str) {
    let mut state = TrayPopoverState::default();
    let slot = HotkeySlot::SelectScreen;
    state.hotkey_conflicts.push(HotkeyConflict {
        action_label: slot.label().into(),
        shortcut: state.hotkeys.binding(slot).display_label(),
        reason: "已被其他程序占用".into(),
    });
    tray.show(state, Some(POINT { x: 1000, y: 100 }));
    pump(50);
    keyboard::press(tray.hwnd(), 0, VK_HOME);
    capture(tray.hwnd(), &format!("tray_conflict_{suffix}"));
    keyboard::press(tray.hwnd(), 0, VK_HOME);
    activate(tray, PopoverCommand::SelectScreen as usize);
}

pub(super) fn restore_last(tray: &TrayPopover, steps: usize) {
    keyboard::press(tray.hwnd(), 0, VK_END);
    for _ in 0..3 {
        keyboard::press(tray.hwnd(), 0, VK_UP);
    }
    activate(
        tray,
        PopoverCommand::RestoreSnapshotBase as usize + steps - 1,
    );
}

pub(super) fn check_group_hits(bar: HWND, queue: &RefCell<VecDeque<LiveGroupAction>>) -> LPARAM {
    let mut r = RECT::default();
    unsafe {
        GetWindowRect(bar, &mut r).unwrap();
    }
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(bar) } as i32;
    let scale = |dip: i32| (dip * dpi + 48) / 96;
    assert_eq!(r.bottom - r.top, scale(48));
    assert_eq!(r.right - r.left, scale(252));
    let hit = |x, y| {
        let point =
            LPARAM(((r.left + scale(x)) as u16 as isize) | (((r.top + scale(y)) as isize) << 16));
        unsafe { SendMessageW(bar, WM_NCHITTEST, None, Some(point)) }.0
    };
    for x in [12, 42, 161, 188, 228] {
        assert_eq!(hit(x, 24), HTCLIENT as isize, "group hit {x}");
    }
    assert_eq!(hit(161, 3), HTTRANSPARENT as isize);
    let point = |x| LPARAM(scale(x) as isize | ((scale(24) as isize) << 16));
    let press_release = |from, to| unsafe {
        SendMessageW(bar, WM_LBUTTONDOWN, None, Some(point(from)));
        SendMessageW(bar, WM_LBUTTONUP, None, Some(point(to)));
    };
    press_release(42, 42);
    press_release(188, 228);
    assert!(queue.borrow().is_empty());
    press_release(188, 188);
    assert!(matches!(
        queue.borrow_mut().pop_front(),
        Some(LiveGroupAction::Swap)
    ));
    press_release(228, 228);
    assert!(matches!(
        queue.borrow_mut().pop_front(),
        Some(LiveGroupAction::Dissolve { restore: true })
    ));
    assert!(queue.borrow().is_empty());
    point(12)
}

pub(super) fn check_toast(toast: &UndoToast, undo: bool) {
    use paneset_win_ui::undo_toast::WM_APP_TOAST_UNDO;
    let mut rect = RECT::default();
    unsafe {
        GetClientRect(toast.hwnd(), &mut rect).unwrap();
    }
    click(toast.hwnd(), rect.right as isize - 70, 27);
    if !undo {
        assert!(toast.is_visible());
        click(toast.hwnd(), rect.right as isize - 25, 27);
    }
    assert!(!toast.is_visible());
    let mut msg = MSG::default();
    assert_eq!(
        unsafe {
            PeekMessageW(
                &mut msg,
                None,
                WM_APP_TOAST_UNDO,
                WM_APP_TOAST_UNDO,
                PM_REMOVE,
            )
        }
        .as_bool(),
        undo
    );
}
