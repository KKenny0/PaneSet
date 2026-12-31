use paneset_win_ui::theme;
#[cfg(windows)]
use paneset_win_ui::{d2d, motion};
use theme::{BackdropKind, MAX_TRANSPARENCY, ThemeMode};

pub mod tokens {
    include!("../../../designs/paneset-system/project/native/tokens.rs");
}

pub mod design {
    include!("../../../designs/paneset-system/project/native/windows.rs");
}

#[test]
fn both_palettes_preserve_rgba_order_and_semantic_roles() {
    for (index, mode) in [ThemeMode::Light, ThemeMode::Dark].into_iter().enumerate() {
        let p = design::palette(mode, None, BackdropKind::SolidFallback);
        assert_eq!(p.mode, mode);
        for (value, pair) in [
            (p.hud_bg_solid, tokens::CANVAS),
            (p.shell_shadow, tokens::PRINT_FAINT),
            (p.ink_primary, tokens::INK),
            (p.accent_ring, tokens::FOCUS),
            (p.primary, tokens::BUTTON_MAIN),
            (p.crimson, tokens::STATUS_ERROR),
            (p.amber, tokens::STATUS_WARN),
        ] {
            assert_eq!(value.to_abgr_u32(), pair[index].swap_bytes());
        }
        #[cfg(feature = "panels-preview")]
        {
            use paneset_win_ui::panels::paneset_tokens::{dark, light};
            let active = theme::Palette::for_mode(mode);
            for (actual, values) in [
                (active.hud_bg_solid, [light::SURFACE, dark::SURFACE]),
                (active.ink_primary, [light::FG, dark::FG]),
                (active.rail_bg, [light::WORKSPACE, dark::WORKSPACE]),
                (active.primary, [light::ACTION, dark::ACTION]),
                (active.ink_inverse, [light::ON_ACTION, dark::ON_ACTION]),
                (active.accent, [light::ACCENT, dark::ACCENT]),
                (active.accent_soft, [light::SELECTED, dark::SELECTED]),
                (active.accent_ring, [light::FOCUS, dark::FOCUS]),
                (active.hud_bg_translucent, [light::GLASS, dark::GLASS]),
                (active.amber, [light::WARNING, dark::WARNING]),
                (active.crimson, [light::ALERT, dark::ALERT]),
            ] {
                assert_eq!(actual.to_abgr_u32(), values[index].swap_bytes());
            }
        }
        #[cfg(all(feature = "paper-ui", not(feature = "panels-preview")))]
        {
            let active = theme::Palette::for_mode(mode);
            assert_eq!(active.hud_bg_solid, p.hud_bg_solid);
            assert_eq!(active.ink_primary, p.ink_primary);
            assert_eq!(active.rail_bg, p.rail_bg);
            assert_eq!(active.primary, p.primary);
            assert_eq!(active.ink_inverse, p.ink_inverse);
        }
        assert_ne!(p.crimson, p.amber);
        assert_ne!(p.ink_primary, p.hud_bg_solid);
        assert_eq!(tokens::BADGE_A[index], tokens::PREVIEW_A[index]);
        assert_eq!(tokens::BADGE_B[index], tokens::PREVIEW_B[index]);
        assert_ne!(tokens::BADGE_A[index], tokens::BADGE_B[index]);
    }
}

#[test]
fn user_transparency_never_changes_text_or_overrides_solid_mode() {
    for mode in [ThemeMode::Dark, ThemeMode::Light] {
        let solid = design::palette(mode, None, BackdropKind::SolidFallback);
        for backdrop in [
            BackdropKind::SolidFallback,
            BackdropKind::Win10DComp,
            BackdropKind::Win11MicaAlt,
            BackdropKind::Win11Acrylic,
        ] {
            for percent in (0..=MAX_TRANSPARENCY).chain([u8::MAX]) {
                let p = design::palette(mode, Some(percent), backdrop);
                let expected = if backdrop == BackdropKind::SolidFallback {
                    0
                } else {
                    percent.min(MAX_TRANSPARENCY)
                };
                assert_eq!(p.transparency_percent(backdrop), expected);
                assert_eq!(p.ink_primary, solid.ink_primary);
                assert_eq!(p.kbd_ink, solid.kbd_ink);
                assert_eq!(p.hud_fill(BackdropKind::SolidFallback), solid.hud_bg_solid);
            }
        }
    }
}

