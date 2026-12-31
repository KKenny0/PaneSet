pub mod tokens {
    include!("../../../designs/paneset-system/project/native/tokens.rs");
}

pub mod windows {
    include!("../../../designs/paneset-system/project/native/windows.rs");
}

#[cfg(all(windows, not(feature = "panels-preview")))]
use crate::theme::{Rgba, ThemeMode};
#[cfg(windows)]
use crate::{
    d2d::{FramePainter, TextAlign, TextStyle},
    layout_box::DipRect,
    theme::Palette,
};

#[cfg(all(windows, not(feature = "panels-preview")))]
pub(crate) fn selected(
    p: &FramePainter<'_>,
    rect: DipRect,
    pal: &Palette,
    background: tokens::ThemePair,
) {
    p.fill_rounded_rect(
        rect,
        tokens::RADIUS_CONTROL,
        windows::rgba(background, pal.mode),
    );
    p.stroke_rounded_rect(
        rect,
        tokens::RADIUS_CONTROL,
        p.one_px(),
        windows::rgba(tokens::SELECTION_EDGE, pal.mode),
    );
}

#[cfg(all(windows, not(feature = "panels-preview")))]
pub(crate) fn position(value: usize, mode: ThemeMode, colors: [tokens::ThemePair; 2]) -> Rgba {
    windows::rgba(colors[value.saturating_sub(1) % 2], mode)
}

#[cfg(all(windows, not(feature = "panels-preview")))]
pub(crate) fn badge(p: &FramePainter<'_>, rect: DipRect, number: usize, mode: ThemeMode) {
    let radius = tokens::RADIUS_SMALL;
    let color = position(number, mode, [tokens::BADGE_A, tokens::BADGE_B]);
    let ink = windows::rgba(tokens::BADGE_INK, mode);
    p.fill_rounded_rect(rect, radius, color);
    p.stroke_rounded_rect(
        rect,
        radius,
        p.one_px(),
        windows::rgba(tokens::PRINT_FAINT, mode),
    );
    p.draw_text_tabular(
        &number.to_string(),
        rect,
        TextStyle::Badge,
        ink,
        TextAlign::Center,
        true,
    );
}

#[cfg(all(windows, not(feature = "panels-preview")))]
pub(crate) fn preview(
    p: &mut FramePainter<'_>,
    slot: DipRect,
    number: usize,
    pal: &Palette,
    id: u64,
    name: &str,
) {
    if slot.is_empty() {
        return;
    }
    let short = slot.w.min(slot.h);
    let radius = tokens::RADIUS_SMALL.min(short * 0.5);
    p.fill_rounded_rect(slot, radius, pal.hud_bg_solid);
    p.stroke_rounded_rect(slot, radius, p.one_px(), pal.divider);
    p.push_clip(slot);
    let marker = if number >= 100 {
        tokens::SIZE_28
    } else {
        tokens::SIZE_20
    };
    let show_label = slot.h >= tokens::SIZE_72 && slot.w >= tokens::SIZE_80;
    let show_marker = slot.w >= marker + tokens::SIZE_44 && slot.h >= tokens::SIZE_48;
    let icon_size = (short - tokens::SPACE_8).clamp(0., tokens::SIZE_28);
    if show_marker {
        let tag = slot
            .inset_all(tokens::SPACE_4)
            .split_left(marker, 0.)
            .0
            .split_top(tokens::SIZE_20, 0.)
            .0;
        badge(p, tag, number, pal.mode);
    }
    if icon_size >= tokens::SIZE_14 {
        let available = if show_marker && slot.w < tokens::SIZE_88 {
            slot.split_left(marker + tokens::SPACE_4, 0.).1
        } else {
            slot
        };
        let label = if show_label {
            tokens::TEXT_CAPTION.2 + tokens::SPACE_4
        } else {
            0.
        };
        let icon = DipRect::new(
            available.x + (available.w - icon_size) * 0.5,
            slot.y + (slot.h - icon_size - label) * 0.5,
            icon_size,
            icon_size,
        );
        p.app_icon(id, name, icon, pal);
        if show_label {
            let caption = DipRect::new(
                slot.x + tokens::SPACE_4,
                icon.bottom() + tokens::SPACE_4,
                slot.w - tokens::SPACE_8,
                tokens::TEXT_CAPTION.2,
            );
            p.draw_text(
                name,
                caption,
                TextStyle::Caption,
                pal.ink_primary,
                TextAlign::Center,
                true,
            );
        }
    }
    p.pop_clip();
}

