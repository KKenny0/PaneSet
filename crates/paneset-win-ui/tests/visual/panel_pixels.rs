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

struct OrderSample {
    frame: String,
    theme: ThemeMode,
    number: usize,
    glyph: [[u16; 17]; 15],
}

impl OrderSample {
    fn distance(&self, other: &Self) -> u32 {
        (0..=2)
            .map(|dx| {
                self.glyph
                    .iter()
                    .zip(&other.glyph)
                    .map(|(a, b)| {
                        a[dx..dx + 15]
                            .iter()
                            .zip(&b[1..16])
                            .map(|(x, y)| u32::from(x.abs_diff(*y)))
                            .sum::<u32>()
                    })
                    .sum()
            })
            .min()
            .unwrap()
    }
}

impl Frame<'_> {
    fn order_sample(&self, x: i32, y: i32, number: usize) -> OrderSample {
        let bg = rgb(self.pal.primary);
        OrderSample {
            frame: self.name.into(),
            theme: self.pal.mode,
            number,
            glyph: std::array::from_fn(|row| {
                std::array::from_fn(|col| {
                    difference(self.pixel(x + col as i32 - 8, y + row as i32 - 7), bg) as u16
                })
            }),
        }
    }

    fn card_order(&self, x: i32, y: i32, number: usize) {
        self.badge(x, y, self.pal.primary, 5);
        CARD_ORDERS.with_borrow_mut(|items| items.push(self.order_sample(x, y, number)));
    }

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

    fn badge(&self, x: i32, y: i32, color: Rgba, min_ink: usize) {
        let count = self.badge_pixels(x, y, color);
        assert!(count > 200, "{} badge ({x},{y}) {count}", self.name);
        assert!(
            self.contrast(x - 7, y - 7, 14, 14, color) > min_ink,
            "{} blank glyph at {x},{y}",
            self.name
        );
    }

    fn confirm(&self, x: i32, y: i32) {
        self.fill(x + 7, y, self.pal.primary);
        assert!(
            self.contrast(x + 9, y - 10, 108, 20, self.pal.primary) > 50,
            "{} confirm label",
            self.name
        );
    }

    fn toggle(&self, x: i32, y: i32, linked: bool) {
        let pal = &self.pal;
        self.fill(x + if linked { 8 } else { -8 }, y, pal.hud_bg_solid);
        self.fill(
            x + if linked { -8 } else { 8 },
            y,
            if linked {
                pal.accent
            } else {
                pal.border_strong
            },
        );
    }

    fn compact(&self, surface: &str) {
        let pal = &self.pal;
        let (focus, key, order, preview, layout, y) = match (self.width, self.height) {
            (608, 304) => (13, 32, [278, 576], [21, 70], 287, 198),
            (736, 348) => (255, 276, [221, 463], [21, 76], 342, 242),
            _ => panic!("{}", self.name),
        };
        assert_eq!(surface, format!("hud_compact_{}", self.width));
        self.fill(
            focus - if focus == 13 { 4 } else { 5 },
            100,
            pal.accent_ring,
        );
        self.fill(focus + 60, 45, pal.accent_ring);
        self.fill(focus, 100, pal.ink_primary);
        self.fill(
            layout - 9,
            y - if self.width == 608 { 14 } else { 21 },
            pal.rail_bg,
        );
        let numbers = if self.width == 608 { [2, 1] } else { [1, 2] };
        for (x, n) in order.into_iter().zip(numbers) {
            self.card_order(x, 68, n);
        }
        for x in preview {
            self.fill(x + 13, y - 10, pal.inset);
            assert!(
                self.contrast(x - 5, y - 17, 11, 14, pal.inset) > 5,
                "{} preview {x}",
                self.name
            );
        }
        let hint_y = self.height - 61;
        self.badge(key, 68, pal.kbd_bg, 10);
        self.badge(24, hint_y, pal.kbd_bg, 10);
        let mark = |x, y| difference(self.pixel(x, y), rgb(pal.kbd_bg)) > 300;
        let mut ink = 0;
        let mut differences = [0usize; 4];
        for dy in -7..=7 {
            for dx in -7..=7 {
                let card = mark(key + dx, 68 + dy);
                ink += usize::from(card);
                for (i, mismatch) in differences.iter_mut().enumerate() {
                    *mismatch += usize::from(card != mark(24 + i as i32 + dx, hint_y + dy));
                }
            }
        }
        assert!(
            ink > 10 && differences.into_iter().any(|d| d * 2 < ink),
            "{} key mismatch {differences:?}/{ink}",
            self.name
        );
    }

    fn hud(&self, surface: &str) {
        let pal = &self.pal;
        let scroll = surface.ends_with("_scroll");
        let ten = surface.ends_with("_ten");
        let tall = scroll || ten;
        let linked = surface.ends_with("_linked");
        let stage = surface == "hud_stage";
        let side = surface.starts_with("hud_sidebar");
        let (width, height) = if tall { (1294, 800) } else { (953, 686) };
        assert_eq!(
            (self.width, self.height),
            (width, height + if stage { 40 } else { 0 }),
            "{}",
            self.name
        );
        let (keys, orders) = match (side, tall) {
            (true, true) => (&[57, 354, 646][..], [300, 594]),
            (true, false) => (&[41, 261, 477][..], [207, 425]),
            (false, true) => (&[57, 364, 667, 972][..], [310, 615]),
            (false, false) => (&[57, 356, 651][..], [302, 599]),
        };
        let y = match (scroll, side) {
            (true, true) => 205,
            (true, false) => 175,
            _ => 103,
        };
        for &x in keys {
            self.badge(x, y, pal.kbd_bg, 8);
        }
        let expected = match surface {
            "hud" | "hud_moved" | "hud_stage" => [1, 2],
            "hud_reordered" | "hud_linked" | "hud_sidebar" | "hud_sidebar_linked" => [2, 1],
            "hud_scroll" => [5, 6],
            "hud_sidebar_scroll" => [4, 5],
            "hud_ten" | "hud_sidebar_ten" => [10, 9],
            _ => panic!("unknown HUD capture {surface}"),
        };
        for (x, n) in orders.into_iter().zip(expected) {
            self.card_order(x, y, n);
            if scroll {
                assert!(
                    [97, 109].into_iter().all(|v| {
                        (x - 5..x + 5).all(|u| difference(self.pixel(u, v), rgb(pal.primary)) > 60)
                    }),
                    "{} stale badge",
                    self.name
                );
            }
        }
        let left = if side && !tall { 22 } else { 38 };
        self.fill(left + 5, 54, pal.accent);
        self.fill(left + 19, 42, pal.accent);
        self.fill(left, y + 43, pal.ink_primary);
        self.fill(keys[1] - 21, y + 43, pal.ink_primary);
        let focus_x = if scroll && side { 328 } else { left - 4 };
        self.fill(focus_x, y + 43, pal.accent_ring);
        if stage {
            self.fill(811, 706, pal.accent_soft);
        }
        if side {
            let (qx, qy) = if tall { (987, 317) } else { (705, 269) };
            let row = |n| qy + 34 * (n - 1);
            let count = if ten {
                10
            } else if scroll {
                6
            } else {
                2
            };
            for n in 1..=count {
                self.badge(qx, row(n), pal.primary, 5);
                if ten {
                    QUEUE_ORDERS.with_borrow_mut(|items| {
                        items.push(self.order_sample(qx, row(n), n as usize))
                    });
                }
                assert!(
                    self.contrast(qx + 19, row(n) - 8, 110, 16, pal.hud_bg_solid) > 10,
                    "{} row {n}",
                    self.name
                );
            }
            let [a, b] = expected;
            let [l, r] = orders;
            let distance = |x, n| self.glyph_distance(x, y, qx, row(n as i32));
            assert!(
                distance(l, a) < distance(l, b) && distance(r, b) < distance(r, a),
                "{} order {expected:?}",
                self.name
            );
            self.confirm(width - left - 132, height - 34);
            self.fill(qx - 27, 100, pal.rail_bg);
            self.fill(qx + 10, qy + 74 + 34 * (count - 2), pal.hud_bg_solid);
            if tall {
                self.toggle(1246, 280, false);
                self.fill(1200, 213, pal.rail_bg);
                return;
            }
            self.toggle(913, 238, linked);
            self.fill(if linked { 820 } else { 700 }, 180, pal.rail_bg);
            self.fill(if linked { 700 } else { 820 }, 180, pal.hud_bg_solid);
            for (x, y) in [(700, 61), (728, 58), (923, 153)] {
                self.scene(x, y);
            }
            self.fill(733, 100, pal.hud_bg_solid);
            self.fill(890, 100, pal.hud_bg_solid);
            if linked {
                self.fill(812, 108, pal.hud_bg_solid);
                self.fill(848, 108, pal.hud_bg_solid);
                self.scene(848, 74);
            } else {
                self.scene(812, 108);
            }
            return;
        }
        let tray_y = height - 108;
        self.confirm(width - 164, tray_y);
        self.toggle(width - 194, tray_y, linked);
        self.fill(25, 140, pal.footer_bg);
        self.fill(width - 66, 48, pal.inset);
        self.fill(201, 40, pal.hud_bg_solid);
        self.fill(20, tray_y - 46, pal.rail_bg);
        self.fill(130, tray_y - 46, pal.footer_bg);
        self.fill(20, tray_y + 46, pal.rail_bg);
        self.fill(130, tray_y + 46, pal.footer_bg);
        let active = if tall {
            725
        } else if linked {
            502
        } else {
            398
        };
        self.fill(active, tray_y - 24, pal.rail_bg);
        self.fill(if tall { 569 } else { 450 }, tray_y - 24, pal.footer_bg);
        assert!(
            self.contrast(160, tray_y - 22, 74, 20, pal.footer_bg) > 40,
            "{} selection",
            self.name
        );
        assert!(
            self.contrast(266, tray_y - 10, 20, 20, pal.footer_bg) > 8,
            "{} swap",
            self.name
        );
        if tall {
            let (cols, rows, count) = if ten { (4, 3, 10) } else { (3, 2, 6) };
            for i in 0..count {
                let x = 37 + (2 * (i % cols) + 1) * 116 / (2 * cols);
                let y = 665 + (2 * (i / cols) + 1) * 54 / (2 * rows);
                self.fill(x - 10, y, pal.inset);
                assert!(
                    self.contrast(x - 7, y - 6, 14, 13, pal.inset) > 5,
                    "{} preview {}",
                    self.name,
                    i + 1
                );
            }
        } else {
            for x in [46, if linked { 123 } else { 104 }] {
                self.fill(x + 10, 561, pal.inset);
                assert!(
                    self.contrast(x - 5, 555, 11, 14, pal.inset) > 5,
                    "{} preview {x}",
                    self.name
                );
            }
            self.fill(95, 570, if linked { pal.inset } else { pal.footer_bg });
            self.badge(49, 652, pal.kbd_bg, 8);
            assert!(
                self.glyph_distance(49, 652, 651, 103) < self.glyph_distance(49, 652, 57, 103),
                "{} hint",
                self.name
            );
        }
    }

    #[cfg(precompiled_logo)]
    fn scene(&self, x: i32, y: i32) {
        const SCENE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/scene.bgra"));
        assert_eq!(u32::from_le_bytes(SCENE[..4].try_into().unwrap()), 560);
        assert_eq!(u32::from_le_bytes(SCENE[4..8].try_into().unwrap()), 300);
        let zoom = 237. / 560.;
        let u = ((x as f32 + 0.5 - 694.) / zoom) as i32;
        let v = (150. + (y as f32 + 0.5 - 108.) / zoom) as i32;
        let i = 8 + (u + v * 560) as usize * 4;
        let bgra = u32::from_le_bytes(SCENE[i..i + 4].try_into().unwrap());
        self.fill(x, y, Rgba::from_hex(bgra, 1.));
    }

    #[cfg(not(precompiled_logo))]
    fn scene(&self, x: i32, y: i32) {
        use paneset_win_ui::panels::{
            color,
            paneset_tokens::{dark, light, paper},
        };
        self.fill(
            x,
            y,
            color(
                self.pal.mode,
                light::PREVIEW_CLOUD,
                dark::PREVIEW_CLOUD,
                paper::PREVIEW_CLOUD,
            ),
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

    fn default_shortcuts(&self, right: i32, y: i32, stride: i32, bg: Rgba) {
        for row in 0..5 {
            self.keycaps_on(right, y + row * stride, 3, bg);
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
        for (x, y) in [(205, 140), (62, 415), (500, 88)] {
            self.fill(x, y, pal.hud_bg_solid);
        }
        self.fill(5, 300, pal.rail_bg);
        self.fill(155, y, pal.accent_softer);
        let letters = self.contrast(61, y - 10, 92, 20, pal.accent_softer);
        assert!(letters > 50, "{} navigation {letters}", self.name);
        self.fill(39, 42, pal.accent);
        self.fill(48, 34, pal.accent);
        assert!(
            self.contrast(65, 30, 70, 20, pal.hud_bg_solid) > 55,
            "{} name",
            self.name
        );
        match tab {
            1 => {
                self.fill(21, 436, pal.rail_bg);
                self.fill(858, 436, pal.rail_bg);
                self.fill(500, 436, pal.hud_bg_solid);
                self.fill(806, 468, pal.accent);
                self.fill(826, 468, pal.hud_bg_solid);
                self.default_shortcuts(836, 138, 48, pal.accent_softer);
                self.modifiers(246, 66, 522, false);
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
        for (idx, on) in [edited, true, false, false].into_iter().enumerate() {
            self.fill(
                x + stride * idx as i32,
                y,
                if on {
                    self.pal.ink_primary
                } else {
                    self.pal.accent_softer
                },
            );
        }
    }
}

thread_local! {
    static CARD_ORDERS: RefCell<Vec<OrderSample>> = const { RefCell::new(Vec::new()) };
    static QUEUE_ORDERS: RefCell<Vec<OrderSample>> = const { RefCell::new(Vec::new()) };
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
    let references = QUEUE_ORDERS.take();
    let cards = CARD_ORDERS.take();
    if std::env::var_os("PANESET_CAPTURE_DIR").is_some()
        || std::env::var_os("PANESET_HUD_FRAMES").is_some()
    {
        assert!(cards.len() >= 52);
        assert!(references.len() >= 20);
    }
    for card in cards {
        let matching = references.iter().filter(|r| r.theme == card.theme);
        let expected = matching
            .clone()
            .filter(|r| r.number == card.number)
            .map(|r| card.distance(r))
            .min()
            .unwrap();
        let wrong = matching
            .filter(|r| r.number != card.number)
            .map(|r| card.distance(r))
            .min()
            .unwrap();
        assert!(
            expected < wrong,
            "{} 卡片编号与排序列表不一致，预期 {}，距离 {expected}/{wrong}",
            card.frame,
            card.number
        );
    }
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
        s if s.starts_with("hud_compact_") => frame.compact(s),
        s if s.starts_with("hud") => frame.hud(s),
        s if s.starts_with("settings") => frame.settings(s[8..].parse().unwrap()),
        "key_long" => frame.keycaps_on(836, 330, 5, pal.accent_softer),
        "key_modifier" => frame.modifiers(246, 66, 522, true),
        "key_record" => frame.fill(400, 140, pal.accent_softer),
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
                frame.default_shortcuts(338, 89, 42, pal.kbd_bg);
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
                frame.contrast(490, 90, 300, 22, pal.hud_bg_solid) > 100,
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
