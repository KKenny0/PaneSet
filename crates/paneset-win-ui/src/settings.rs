use std::fs;
use std::path::{Path, PathBuf};

use paneset_core::layout::DEFAULT_GAP;
use paneset_protocol::ArrangementKind;
use serde::{Deserialize, Serialize};

use crate::theme::ThemeMode;

pub const MOD_ALT_BIT: u32 = 0x0001;
pub const MOD_CTRL_BIT: u32 = 0x0002;
pub const MOD_SHIFT_BIT: u32 = 0x0004;
pub const MOD_WIN_BIT: u32 = 0x0008;

pub const VK_SPACE_CODE: u32 = 0x20;
pub const VK_ESCAPE_CODE: u32 = 0x1B;
pub const VK_OEM_COMMA_CODE: u32 = 0xBC;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemePreference {
    #[default]
    System,
    Dark,
    Light,
}

impl ThemePreference {
    pub fn resolve(self, system: ThemeMode) -> ThemeMode {
        match self {
            Self::System => system,
            Self::Dark => ThemeMode::Dark,
            Self::Light => ThemeMode::Light,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DragModifier {
    #[default]
    Shift,
    Alt,
    CtrlShift,
}

impl DragModifier {
    pub const ALL: [Self; 3] = [Self::Shift, Self::Alt, Self::CtrlShift];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Shift => "Shift",
            Self::Alt => "Alt",
            Self::CtrlShift => "Ctrl+Shift",
        }
    }

    pub const fn is_fancyzones_conflict_risk(self) -> bool {
        matches!(self, Self::Shift)
    }

    pub const fn matches_exact(self, ctrl: bool, alt: bool, shift: bool, win: bool) -> bool {
        match self {
            Self::Shift => shift && !ctrl && !alt && !win,
            Self::Alt => alt && !ctrl && !shift && !win,
            Self::CtrlShift => ctrl && shift && !alt && !win,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HotkeySlot {
    ToggleHud = 1,
    ArrangeMru2 = 2,
    ArrangeScreen = 3,
    Undo = 4,
}

impl HotkeySlot {
    pub const ALL: [Self; 4] = [
        Self::ToggleHud,
        Self::ArrangeMru2,
        Self::ArrangeScreen,
        Self::Undo,
    ];

    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            1 => Some(Self::ToggleHud),
            2 => Some(Self::ArrangeMru2),
            3 => Some(Self::ArrangeScreen),
            4 => Some(Self::Undo),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::ToggleHud => "窗口总览 HUD",
            Self::ArrangeMru2 => "MRU 并排最近 2 窗",
            Self::ArrangeScreen => "本屏全部排布",
            Self::Undo => "撤销上一步",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::ToggleHud => "唤起 / 收起窗口总览 HUD",
            Self::ArrangeMru2 => "MRU 零选窗直达 · 最近 2 窗并排",
            Self::ArrangeScreen => "本屏全部合格窗口一键排布",
            Self::Undo => "撤回上一步排布 / 投放 (SnapshotStack)",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::ToggleHud => "任意应用内全局触发，默认捕获当前前台窗口",
            Self::ArrangeMru2 => "跳过选窗面板，直接并排最近活跃的 2 扇窗口",
            Self::ArrangeScreen => "仅作用于前台窗口所在显示器，不移动其他屏幕窗口",
            Self::Undo => "多级持久化快照栈，进程重启后保留全部退路",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HotkeyCombo {
    pub modifiers: u32,
    pub vk: u32,
}

impl HotkeyCombo {
    pub const fn new(modifiers: u32, vk: u32) -> Self {
        Self {
            modifiers: modifiers & 0x000F,
            vk,
        }
    }

    pub const fn ctrl_alt(vk: u32) -> Self {
        Self::new(MOD_CTRL_BIT | MOD_ALT_BIT, vk)
    }

    pub const fn ctrl_shift(vk: u32) -> Self {
        Self::new(MOD_CTRL_BIT | MOD_SHIFT_BIT, vk)
    }

    pub fn is_valid(self) -> bool {
        let mods = self.modifiers & 0x000F;
        if mods == 0 || self.vk == 0 || self.vk == VK_ESCAPE_CODE {
            return false;
        }
        !is_modifier_vk(self.vk)
    }

    pub fn from_capture(ctrl: bool, alt: bool, shift: bool, win: bool, vk: u32) -> Option<Self> {
        let mut mods = 0u32;
        if ctrl {
            mods |= MOD_CTRL_BIT;
        }
        if alt {
            mods |= MOD_ALT_BIT;
        }
        if shift {
            mods |= MOD_SHIFT_BIT;
        }
        if win {
            mods |= MOD_WIN_BIT;
        }
        let combo = Self::new(mods, vk);
        combo.is_valid().then_some(combo)
    }

    pub fn format_label(self) -> String {
        let mut parts: Vec<String> = Vec::with_capacity(5);
        if (self.modifiers & MOD_CTRL_BIT) != 0 {
            parts.push("Ctrl".into());
        }
        if (self.modifiers & MOD_ALT_BIT) != 0 {
            parts.push("Alt".into());
        }
        if (self.modifiers & MOD_SHIFT_BIT) != 0 {
            parts.push("Shift".into());
        }
        if (self.modifiers & MOD_WIN_BIT) != 0 {
            parts.push("Win".into());
        }
        parts.push(vk_label(self.vk));
        parts.join("+")
    }
}

pub fn is_modifier_vk(vk: u32) -> bool {
    matches!(
        vk,
        0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5
    )
}

fn vk_label(vk: u32) -> String {
    match vk {
        VK_SPACE_CODE => "Space".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x08 => "Backspace".into(),
        0x2D => "Ins".into(),
        0x2E => "Del".into(),
        0x24 => "Home".into(),
        0x23 => "End".into(),
        0x21 => "PgUp".into(),
        0x22 => "PgDn".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        VK_OEM_COMMA_CODE => ",".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xBA => ";".into(),
        0xBB => "=".into(),
        0xBD => "-".into(),
        0xDB => "[".into(),
        0xDD => "]".into(),
        0xDC => "\\".into(),
        0xC0 => "`".into(),
        0x30..=0x39 | 0x41..=0x5A => (vk as u8 as char).to_string(),
        0x70..=0x7B => format!("F{}", vk - 0x6F),
        other => format!("VK_{other:02X}"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotkeyBinding {
    pub combo: HotkeyCombo,
    pub enabled: bool,
}

impl HotkeyBinding {
    pub fn display_label(self) -> String {
        if self.enabled {
            self.combo.format_label()
        } else {
            "已禁用".into()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotkeyConfig {
    pub summon: HotkeyBinding,
    pub mru2: HotkeyBinding,
    pub screen_all: HotkeyBinding,
    pub undo: HotkeyBinding,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            summon: HotkeyBinding {
                combo: HotkeyCombo::ctrl_alt(VK_SPACE_CODE),
                enabled: true,
            },
            mru2: HotkeyBinding {
                combo: HotkeyCombo::ctrl_alt(b'2' as u32),
                enabled: true,
            },
            screen_all: HotkeyBinding {
                combo: HotkeyCombo::ctrl_alt(b'1' as u32),
                enabled: true,
            },
            undo: HotkeyBinding {
                combo: HotkeyCombo::ctrl_alt(b'Z' as u32),
                enabled: true,
            },
        }
    }
}

impl HotkeyConfig {
    pub fn binding(&self, slot: HotkeySlot) -> HotkeyBinding {
        match slot {
            HotkeySlot::ToggleHud => self.summon,
            HotkeySlot::ArrangeMru2 => self.mru2,
            HotkeySlot::ArrangeScreen => self.screen_all,
            HotkeySlot::Undo => self.undo,
        }
    }

    pub fn binding_mut(&mut self, slot: HotkeySlot) -> &mut HotkeyBinding {
        match slot {
            HotkeySlot::ToggleHud => &mut self.summon,
            HotkeySlot::ArrangeMru2 => &mut self.mru2,
            HotkeySlot::ArrangeScreen => &mut self.screen_all,
            HotkeySlot::Undo => &mut self.undo,
        }
    }

    pub fn has_photoshop_undo_conflict(&self) -> bool {
        self.undo.enabled && self.undo.combo == HotkeyCombo::ctrl_alt(b'Z' as u32)
    }

    pub fn apply_photoshop_undo_fix(&mut self) {
        self.undo.combo = HotkeyCombo::ctrl_shift(b'Z' as u32);
        self.undo.enabled = true;
    }

    pub fn duplicate_conflict(
        &self,
        target: HotkeySlot,
        combo: HotkeyCombo,
    ) -> Option<&'static str> {
        for slot in HotkeySlot::ALL {
            if slot == target {
                continue;
            }
            let b = self.binding(slot);
            if b.enabled && b.combo == combo {
                return Some(slot.label());
            }
        }
        None
    }

    pub fn is_customized(&self) -> bool {
        *self != Self::default()
    }

    pub fn reset_defaults(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub version: u32,
    pub theme: ThemePreference,
    pub gap_px: i32,
    pub default_layout: ArrangementKind,
    pub drag_enabled: bool,
    pub drag_modifier: DragModifier,
    pub launch_at_startup: bool,
    pub hotkeys: HotkeyConfig,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            version: 1,
            theme: ThemePreference::System,
            gap_px: DEFAULT_GAP,
            default_layout: ArrangementKind::Automatic,
            drag_enabled: true,
            drag_modifier: DragModifier::Shift,
            launch_at_startup: false,
            hotkeys: HotkeyConfig::default(),
        }
    }
}

impl AppSettings {
    pub fn sanitize(&mut self) {
        self.version = 1;
        self.gap_px = self.gap_px.clamp(0, 64);
        let defaults = HotkeyConfig::default();
        for slot in HotkeySlot::ALL {
            if !self.hotkeys.binding(slot).combo.is_valid() {
                *self.hotkeys.binding_mut(slot) = defaults.binding(slot);
            }
        }
    }

    pub fn load_or_default(path: &Path) -> (Self, Option<String>) {
        if !path.exists() {
            return (Self::default(), None);
        }
        match fs::read_to_string(path).ok().and_then(|raw| {
            serde_json::from_str::<AppSettings>(raw.trim_start_matches('\u{feff}')).ok()
        }) {
            Some(mut loaded) => {
                loaded.sanitize();
                (loaded, None)
            }
            None => (
                Self::default(),
                Some("检测到损坏的配置文件，已回退默认偏好设置。".into()),
            ),
        }
    }

    pub fn save_atomic(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let bytes = serde_json::to_vec_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("settings.json");
        let tmp = path.with_file_name(format!("{file_name}.tmp.{}", std::process::id()));
        fs::write(&tmp, bytes)?;
        if let Err(err) = fs::rename(&tmp, path) {
            let _ = fs::remove_file(path);
            if let Err(err2) = fs::rename(&tmp, path) {
                let _ = fs::remove_file(&tmp);
                return Err(if cfg!(windows) { err2 } else { err });
            }
        }
        Ok(())
    }
}

pub fn default_settings_path() -> PathBuf {
    if let Some(override_path) = std::env::var_os("PANESET_SETTINGS_PATH") {
        return PathBuf::from(override_path);
    }
    #[cfg(windows)]
    {
        if let Ok(base) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(base).join("PaneSet").join("settings.json");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".config")
            .join("paneset")
            .join("settings.json");
    }
    std::env::temp_dir().join("paneset-settings.json")
}

#[cfg(windows)]
pub mod startup {
    use std::path::Path;

    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
        RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegGetValueW, RegOpenKeyExW,
        RegSetValueExW,
    };
    use windows::core::{PCWSTR, w};

    const RUN_SUBKEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
    pub const DEFAULT_RUN_VALUE: &str = "PaneSet";

    pub fn is_enabled(value_name: &str) -> bool {
        let wide_name: Vec<u16> = value_name
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut size: u32 = 0;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                RUN_SUBKEY,
                PCWSTR(wide_name.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                None,
                Some(&mut size),
            )
        };
        status.is_ok() && size > 2
    }

    pub fn set_enabled(value_name: &str, exe_path: &Path, enabled: bool) -> Result<(), String> {
        let wide_name: Vec<u16> = value_name
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        if enabled {
            let mut key = HKEY::default();
            let create = unsafe {
                RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    RUN_SUBKEY,
                    None,
                    None,
                    REG_OPTION_NON_VOLATILE,
                    KEY_SET_VALUE,
                    None,
                    &mut key,
                    None,
                )
            };
            if create.is_err() {
                return Err(format!("无法打开启动项注册表键 ({create:?})"));
            }
            let quoted = format!("\"{}\"", exe_path.display());
            let wide_val: Vec<u16> = quoted.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = unsafe {
                std::slice::from_raw_parts(wide_val.as_ptr().cast::<u8>(), wide_val.len() * 2)
            };
            let set = unsafe {
                RegSetValueExW(key, PCWSTR(wide_name.as_ptr()), None, REG_SZ, Some(bytes))
            };
            unsafe {
                let _ = RegCloseKey(key);
            }
            if set.is_err() {
                return Err(format!("写入开机启动项失败 ({set:?})"));
            }
            Ok(())
        } else {
            let mut key = HKEY::default();
            let open = unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    RUN_SUBKEY,
                    None,
                    KEY_SET_VALUE | KEY_QUERY_VALUE,
                    &mut key,
                )
            };
            if open == ERROR_FILE_NOT_FOUND {
                return Ok(());
            }
            if open.is_err() {
                return Err(format!("无法打开启动项注册表键 ({open:?})"));
            }
            let del = unsafe { RegDeleteValueW(key, PCWSTR(wide_name.as_ptr())) };
            unsafe {
                let _ = RegCloseKey(key);
            }
            if del.is_ok() || del == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                Err(format!("删除开机启动项失败 ({del:?})"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_json_roundtrip_and_corrupt_fallback() {
        let dir =
            std::env::temp_dir().join(format!("paneset-settings-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("settings.json");

        let mut settings = AppSettings {
            theme: ThemePreference::Dark,
            gap_px: 16,
            default_layout: ArrangementKind::MainAndOthers,
            drag_modifier: DragModifier::Alt,
            ..AppSettings::default()
        };
        settings.hotkeys.apply_photoshop_undo_fix();
        assert!(!settings.hotkeys.has_photoshop_undo_conflict());
        assert_eq!(settings.hotkeys.undo.display_label(), "Ctrl+Shift+Z");

        settings.save_atomic(&path).expect("save settings");
        let (loaded, warn) = AppSettings::load_or_default(&path);
        assert!(warn.is_none());
        assert_eq!(loaded, settings);

        let with_bom = format!("\u{feff}{}", fs::read_to_string(&path).unwrap());
        fs::write(&path, with_bom).unwrap();
        let (loaded_bom, warn_bom) = AppSettings::load_or_default(&path);
        assert!(warn_bom.is_none());
        assert_eq!(loaded_bom, settings);

        fs::write(&path, "{broken json").unwrap();
        let (fallback, warn2) = AppSettings::load_or_default(&path);
        assert!(warn2.is_some());
        assert_eq!(fallback, AppSettings::default());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn hotkey_capture_validation_and_duplicate_detection() {
        assert_eq!(
            HotkeyCombo::from_capture(false, false, false, false, b'A' as u32),
            None
        );
        assert_eq!(
            HotkeyCombo::from_capture(true, false, false, false, 0x11),
            None
        );
        assert_eq!(
            HotkeyCombo::from_capture(true, false, false, false, VK_ESCAPE_CODE),
            None
        );

        let combo = HotkeyCombo::from_capture(true, false, true, false, b'Z' as u32).unwrap();
        assert_eq!(combo.format_label(), "Ctrl+Shift+Z");

        let cfg = HotkeyConfig::default();
        assert!(cfg.has_photoshop_undo_conflict());
        assert_eq!(
            cfg.duplicate_conflict(HotkeySlot::Undo, HotkeyCombo::ctrl_alt(VK_SPACE_CODE)),
            Some("窗口总览 HUD")
        );
        assert_eq!(cfg.duplicate_conflict(HotkeySlot::Undo, combo), None);
    }

    #[test]
    fn drag_modifier_exact_matching_rejects_extra_keys() {
        assert!(DragModifier::Shift.matches_exact(false, false, true, false));
        assert!(!DragModifier::Shift.matches_exact(true, false, true, false));
        assert!(DragModifier::Shift.is_fancyzones_conflict_risk());
        assert!(DragModifier::Alt.matches_exact(false, true, false, false));
        assert!(!DragModifier::Alt.is_fancyzones_conflict_risk());
        assert!(DragModifier::CtrlShift.matches_exact(true, false, true, false));
    }

    #[cfg(windows)]
    #[test]
    fn startup_registry_helper_roundtrips_isolated_value() {
        let probe_name = format!("PaneSetUnitTestStartupProbe_{}", std::process::id());
        let dummy_exe = PathBuf::from(r"C:\Temp\paneset-app.exe");
        startup::set_enabled(&probe_name, &dummy_exe, true).expect("enable startup probe");
        assert!(startup::is_enabled(&probe_name));
        startup::set_enabled(&probe_name, &dummy_exe, false).expect("disable startup probe");
        assert!(!startup::is_enabled(&probe_name));
    }
}
