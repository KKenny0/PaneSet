pub mod paneset_tokens {
    include!("../../../designs/paneset-panels/Native/paneset_tokens.rs");
}
pub mod joint {
    include!("../../../designs/paneset-panels/Native/joint.rs");
}

use crate::theme::{Palette, Rgba, ThemeMode};
pub use joint::Relation;
use paneset_tokens::{dark, light, paper};

pub(crate) mod corner {
    use super::paneset_tokens::radius::*;
    pub const SYMBOL: f32 = RADIUS_SYMBOL as f32;
    pub const KEY: f32 = RADIUS_KEY as f32;
    pub const CONTROL: f32 = RADIUS_CONTROL as f32;
    pub const TILE: f32 = RADIUS_TILE as f32;
    pub const TRAY: f32 = RADIUS_TRAY as f32;
    pub const PANEL: f32 = RADIUS_PANEL as f32;
    pub const WIDE: f32 = RADIUS_WIDE as f32;
}

pub const fn color(mode: ThemeMode, day: u32, night: u32, warm: u32) -> Rgba {
    let value = match mode {
        ThemeMode::Dark => night,
        ThemeMode::Light => day,
        ThemeMode::Paper => warm,
    };
    Rgba::from_hex(value >> 8, (value & 255) as f32 / 255.)
}

pub const fn settings_canvas(pal: &Palette) -> Rgba {
    color(
        pal.mode,
        light::SETTINGS_CANVAS,
        dark::SETTINGS_CANVAS,
        paper::SETTINGS_CANVAS,
    )
    .with_alpha(pal.rail_bg.a)
}

pub const fn for_mode(mode: ThemeMode) -> Palette {
    macro_rules! token {
        ($id:ident) => {
            color(mode, light::$id, dark::$id, paper::$id)
        };
    }
    let mut p = match mode {
        ThemeMode::Dark => Palette::obsidian(),
        ThemeMode::Light | ThemeMode::Paper => Palette::alabaster(),
    };
    p.mode = mode;
    p.hud_bg_translucent = token!(GLASS);
    p.hud_bg_solid = token!(SURFACE);
    p.rail_bg = token!(WORKSPACE);
    p.footer_bg = token!(SURFACE);
    p.card_header_bg = token!(SURFACE);
    p.shell_shadow = token!(SHADE);
    p.elevated = token!(SURFACE_RAISED);
    p.elevated_hover = token!(SURFACE_HOVER);
    p.inset = token!(CANVAS);
    p.rim = token!(RULE);
    p.border = token!(RULE);
    p.border_strong = token!(EDGE);
    p.divider = token!(RULE);
    p.ink_primary = token!(FG);
    p.ink_secondary = token!(FG_SOFT);
    p.ink_tertiary = token!(FG_NOTE);
    p.ink_inverse = token!(ON_ACTION);
    p.accent = token!(ACCENT);
    p.primary = token!(ACTION);
    p.indicator = token!(SURFACE_RAISED);
    p.accent_strong = token!(SELECTED_FG);
    p.accent_soft = token!(SELECTED);
    p.accent_softer = token!(SURFACE_SUBTLE);
    p.accent_ring = token!(FOCUS);
    p.amber = token!(WARNING);
    p.amber_soft = token!(WARNING_SOFT);
    p.amber_ring = token!(WARNING);
    p.crimson = token!(ALERT);
    p.crimson_soft = token!(ALERT_SOFT);
    p.crimson_ring = token!(ALERT);
    p.kbd_bg = token!(HINT_BG);
    p.kbd_border = token!(HAIRLINE);
    p.kbd_ink = token!(HINT_FG);
    p.scrollbar_thumb = token!(EDGE);
    p
}