#[cfg(all(windows, not(feature = "panels-preview")))]
pub(crate) fn theme_sample(p: &FramePainter<'_>, r: DipRect, index: usize, pal: &Palette) {
    let layer = |mode| {
        let paint = |color| windows::rgba(color, mode);
        p.fill_rounded_rect(r, tokens::RADIUS_CONTROL, paint(tokens::CANVAS));
        let (head, body) = r.split_top(tokens::SIZE_16, 0.);
        let bar = head.inset(tokens::SPACE_6, tokens::SPACE_5);
        let (logo, rest) = bar.split_left(tokens::SPACE_6, tokens::SPACE_4);
        p.fill_rounded_rect(logo, tokens::RADIUS_DISPLAY, paint(tokens::INK));
        p.fill_rounded_rect(
            rest.split_left(bar.w * 0.35, 0.).0,
            tokens::RADIUS_DISPLAY,
            paint(tokens::LINE),
        );
        p.fill_rect(
            DipRect::new(r.x, head.bottom(), r.w, p.one_px()),
            paint(tokens::LINE),
        );
        let (content, rail) = body.split_right(r.w / 3., 0.);
        let panels = content.inset_all(tokens::SPACE_6);
        for (n, accent) in [tokens::BADGE_A, tokens::BADGE_B].into_iter().enumerate() {
            let card = panels.grid_cell(2, tokens::SPACE_4, 0., panels.h, n);
            if card.is_empty() {
                continue;
            }
            p.fill_rounded_rect(card, tokens::RADIUS_KEY, paint(tokens::SURFACE));
            p.stroke_rounded_rect(card, tokens::RADIUS_KEY, p.one_px(), paint(tokens::TAB_INK));
            if card.h >= tokens::SIZE_16 && card.w >= tokens::SIZE_16 {
                let badge = card
                    .inset_all(tokens::SPACE_4)
                    .split_right(tokens::SPACE_8, 0.)
                    .1
                    .split_top(tokens::SPACE_8, 0.)
                    .0;
                p.fill_rounded_rect(badge, tokens::RADIUS_DISPLAY, paint(accent));
            }
        }
        let controls = rail.inset_all(tokens::SPACE_6);
        let (upper, action) = controls.split_bottom(tokens::SPACE_10, tokens::SPACE_4);
        p.fill_rounded_rect(action, tokens::RADIUS_DISPLAY, paint(tokens::BUTTON_MAIN));
        for i in 0..2 {
            let option = upper.grid_cell(1, 0., tokens::SPACE_4, tokens::SPACE_6, i);
            if option.bottom() <= upper.bottom() {
                p.fill_rounded_rect(option, tokens::RADIUS_DISPLAY, paint(tokens::LINE));
            }
        }
    };
    if index != 2 {
        layer(ThemeMode::Light);
    }
    if index != 1 {
        let clip = if index == 0 {
            r.split_right(r.w * 0.5, 0.).1
        } else {
            r
        };
        p.push_clip(clip);
        layer(ThemeMode::Dark);
        p.pop_clip();
    }
    p.stroke_rounded_rect(r, tokens::RADIUS_CONTROL, p.one_px(), pal.divider);
}

#[cfg(all(windows, not(feature = "panels-preview")))]
pub(crate) fn setting_lines(rect: DipRect) -> (DipRect, DipRect) {
    let height = tokens::TEXT_BODY.2 + tokens::SETTING_LINE_GAP + tokens::TEXT_CAPTION.2;
    if rect.h < height {
        return (rect, DipRect::default());
    }
    rect.inset(0., (rect.h - height) * 0.5)
        .split_top(tokens::TEXT_BODY.2, tokens::SETTING_LINE_GAP)
}

