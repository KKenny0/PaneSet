pub const MAX_TRANSPARENCY: u8 = 40;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
    #[cfg(feature = "panels-preview")]
    Paper,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackdropKind {
    Win11MicaAlt,
    Win11Acrylic,
    Win10DComp,
    SolidFallback,
}

pub fn backdrop_for_os_build(os_build: u32, reduced_transparency: bool) -> BackdropKind {
    if reduced_transparency {
        return BackdropKind::SolidFallback;
    }
    if os_build >= 22621 {
        BackdropKind::Win11MicaAlt
    } else if os_build >= 17134 {
        BackdropKind::Win10DComp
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

    pub fn mix(self, to: Self, t: f32) -> Self {
        let lerp = |x: f32, y: f32| x + (y - x) * t;
        Self {
            r: lerp(self.r, to.r),
            g: lerp(self.g, to.g),
            b: lerp(self.b, to.b),
            a: lerp(self.a, to.a),
        }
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
    transparency: Option<u8>,
    pub mode: ThemeMode,
    pub hud_bg_translucent: Rgba,
    pub hud_bg_solid: Rgba,
    pub rail_bg: Rgba,
    pub footer_bg: Rgba,
    pub card_header_bg: Rgba,
    pub shell_shadow: Rgba,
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
    pub accent: Rgba,
    pub primary: Rgba,
    pub indicator: Rgba,
    pub accent_strong: Rgba,
    pub accent_soft: Rgba,
    pub accent_softer: Rgba,
    pub accent_ring: Rgba,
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
    #[cfg(feature = "panels-preview")]
    pub const fn for_mode(mode: ThemeMode) -> Self {
        crate::panels::for_mode(mode)
    }
    #[cfg(all(feature = "paper-ui", not(feature = "panels-preview")))]
    pub const fn for_mode(mode: ThemeMode) -> Self {
        crate::paper::windows::for_mode(mode)
    }
    #[cfg(not(feature = "paper-ui"))]
    pub const fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::obsidian(),
            ThemeMode::Light => Self::alabaster(),
        }
    }

    pub const fn obsidian() -> Self {
        Self {
            transparency: None,
            mode: ThemeMode::Dark,
            primary: Rgba::from_hex(0xBFC4FF, 1.0),
            indicator: Rgba::from_hex(0x3A3A43, 1.0),
            hud_bg_translucent: Rgba::from_hex(0x19191E, 0.94),
            hud_bg_solid: Rgba::from_hex(0x19191E, 1.0),
            rail_bg: Rgba::from_hex(0x202127, 1.0),
            footer_bg: Rgba::from_hex(0x19191E, 1.0),
            card_header_bg: Rgba::from_hex(0x25252C, 0.96),
            shell_shadow: Rgba::from_hex(0x000000, 0.42),
            elevated: Rgba::from_hex(0xFFFFFF, 0.06),
            elevated_hover: Rgba::from_hex(0xFFFFFF, 0.095),
            inset: Rgba::from_hex(0x15151A, 1.0),
            rim: Rgba::from_hex(0xFFFFFF, 0.14),
            border: Rgba::from_hex(0xFFFFFF, 0.10),
            border_strong: Rgba::from_hex(0xFFFFFF, 0.18),
            divider: Rgba::from_hex(0xFFFFFF, 0.08),
            ink_primary: Rgba::from_hex(0xF5F5F8, 1.0),
            ink_secondary: Rgba::from_hex(0xAAAAB7, 1.0),
            ink_tertiary: Rgba::from_hex(0x9C9CAD, 1.0),
            ink_inverse: Rgba::from_hex(0x171730, 1.0),
            accent: Rgba::from_hex(0xB4B9FF, 1.0),
            accent_strong: Rgba::from_hex(0xCBCFFF, 1.0),
            accent_soft: Rgba::from_hex(0xB4B9FF, 0.15),
            accent_softer: Rgba::from_hex(0xB4B9FF, 0.08),
            accent_ring: Rgba::from_hex(0xB4B9FF, 0.62),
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
            transparency: None,
            mode: ThemeMode::Light,
            primary: Rgba::from_hex(0x5554D9, 1.0),
            indicator: Rgba::from_hex(0xFFFFFF, 1.0),
            hud_bg_translucent: Rgba::from_hex(0xF7F7FA, 0.96),
            hud_bg_solid: Rgba::from_hex(0xF7F7FA, 1.0),
            rail_bg: Rgba::from_hex(0xFDFDFF, 1.0),
            footer_bg: Rgba::from_hex(0xF7F7FA, 1.0),
            card_header_bg: Rgba::from_hex(0xECECF3, 1.0),
            shell_shadow: Rgba::from_hex(0x0F171E, 0.14),
            elevated: Rgba::from_hex(0xFFFFFF, 0.84),
            elevated_hover: Rgba::from_hex(0xECECF3, 1.0),
            inset: Rgba::from_hex(0xEFEFF4, 1.0),
            rim: Rgba::from_hex(0xFFFFFF, 0.92),
            border: Rgba::from_hex(0x0F171E, 0.11),
            border_strong: Rgba::from_hex(0x0F171E, 0.20),
            divider: Rgba::from_hex(0x0F171E, 0.08),
            ink_primary: Rgba::from_hex(0x1C1C25, 1.0),
            ink_secondary: Rgba::from_hex(0x646572, 1.0),
            ink_tertiary: Rgba::from_hex(0x707281, 1.0),
            ink_inverse: Rgba::from_hex(0xFFFFFF, 1.0),
            accent: Rgba::from_hex(0x494AC9, 1.0),
            accent_strong: Rgba::from_hex(0x5554D9, 1.0),
            accent_soft: Rgba::from_hex(0x494AC9, 0.12),
            accent_softer: Rgba::from_hex(0x494AC9, 0.06),
            accent_ring: Rgba::from_hex(0x494AC9, 0.55),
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

    pub fn with_transparency(mut self, value: Option<u8>, backdrop: BackdropKind) -> Self {
        if backdrop != BackdropKind::SolidFallback
            && let Some(percent) = value
        {
            let percent = percent.min(MAX_TRANSPARENCY);
            self.transparency = Some(percent);
            self.hud_bg_translucent = self.hud_bg_solid.with_alpha(1. - percent as f32 / 100.);
            self.rail_bg = self.rail_bg.with_alpha(self.hud_bg_translucent.a);
            self.footer_bg = self.footer_bg.with_alpha(self.hud_bg_translucent.a);
        }
        self
    }
    pub fn transparency_percent(&self, backdrop: BackdropKind) -> u8 {
        ((1. - self.hud_fill(backdrop).a) * 100.).round() as u8
    }
    pub const fn hud_fill(&self, backdrop: BackdropKind) -> Rgba {
        if self.transparency.is_some() && !matches!(backdrop, BackdropKind::SolidFallback) {
            return self.hud_bg_translucent;
        }
        if cfg!(feature = "panels-preview") {
            return self.hud_bg_solid;
        }
        match backdrop {
            BackdropKind::SolidFallback => self.hud_bg_solid,
            BackdropKind::Win11MicaAlt => self.hud_bg_translucent.with_alpha(0.76),
            BackdropKind::Win11Acrylic => self.hud_bg_translucent.with_alpha(0.80),
            BackdropKind::Win10DComp => match self.mode {
                ThemeMode::Dark => self.hud_bg_translucent.with_alpha(0.94),
                _ => self.hud_bg_translucent.with_alpha(0.96),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transparency_preserves_text_and_solid_fallback() {
        for base in [Palette::obsidian(), Palette::alabaster()] {
            for kind in [
                BackdropKind::Win10DComp,
                BackdropKind::Win11MicaAlt,
                BackdropKind::Win11Acrylic,
                BackdropKind::SolidFallback,
            ] {
                for value in 0..=MAX_TRANSPARENCY {
                    let p = base.with_transparency(Some(value), kind);
                    assert_eq!(
                        p.transparency_percent(kind),
                        if kind == BackdropKind::SolidFallback {
                            0
                        } else {
                            value
                        }
                    );
                    assert_eq!(base.ink_primary, p.ink_primary);
                }
            }
        }
    }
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
            BackdropKind::Win10DComp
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

    #[cfg(not(feature = "paper-ui"))]
    #[test]
    fn palettes_match_design_spec_semantic_tokens() {
        let dark = Palette::for_mode(ThemeMode::Dark);
        assert_eq!(dark.accent, Rgba::from_hex(0xB4B9FF, 1.0));
        assert_eq!(dark.hud_fill(BackdropKind::SolidFallback).a, 1.0);

        let light = Palette::for_mode(ThemeMode::Light);
        assert_eq!(light.accent, Rgba::from_hex(0x494AC9, 1.0));
        assert_eq!(light.hud_fill(BackdropKind::SolidFallback).a, 1.0);
    }
}
