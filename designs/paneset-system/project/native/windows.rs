use super::tokens;
use crate::theme::{BackdropKind, Palette, Rgba, ThemeMode};

pub const fn rgba(pair: tokens::ThemePair, mode: ThemeMode) -> Rgba {
    let value = match mode {
        ThemeMode::Light => pair[0],
        ThemeMode::Dark => pair[1],
    };
    Rgba::from_hex(value >> 8, (value & 255) as f32 / 255.)
}

pub fn palette(mode: ThemeMode, transparency: Option<u8>, backdrop: BackdropKind) -> Palette {
    for_mode(mode).with_transparency(transparency, backdrop)
}

pub const fn for_mode(mode: ThemeMode) -> Palette {
    let mut p = match mode {
        ThemeMode::Dark => Palette::obsidian(),
        ThemeMode::Light => Palette::alabaster(),
    };
    p.hud_bg_translucent = rgba(tokens::CANVAS, mode);
    p.hud_bg_solid = rgba(tokens::CANVAS, mode);
    p.rail_bg = rgba(tokens::RAIL_FILL, mode);
    p.footer_bg = rgba(tokens::CANVAS, mode);
    p.card_header_bg = rgba(tokens::TILE_FILL, mode);
    p.shell_shadow = rgba(tokens::PRINT_FAINT, mode);
    p.elevated = rgba(tokens::SURFACE, mode);
    p.elevated_hover = rgba(tokens::SURFACE_HOVER, mode);
    p.inset = rgba(tokens::SURFACE_INSET, mode);
    p.rim = rgba(tokens::LINE, mode);
    p.border = rgba(tokens::LINE, mode);
    p.border_strong = rgba(tokens::BORDER, mode);
    p.divider = rgba(tokens::LINE, mode);
    p.ink_primary = rgba(tokens::INK, mode);
    p.ink_secondary = rgba(tokens::INK_MUTED, mode);
    p.ink_tertiary = rgba(tokens::INK_MUTED, mode);
    p.ink_inverse = rgba(tokens::ON_ACTION, mode);
    p.accent = rgba(tokens::SELECTION_INK, mode);
    p.primary = rgba(tokens::BUTTON_MAIN, mode);
    p.indicator = rgba(tokens::TOGGLE_PICKED, mode);
    p.accent_strong = rgba(tokens::TILE_SELECTED, mode);
    p.accent_soft = rgba(tokens::SELECTION_FILL, mode);
    p.accent_softer = rgba(tokens::SURFACE_INSET, mode);
    p.accent_ring = rgba(tokens::FOCUS, mode);
    p.amber = rgba(tokens::STATUS_WARN, mode);
    p.amber_soft = rgba(tokens::WASH_WARN, mode);
    p.amber_ring = rgba(tokens::STATUS_WARN, mode);
    p.crimson = rgba(tokens::STATUS_ERROR, mode);
    p.crimson_soft = rgba(tokens::WASH_ERROR, mode);
    p.crimson_ring = rgba(tokens::STATUS_ERROR, mode);
    p.kbd_bg = rgba(tokens::KEY_FILL, mode);
    p.kbd_border = rgba(tokens::LINE, mode);
    p.kbd_ink = rgba(tokens::KEY_INK, mode);
    p.scrollbar_thumb = rgba(tokens::BORDER, mode);
    p
}

#[cfg(windows)]
pub const fn typography(style: crate::d2d::TextStyle) -> tokens::TextStyle {
    use crate::d2d::TextStyle;
    match style {
        TextStyle::Heading => tokens::TEXT_HEADING,
        TextStyle::Brand => tokens::TEXT_WORDMARK,
        TextStyle::Search => tokens::TEXT_BODY,
        TextStyle::Body => tokens::TEXT_BODY,
        TextStyle::BodyMedium => tokens::TEXT_CONTROL,
        TextStyle::BodySemiBold => tokens::TEXT_GROUP,
        TextStyle::Small => tokens::TEXT_DETAIL,
        TextStyle::SmallMedium => tokens::TEXT_CONTROL,
        TextStyle::Caption => tokens::TEXT_CAPTION,
        TextStyle::Mono => tokens::TEXT_KEY,
        TextStyle::MonoSmall => tokens::TEXT_FOLIO,
        TextStyle::Badge => tokens::TEXT_BADGE,
    }
}

#[cfg(windows)]
pub const fn duration_ms(track: crate::motion::Track, reduced: bool) -> u64 {
    use crate::motion::Track;
    if reduced {
        return tokens::TIME_STILL_MS;
    }
    match track {
        Track::Scope => tokens::TIME_CHANGE_MS,
        Track::Display => tokens::TIME_CHANGE_MS,
        Track::Layout => tokens::TIME_CHANGE_MS,
        Track::Toggle(_) => tokens::TIME_CHANGE_MS,
        Track::Preview(_) => tokens::TIME_LAYOUT_MS,
        Track::Nav => tokens::TIME_CHANGE_MS,
        Track::Hover => tokens::TIME_FEEDBACK_MS,
        Track::Theme => tokens::TIME_CHANGE_MS,
        Track::Feedback(_) => tokens::TIME_FEEDBACK_MS,
        Track::Badge(_) => tokens::TIME_FEEDBACK_MS,
        Track::Page => tokens::TIME_CHANGE_MS,
        Track::Notice => tokens::TIME_CHANGE_MS,
        Track::Recording(_) => tokens::TIME_CHANGE_MS,
        Track::Count(_) => tokens::TIME_CHANGE_MS,
        Track::Commit => tokens::TIME_CHANGE_MS,
    }
}