#[cfg(windows)]
pub(crate) fn empty(
    p: &FramePainter<'_>,
    rect: DipRect,
    pal: &Palette,
    state: &crate::state::Surface1State,
    hit_map: &mut crate::state::HitMap,
) {
    use crate::state::{HitTarget, WindowScope};
    let (title, description, control) = if !state.search.is_empty() {
        (
            "没有找到匹配的窗口",
            "试试更短的窗口标题或应用名。",
            Some(("清空搜索", HitTarget::SearchClear)),
        )
    } else if state.scope == WindowScope::TargetScreen {
        (
            "目标屏幕上没有可排布的窗口",
            "可以从其他屏幕选择窗口。",
            Some(("显示全部屏幕", HitTarget::Scope(WindowScope::AllScreens))),
        )
    } else {
        (
            "暂无可排布的窗口",
            "打开两份文档或两个应用，再唤起窗口总览。",
            None,
        )
    };
    let reserve = if control.is_some() {
        tokens::SIZE_144
    } else {
        tokens::SIZE_96
    };
    let show_icon = rect.h >= reserve + tokens::SIZE_88;
    let height = if show_icon {
        tokens::SIZE_64 + tokens::SPACE_20
    } else {
        0.
    };
    let top = rect.y + ((rect.h - reserve - height) * 0.5).max(0.);
    if show_icon {
        let icon = DipRect::new(
            rect.x + (rect.w - tokens::SIZE_64) * 0.5,
            top,
            tokens::SIZE_64,
            tokens::SIZE_64,
        );
        p.fill_rounded_rect(icon, tokens::RADIUS_SHELL, pal.accent_soft);
        let shape = icon.inset_all(tokens::SPACE_18);
        if !state.search.is_empty() {
            p.draw_icon_search(shape, pal.accent);
        } else {
            p.draw_layout_glyph(
                shape,
                paneset_protocol::ArrangementKind::Columns,
                pal.accent,
            );
        }
    }
    let y = top + height;
    let label = DipRect::new(rect.x, y, rect.w, tokens::SIZE_28);
    p.draw_text(
        title,
        label,
        TextStyle::Heading,
        pal.ink_primary,
        TextAlign::Center,
        true,
    );
    let note = DipRect::new(
        rect.x,
        label.bottom() + tokens::SPACE_6,
        rect.w,
        tokens::SIZE_22,
    );
    p.draw_text(
        description,
        note,
        TextStyle::Small,
        pal.ink_secondary,
        TextAlign::Center,
        true,
    );
    if let Some((caption, target)) = control {
        let width = tokens::SIZE_144.min(rect.w);
        let button = DipRect::new(
            rect.x + (rect.w - width) * 0.5,
            note.bottom() + tokens::SPACE_16,
            width,
            tokens::SIZE_38,
        );
        if button.bottom() <= rect.bottom() {
            if state.hovered == Some(target) {
                p.fill_rounded_rect(button, tokens::RADIUS_CONTROL, pal.elevated_hover);
            }
            p.stroke_rounded_rect(
                button,
                tokens::RADIUS_CONTROL,
                p.one_px(),
                pal.border_strong,
            );
            p.draw_text(
                caption,
                button,
                TextStyle::BodySemiBold,
                pal.ink_primary,
                TextAlign::Center,
                true,
            );
            hit_map.push(button, target);
        }
    }
}

#[cfg(all(windows, not(feature = "panels-preview")))]
pub(crate) fn stage_message(
    p: &FramePainter<'_>,
    pal: &Palette,
    state: &crate::state::Surface1State,
    status: &paneset_protocol::StageStatus,
    footer: DipRect,
) {
    use crate::state::NoticeSeverity;
    use paneset_protocol::StagePhase;
    use tokens::{STATUS_ERROR, STATUS_OK, STATUS_WARN, WASH_ERROR, WASH_OK, WASH_WARN};
    let (label, ink, bg) = if !status.blocked.is_empty() {
        (
            format!(
                "{} 个窗口未能保护，请暂停共享并检查桌面",
                status.blocked.len()
            ),
            STATUS_ERROR,
            WASH_ERROR,
        )
    } else if let Some(n) = &state.notice
        && n.severity != NoticeSeverity::Info
    {
        if n.severity == NoticeSeverity::Error {
            (n.text.clone(), STATUS_ERROR, WASH_ERROR)
        } else {
            (n.text.clone(), STATUS_WARN, WASH_WARN)
        }
    } else if status.phase == StagePhase::RecoveryPending {
        (
            "正在等待恢复，请先停止共享。".into(),
            STATUS_WARN,
            WASH_WARN,
        )
    } else if !state.stage_capture_excluded {
        (
            "控制栏可能被录制，已隐藏标题。仅共享「PaneSet 演示输出」。".into(),
            STATUS_WARN,
            WASH_WARN,
        )
    } else if state.stage_output_active {
        ("仅共享「PaneSet 演示输出」窗口".into(), STATUS_OK, WASH_OK)
    } else {
        ("请先打开输出，勿共享原桌面".into(), STATUS_WARN, WASH_WARN)
    };
    let color = windows::rgba(ink, pal.mode);
    let strip = DipRect::new(footer.x, footer.y, footer.w, footer.h + tokens::SPACE_6);
    p.fill_rounded_rect(strip, tokens::RADIUS_SMALL, windows::rgba(bg, pal.mode));
    let (icon, body) = strip
        .inset(tokens::SPACE_10, 0.)
        .split_left(tokens::SIZE_16, tokens::SPACE_8);
    let center = icon.y + icon.h * 0.5;
    let x = icon.x + icon.w * 0.5;
    p.stroke_circle(x, center, tokens::SPACE_6, p.one_px(), color);
    if ink == STATUS_OK {
        p.draw_line(
            x - tokens::SPACE_3,
            center,
            x - tokens::SPACE_1,
            center + tokens::SPACE_2,
            p.one_px(),
            color,
        );
        p.draw_line(
            x - tokens::SPACE_1,
            center + tokens::SPACE_2,
            x + tokens::SPACE_3,
            center - tokens::SPACE_2,
            p.one_px(),
            color,
        );
    } else {
        p.draw_text(
            "!",
            icon,
            TextStyle::SmallMedium,
            color,
            TextAlign::Center,
            true,
        );
    }
    p.draw_text(
        &label,
        body,
        TextStyle::Caption,
        color,
        TextAlign::Left,
        true,
    );
}

