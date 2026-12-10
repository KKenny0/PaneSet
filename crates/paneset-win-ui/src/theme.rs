#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackdropKind {
    Win11MicaAlt,
    Win11Acrylic,
    Win10Acrylic,
    SolidFallback,
}

pub fn backdrop_for_os_build(os_build: u32, reduced_transparency: bool) -> BackdropKind {
    if reduced_transparency {
        return BackdropKind::SolidFallback;
    }
    if os_build >= 22621 {
        BackdropKind::Win11MicaAlt
    } else if os_build >= 17134 {
        BackdropKind::Win10Acrylic
    } else {
        BackdropKind::SolidFallback
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const fn from_hex(hex: u32, alpha: f32) -> Self {
        let r = ((hex >> 16) & 0xFF) as f32 / 255.0;
        let g = ((hex >> 8) & 0xFF) as f32 / 255.0;
        let b = (hex & 0xFF) as f32 / 255.0;
        Self { r, g, b, a: alpha }
    }

    pub const fn with_alpha(self, alpha: f32) -> Self {
        Self { a: alpha, ..self }
    }

    pub fn to_abgr_u32(self) -> u32 {
        let r = (self.r.clamp(0.0, 1.0) * 255.0).round() as u32;
        let g = (self.g.clamp(0.0, 1.0) * 255.0).round() as u32;
        let b = (self.b.clamp(0.0, 1.0) * 255.0).round() as u32;
        let a = (self.a.clamp(0.0, 1.0) * 255.0).round() as u32;
        (a << 24) | (b << 16) | (g << 8) | r
    }
}

/// Obsidian (dark) and Alabaster (light) palettes matching `designs/paneset-v2-ui/DESIGN_SPEC.md`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub mode: ThemeMode,
    pub hud_bg_translucent: Rgba,
    pub hud_bg_solid: Rgba,
    pub elevated: Rgba,
    pub elevated_hover: Rgba,
    pub inset: Rgba,
    pub rim: Rgba,
    pub border: Rgba,
    pub border_strong: Rgba,
    pub divider: Rgba,
    pub ink_primary: Rgba,
    pub ink_secondary: Rgba,
    pub ink_tertiary: Rgba,
    pub ink_inverse: Rgba,
    pub jade: Rgba,
    pub jade_strong: Rgba,
    pub jade_soft: Rgba,
    pub jade_softer: Rgba,
    pub jade_ring: Rgba,
    pub amber: Rgba,
    pub amber_soft: Rgba,
    pub amber_ring: Rgba,
    pub crimson: Rgba,
    pub crimson_soft: Rgba,
    pub crimson_ring: Rgba,
    pub kbd_bg: Rgba,
    pub kbd_border: Rgba,
    pub kbd_ink: Rgba,
    pub scrollbar_thumb: Rgba,
}