#[cfg(windows)]
#[test]
fn directwrite_and_motion_use_shared_roles() {
    use d2d::TextStyle;
    use motion::Track;
    assert_eq!(design::typography(TextStyle::Body), tokens::TEXT_BODY);
    assert_eq!(design::typography(TextStyle::Brand), tokens::TEXT_WORDMARK);
    assert_eq!(design::typography(TextStyle::Mono), tokens::TEXT_KEY);
    for (track, ms) in [
        (Track::Hover, tokens::TIME_FEEDBACK_MS),
        (Track::Toggle(3), tokens::TIME_CHANGE_MS),
        (Track::Preview(17), tokens::TIME_LAYOUT_MS),
    ] {
        assert_eq!(design::duration_ms(track, false), ms);
        assert_eq!(design::duration_ms(track, true), 0);
    }
}

#[cfg(all(windows, feature = "paper-ui"))]
#[test]
fn directwrite_keeps_1080_key_combinations_intact_in_four_controls() {
    use paneset_win_ui::{
        d2d::{
            GraphicsContext, TextStyle,
            typography::{self, Line},
        },
        settings::HotkeyCombo,
    };
    let ctx = GraphicsContext::warp().unwrap();
    for status in ["注册失败", "已禁用"] {
        let style = TextStyle::shortcut(status);
        assert_eq!(style, TextStyle::Caption);
        let line = Line::new(&ctx, status, style, 24.).unwrap();
        assert!(line.fits(typography::key_width(&ctx, status)).unwrap());
    }
    let keycodes = [
        0x20, 9, 13, 8, 0x2D, 0x2E, 0x24, 0x23, 0x21, 0x22, 0x25, 0x26, 0x27, 0x28, 0xBC, 0xBE,
        0xBF, 0xBA, 0xBB, 0xBD, 0xDB, 0xDD, 0xDC, 0xC0,
    ]
    .into_iter()
    .chain(0x30..=0x39)
    .chain(0x41..=0x5A)
    .chain(0x70..=0x7B);
    let mut checked = 0;
    let mut wrapped = 0;
    let mut short = 0;
    let mut max_width = [0.0_f32; 4];
    for vk in keycodes {
        for mods in 1..=15 {
            let label = HotkeyCombo::new(mods, vk).format_label();
            assert_eq!(TextStyle::shortcut(&label), TextStyle::MonoSmall);
            let button = format!("撤销  {label}");
            let compact = typography::key_width(&ctx, &label);
            let footer_area = 683. - 36. - 320. - 14.;
            let summary = typography::short_action(
                &ctx,
                footer_area - compact - 48.,
                "撤销上次排布",
                TextStyle::Small,
            );
            if summary == "撤销" {
                short += 1
            }
            let text = typography::width(&ctx, summary, TextStyle::Small);
            assert!(
                text + compact + 46. <= footer_area,
                "{label} in {footer_area}"
            );
            let tray = typography::width(&ctx, "撤销上次排布", TextStyle::BodyMedium);
            if compact + tray > 258. {
                wrapped += 1
            }
            assert!(compact < 258.);
            for (i, (text, style, w)) in [
                (
                    &label,
                    TextStyle::Mono,
                    typography::settings_width(&ctx, &label),
                ),
                (&label, TextStyle::MonoSmall, compact.max(48.)),
                (&label, TextStyle::MonoSmall, compact),
                (
                    &button,
                    TextStyle::Mono,
                    typography::toast_width(&ctx, &button),
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let line = Line::new(&ctx, text, style, 22.).unwrap();
                assert!(line.fits(w).unwrap(), "{i}/{label} clipped at {w}");
                max_width[i] = max_width[i].max(w);
                checked += 1;
            }
        }
    }
    eprintln!(
        "{checked} key labels, {wrapped} wrapped menu items, {short} compact labels, max width {max_width:?}"
    );
    assert_eq!(checked, 4320);
    assert!(wrapped > 0);
}

#[cfg(all(windows, feature = "paper-ui"))]
#[test]
fn composition_tracks_the_utf16_position_inside_the_search_viewport() {
    use paneset_win_ui::{
        d2d::{
            GraphicsContext,
            typography::{Line, utf16_to_chars},
        },
        ime_input::SearchInputState,
    };
    let ctx = GraphicsContext::warp().unwrap();
    let mut input = SearchInputState::default();
    let query = "设计复核进度汇总表 · Window 27  ";
    for ch in query.chars() {
        assert!(input.on_char(ch));
    }
    let comp = "明🌊天 e\u{301} ni";
    for (index, offset) in comp
        .char_indices()
        .map(|(i, _)| i)
        .chain([comp.len()])
        .enumerate()
    {
        let utf16 = comp[..offset].encode_utf16().count();
        let cursor = utf16_to_chars(comp, utf16);
        assert_eq!(cursor, index);
        input.update_composition(comp.into(), cursor);
        let (line, position) = Line::search(&ctx, &input, 36.).unwrap();
        assert_eq!(position as usize, query.encode_utf16().count() + utf16);
        let (left, caret) = line.caret(position, 180.).unwrap();
        assert!(left > 0. && caret <= 176.);
        let (wide, natural) = line.caret(position, 800.).unwrap();
        assert_eq!(wide, 0.);
        assert!((natural - left - caret).abs() < 0.5);
        assert_eq!(input.committed(), query);
    }
}

#[cfg(all(windows, feature = "paper-ui"))]
#[test]
fn long_titles_preserve_versions_for_cards_and_queue_without_changing_the_original() {
    use paneset_win_ui::d2d::{GraphicsContext, TextStyle, titles::Titles, typography::Line};
    let ctx = GraphicsContext::warp().unwrap();
    let docs: Vec<_> = ["初稿", "修订稿", "校对稿"]
        .map(|revision| format!("华东区采购合同（2026 年度）· {revision}.docx"))
        .into_iter()
        .collect();
    let pairs = Titles::new(docs.iter().map(|s| ("Word", s.as_str())));
    for (style, span) in [
        (TextStyle::BodyMedium, 204.),
        (TextStyle::Caption, 183.),
        (TextStyle::Caption, 98.),
    ] {
        for (i, revision) in ["初稿", "修订稿", "校对稿"].iter().enumerate() {
            let label = pairs.label(&ctx, i, &docs[i], style, span);
            eprintln!("{span}: {label}");
            assert!(label.ends_with(&format!("{revision}.docx")), "{label}");
            assert!(!label.contains(['（', '）']), "{label}");
            assert!(
                Line::new(&ctx, &label, style, 22.)
                    .unwrap()
                    .fits(span)
                    .unwrap()
            );
        }
    }
    assert_eq!(docs[1], "华东区采购合同（2026 年度）· 修订稿.docx");
    assert_eq!(
        pairs
            .label(&ctx, 1, &docs[1], TextStyle::Caption, 880.)
            .as_ref(),
        docs[1]
    );
    let repeated = [&docs[1], &docs[1], &docs[1], &docs[0]];
    let index = Titles::new(repeated.iter().map(|s| ("Word", s.as_str())));
    for (i, text) in repeated.iter().take(3).enumerate() {
        let label = index.label(&ctx, i, text, TextStyle::Caption, 98.);
        assert!(label.ends_with("修订稿.docx"), "{label}");
        assert_eq!(index.label(&ctx, 0, text, TextStyle::Caption, 98.), label);
    }
    let corpus = (1..=105)
        .map(|n| format!("项目 e\u{301} 🏝️ 团队评审记录 · 第{n:03}版 · 草案附录及修订摘要.docx"))
        .collect::<Vec<_>>();
    let ids = Titles::new(corpus.iter().map(|s| ("Writer", s.as_str())));
    for (i, text) in corpus.iter().enumerate() {
        for (style, w) in [(TextStyle::Caption, 128.), (TextStyle::BodyMedium, 184.)] {
            let short = ids.label(&ctx, i, text, style, w);
            assert!(short.contains(&format!("{:03}", i + 1)), "{short}");
            assert!(!short.contains('\u{fffd}'));
            assert!(
                Line::new(&ctx, &short, style, 22.)
                    .unwrap()
                    .fits(w)
                    .unwrap(),
                "{w} {short}"
            );
        }
    }
}