#[cfg(windows)]
pub(crate) struct ShortcutHint<'a> {
    first: &'a str,
    second: Option<&'a str>,
    first_width: f32,
    width: f32,
}

#[cfg(windows)]
impl<'a> ShortcutHint<'a> {
    pub(crate) fn measure(p: &FramePainter<'_>, label: &'a str, available: f32) -> Self {
        let width = |value: &str| {
            (p.measure_text_width(value, TextStyle::Mono, available)
                .ceil()
                + 2. * tokens::KEY_PADDING_X)
                .max(tokens::KEY_HEIGHT)
        };
        if let Some((first, second)) = label.split_once('+') {
            let first_width = width(first);
            let total = first_width + tokens::KEY_SEPARATOR_WIDTH + width(second);
            if total <= available {
                return Self {
                    first,
                    second: Some(second),
                    first_width,
                    width: total,
                };
            }
        }
        let single = width(label);
        Self {
            first: label,
            second: None,
            first_width: single,
            width: single,
        }
    }

    pub(crate) fn paint(&self, p: &FramePainter<'_>, rect: DipRect, pal: &Palette) {
        let (first, rest) = rect.split_left(self.first_width, 0.);
        keycap(p, first, self.first, pal);
        if let Some(key) = self.second {
            let (plus, last) = rest.split_left(tokens::KEY_SEPARATOR_WIDTH, 0.);
            p.draw_text(
                "+",
                plus,
                TextStyle::Mono,
                pal.ink_secondary,
                TextAlign::Center,
                true,
            );
            keycap(p, last, key, pal);
        }
    }

    #[cfg(not(feature = "panels-preview"))]
    pub(crate) fn align_right(&self, row: DipRect) -> DipRect {
        DipRect::new(
            row.right() - self.width,
            row.y + (row.h - tokens::KEY_HEIGHT) * 0.5,
            self.width,
            tokens::KEY_HEIGHT,
        )
    }
}

#[cfg(windows)]
pub(crate) fn keycap(p: &FramePainter<'_>, rect: DipRect, label: &str, pal: &Palette) {
    p.fill_rounded_rect(rect, tokens::RADIUS_KEY, pal.kbd_bg);
    p.stroke_rounded_rect(rect, tokens::RADIUS_KEY, p.one_px(), pal.kbd_border);
    p.draw_text_tabular(
        label,
        rect,
        TextStyle::Mono,
        pal.kbd_ink,
        TextAlign::Center,
        true,
    );
}

#[cfg(windows)]
pub(crate) fn key_hints(
    p: &FramePainter<'_>,
    rect: DipRect,
    pal: &Palette,
    hints: &[(&str, &str)],
    align: TextAlign,
) {
    let right = matches!(align, TextAlign::Right);
    let mut x = if right { rect.right() } else { rect.x };
    let mut y = if right {
        rect.y + (rect.h - tokens::KEY_HEIGHT) * 0.5
    } else {
        rect.y + tokens::SPACE_4
    };
    for i in 0..hints.len() {
        let (key, label) = hints[if right { hints.len() - 1 - i } else { i }];
        let hint = ShortcutHint::measure(p, key, rect.w);
        let kw = hint.width;
        let tw = p
            .measure_text_width(label, TextStyle::Caption, rect.w)
            .ceil()
            + tokens::SPACE_4;
        let span = kw + tokens::HINT_LABEL_GAP + tw;
        if span > rect.w {
            continue;
        }
        if right {
            if x - span < rect.x {
                continue;
            }
            x -= span;
        } else if x + span > rect.right() {
            x = rect.x;
            y += tokens::HINT_ROW_STEP;
        }
        if y + tokens::KEY_HEIGHT > rect.bottom() {
            break;
        }
        hint.paint(p, DipRect::new(x, y, kw, tokens::KEY_HEIGHT), pal);
        p.draw_text(
            label,
            DipRect::new(x + kw + tokens::HINT_LABEL_GAP, y, tw, tokens::KEY_HEIGHT),
            TextStyle::Caption,
            pal.ink_secondary,
            TextAlign::Left,
            true,
        );
        x += if right {
            -tokens::HINT_GAP
        } else {
            span + tokens::HINT_GAP
        };
    }
}