impl Palette {
    pub const fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::obsidian(),
            ThemeMode::Light => Self::alabaster(),
        }
    }

    pub const fn obsidian() -> Self {
        Self {
            mode: ThemeMode::Dark,
            hud_bg_translucent: Rgba::from_hex(0x12151A, 0.90),
            hud_bg_solid: Rgba::from_hex(0x15181D, 1.0),
            elevated: Rgba::from_hex(0xFFFFFF, 0.055),
            elevated_hover: Rgba::from_hex(0xFFFFFF, 0.095),
            inset: Rgba::from_hex(0x07090C, 0.56),
            rim: Rgba::from_hex(0xFFFFFF, 0.14),
            border: Rgba::from_hex(0xFFFFFF, 0.10),
            border_strong: Rgba::from_hex(0xFFFFFF, 0.18),
            divider: Rgba::from_hex(0xFFFFFF, 0.08),
            ink_primary: Rgba::from_hex(0xF2F4F7, 1.0),
            ink_secondary: Rgba::from_hex(0x9AA3AE, 1.0),
            ink_tertiary: Rgba::from_hex(0x68727E, 1.0),
            ink_inverse: Rgba::from_hex(0x0C1412, 1.0),
            jade: Rgba::from_hex(0x38D39F, 1.0),
            jade_strong: Rgba::from_hex(0x2EC492, 1.0),
            jade_soft: Rgba::from_hex(0x38D39F, 0.15),
            jade_softer: Rgba::from_hex(0x38D39F, 0.08),
            jade_ring: Rgba::from_hex(0x38D39F, 0.62),
            amber: Rgba::from_hex(0xE8A848, 1.0),
            amber_soft: Rgba::from_hex(0xE8A848, 0.15),
            amber_ring: Rgba::from_hex(0xE8A848, 0.55),
            crimson: Rgba::from_hex(0xE85D5D, 1.0),
            crimson_soft: Rgba::from_hex(0xE85D5D, 0.15),
            crimson_ring: Rgba::from_hex(0xE85D5D, 0.48),
            kbd_bg: Rgba::from_hex(0xFFFFFF, 0.075),
            kbd_border: Rgba::from_hex(0xFFFFFF, 0.14),
            kbd_ink: Rgba::from_hex(0xB9C1CB, 1.0),
            scrollbar_thumb: Rgba::from_hex(0xFFFFFF, 0.22),
        }
    }

    pub const fn alabaster() -> Self {
        Self {
            mode: ThemeMode::Light,
            hud_bg_translucent: Rgba::from_hex(0xFAFAF8, 0.92),
            hud_bg_solid: Rgba::from_hex(0xFAFAF8, 1.0),
            elevated: Rgba::from_hex(0xFFFFFF, 0.80),
            elevated_hover: Rgba::from_hex(0xFFFFFF, 0.96),
            inset: Rgba::from_hex(0x12181F, 0.055),
            rim: Rgba::from_hex(0xFFFFFF, 0.92),
            border: Rgba::from_hex(0x0F171E, 0.11),
            border_strong: Rgba::from_hex(0x0F171E, 0.20),
            divider: Rgba::from_hex(0x0F171E, 0.08),
            ink_primary: Rgba::from_hex(0x14181D, 1.0),
            ink_secondary: Rgba::from_hex(0x4C5662, 1.0),
            ink_tertiary: Rgba::from_hex(0x7B8591, 1.0),
            ink_inverse: Rgba::from_hex(0xF7FAF9, 1.0),
            jade: Rgba::from_hex(0x0D7A67, 1.0),
            jade_strong: Rgba::from_hex(0x0A6656, 1.0),
            jade_soft: Rgba::from_hex(0x0D7A67, 0.12),
            jade_softer: Rgba::from_hex(0x0D7A67, 0.06),
            jade_ring: Rgba::from_hex(0x0D7A67, 0.55),
            amber: Rgba::from_hex(0xB4690E, 1.0),
            amber_soft: Rgba::from_hex(0xB4690E, 0.12),
            amber_ring: Rgba::from_hex(0xB4690E, 0.48),
            crimson: Rgba::from_hex(0xC53030, 1.0),
            crimson_soft: Rgba::from_hex(0xC53030, 0.12),
            crimson_ring: Rgba::from_hex(0xC53030, 0.44),
            kbd_bg: Rgba::from_hex(0x0F171E, 0.06),
            kbd_border: Rgba::from_hex(0x0F171E, 0.14),
            kbd_ink: Rgba::from_hex(0x3C4652, 1.0),
            scrollbar_thumb: Rgba::from_hex(0x0F171E, 0.22),
        }
    }

    pub const fn hud_fill(&self, backdrop: BackdropKind) -> Rgba {
        match backdrop {
            BackdropKind::SolidFallback => self.hud_bg_solid,
            BackdropKind::Win11MicaAlt => self.hud_bg_translucent.with_alpha(0.76),
            BackdropKind::Win11Acrylic => self.hud_bg_translucent.with_alpha(0.80),
            BackdropKind::Win10Acrylic => self.hud_bg_translucent.with_alpha(0.84),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backdrop_gates_by_os_build_and_reduced_transparency() {
        assert_eq!(
            backdrop_for_os_build(22621, false),
            BackdropKind::Win11MicaAlt
        );
        assert_eq!(
            backdrop_for_os_build(26100, false),
            BackdropKind::Win11MicaAlt
        );
        assert_eq!(
            backdrop_for_os_build(19045, false),
            BackdropKind::Win10Acrylic
        );
        assert_eq!(
            backdrop_for_os_build(16299, false),
            BackdropKind::SolidFallback
        );
        assert_eq!(
            backdrop_for_os_build(22621, true),
            BackdropKind::SolidFallback
        );
        assert_eq!(
            backdrop_for_os_build(19045, true),
            BackdropKind::SolidFallback
        );
    }

    #[test]
    fn palettes_match_design_spec_semantic_tokens() {
        let dark = Palette::for_mode(ThemeMode::Dark);
        assert_eq!(dark.jade, Rgba::from_hex(0x38D39F, 1.0));
        assert_eq!(dark.hud_fill(BackdropKind::SolidFallback).a, 1.0);

        let light = Palette::for_mode(ThemeMode::Light);
        assert_eq!(light.jade, Rgba::from_hex(0x0D7A67, 1.0));
        assert_eq!(light.hud_fill(BackdropKind::SolidFallback).a, 1.0);
    }
}
