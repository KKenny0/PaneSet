use std::borrow::Cow;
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
#[repr(u8)]
pub enum DragModifier {
    Alt = 1,
    Ctrl = 2,
    CtrlAlt = 3,
    #[default]
    Shift = 4,
    AltShift = 5,
    CtrlShift = 6,
    CtrlAltShift = 7,
    Win = 8,
    AltWin = 9,
    CtrlWin = 10,
    CtrlAltWin = 11,
    ShiftWin = 12,
    AltShiftWin = 13,
    CtrlShiftWin = 14,
    CtrlAltShiftWin = 15,
}

pub(crate) fn modifier_bits(ctrl: bool, alt: bool, shift: bool, win: bool) -> u32 {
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
    mods
}

impl DragModifier {
    pub const KEYS: [Self; 4] = [Self::Ctrl, Self::Alt, Self::Shift, Self::Win];
    const ALL: [Self; 15] = [
        Self::Alt,
        Self::Ctrl,
        Self::CtrlAlt,
        Self::Shift,
        Self::AltShift,
        Self::CtrlShift,
        Self::CtrlAltShift,
        Self::Win,
        Self::AltWin,
        Self::CtrlWin,
        Self::CtrlAltWin,
        Self::ShiftWin,
        Self::AltShiftWin,
        Self::CtrlShiftWin,
        Self::CtrlAltShiftWin,
    ];
    pub fn toggle(self, key: Self) -> Option<Self> {
        let bits = self as u8 ^ key as u8;
        Self::ALL.iter().copied().find(|m| *m as u8 == bits)
    }
    pub const fn contains(self, key: Self) -> bool {
        self as u8 & key as u8 != 0
    }
    pub const fn label(self) -> &'static str {
        match self {
            Self::Alt => "Alt",
            Self::Ctrl => "Ctrl",
            Self::CtrlAlt => "Ctrl+Alt",
            Self::Shift => "Shift",
            Self::AltShift => "Alt+Shift",
            Self::CtrlShift => "Ctrl+Shift",
            Self::CtrlAltShift => "Ctrl+Alt+Shift",
            Self::Win => "Win",
            Self::AltWin => "Alt+Win",
            Self::CtrlWin => "Ctrl+Win",
            Self::CtrlAltWin => "Ctrl+Alt+Win",
            Self::ShiftWin => "Shift+Win",
            Self::AltShiftWin => "Alt+Shift+Win",
            Self::CtrlShiftWin => "Ctrl+Shift+Win",
            Self::CtrlAltShiftWin => "Ctrl+Alt+Shift+Win",
        }
    }
    pub const fn is_fancyzones_conflict_risk(self) -> bool {
        matches!(self, Self::Shift)
    }
    pub fn matches_exact(self, ctrl: bool, alt: bool, shift: bool, win: bool) -> bool {
        self as u32 == modifier_bits(ctrl, alt, shift, win)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HotkeySlot {
    ToggleHud = 1,
    ArrangeMru2 = 2,
    ArrangeScreen = 3,
    Undo = 4,
    SelectScreen = 5,
}

impl HotkeySlot {
    pub const ALL: [Self; 5] = [
        Self::ToggleHud,
        Self::SelectScreen,
        Self::ArrangeMru2,
        Self::ArrangeScreen,
        Self::Undo,
    ];

    pub fn from_id(id: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|slot| *slot as i32 == id)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::ToggleHud => "打开窗口总览",
            Self::SelectScreen => "本屏选窗",
            Self::ArrangeMru2 => "最近两窗并排",
            Self::ArrangeScreen => "排布当前屏幕",
            Self::Undo => "撤销上次排布",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::ToggleHud => "唤起 / 收起窗口总览 HUD",
            Self::SelectScreen => "打开当前显示器的窗口总览",
            Self::ArrangeMru2 => "MRU 零选窗直达 · 最近 2 窗并排",
            Self::ArrangeScreen => "本屏全部合格窗口一键排布",
            Self::Undo => "撤回上一步排布 / 投放 (SnapshotStack)",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::ToggleHud => "打开总览并选中当前窗口",
            Self::SelectScreen => "只列出当前显示器上的窗口，确认后排布",
            Self::ArrangeMru2 => "并排显示最近使用的两个窗口",
            Self::ArrangeScreen => "排布当前显示器上的窗口",
            Self::Undo => "恢复上一次排布前的位置和大小",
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
        (1..=15).contains(&self.modifiers)
            && (1..=0xfe).contains(&self.vk)
            && !matches!(self.vk, VK_ESCAPE_CODE | 0x7b)
            && !is_modifier_vk(self.vk)
    }

    pub fn from_capture(ctrl: bool, alt: bool, shift: bool, win: bool, vk: u32) -> Option<Self> {
        let mods = modifier_bits(ctrl, alt, shift, win);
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
        0x70..=0x87 => format!("F{}", vk - 0x6F),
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
    #[serde(default = "inactive_screen_selection")]
    pub screen_select: HotkeyBinding,
    pub mru2: HotkeyBinding,
    pub screen_all: HotkeyBinding,
    pub undo: HotkeyBinding,
}

fn inactive_screen_selection() -> HotkeyBinding {
    HotkeyBinding {
        combo: HotkeyCombo::ctrl_shift(b'2' as u32),
        enabled: false,
    }
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            summon: HotkeyBinding {
                combo: HotkeyCombo::ctrl_alt(VK_SPACE_CODE),
                enabled: true,
            },
            screen_select: HotkeyBinding {
                enabled: cfg!(feature = "panels-preview"),
                ..inactive_screen_selection()
            },
            mru2: HotkeyBinding {
                combo: HotkeyCombo::ctrl_alt(b'2' as u32),
                enabled: true,
            },
            screen_all: HotkeyBinding {
                combo: if cfg!(feature = "panels-preview") {
                    HotkeyCombo::ctrl_shift(b'1' as u32)
                } else {
                    HotkeyCombo::ctrl_alt(b'1' as u32)
                },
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
            HotkeySlot::SelectScreen => self.screen_select,
            HotkeySlot::ArrangeMru2 => self.mru2,
            HotkeySlot::ArrangeScreen => self.screen_all,
            HotkeySlot::Undo => self.undo,
        }
    }

    pub fn binding_mut(&mut self, slot: HotkeySlot) -> &mut HotkeyBinding {
        match slot {
            HotkeySlot::ToggleHud => &mut self.summon,
            HotkeySlot::SelectScreen => &mut self.screen_select,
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
    #[cfg(feature = "panels-preview")]
    pub paper_white: bool,
    pub transparency: Option<u8>,
    pub gap_px: i32,
    pub default_layout: ArrangementKind,
    pub drag_enabled: bool,
    pub drag_modifier: DragModifier,
    pub default_live_group: bool,
    pub launch_at_startup: bool,
    pub hotkeys: HotkeyConfig,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            version: 1,
            theme: ThemePreference::System,
            #[cfg(feature = "panels-preview")]
            paper_white: false,
            transparency: None,
            gap_px: DEFAULT_GAP,
            default_layout: ArrangementKind::Automatic,
            drag_enabled: true,
            drag_modifier: if cfg!(feature = "panels-preview") {
                DragModifier::Alt
            } else {
                DragModifier::Shift
            },
            default_live_group: false,
            launch_at_startup: false,
            hotkeys: HotkeyConfig::default(),
        }
    }
}

fn backup_path(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

fn settings_text(bytes: &[u8]) -> Option<Cow<'_, str>> {
    let text = match bytes {
        [0xff, 0xfe, 0, 0, ..] | [0, 0, 0xfe, 0xff, ..] => {
            let decode = if bytes[0] == 0xff {
                u32::from_le_bytes
            } else {
                u32::from_be_bytes
            };
            bytes[4..]
                .chunks(4)
                .map(|chunk| char::from_u32(decode(chunk.try_into().ok()?)))
                .collect::<Option<String>>()?
        }
        [0xff, 0xfe, ..] | [0xfe, 0xff, ..] => {
            let decode = if bytes[0] == 0xff {
                u16::from_le_bytes
            } else {
                u16::from_be_bytes
            };
            let (words, tail) = bytes[2..].as_chunks::<2>();
            if !tail.is_empty() {
                return None;
            }
            char::decode_utf16(words.iter().copied().map(decode))
                .collect::<Result<String, _>>()
                .ok()?
        }
        _ => {
            let text = std::str::from_utf8(bytes).ok()?;
            return Some(Cow::Borrowed(text.trim_start_matches('\u{feff}')));
        }
    };
    Some(Cow::Owned(text))
}

fn settings_json(original: &[u8]) -> Option<serde_json::Value> {
    let text = settings_text(original)?;
    if let Ok(value) = serde_json::from_str(&text) {
        return Some(value);
    }
    let mut chars = text.chars().peekable();
    let mut json = String::with_capacity(text.len());
    let mut previous = ' ';
    let mut trailing_comma = None;
    while let Some(c) = chars.next() {
        match c {
            '/' => {
                match chars.next()? {
                    '/' => {
                        chars.find(|c| matches!(c, '\r' | '\n'));
                    }
                    '*' => loop {
                        if chars.next()? == '*' && chars.next_if_eq(&'/').is_some() {
                            break;
                        }
                    },
                    _ => return None,
                }
                json.push(' ');
                continue;
            }
            ' ' | '\t' | '\r' | '\n' => {
                json.push(c);
                continue;
            }
            '"' => {
                json.push(c);
                loop {
                    let next = chars.next()?;
                    if next == '"' {
                        break;
                    }
                    json.push(next);
                    if next == '\\' {
                        json.push(chars.next()?);
                    }
                }
            }
            '}' | ']' => {
                if let Some(index) = trailing_comma {
                    json.truncate(index);
                }
            }
            _ => {}
        }
        trailing_comma = (c == ',' && !matches!(previous, '{' | '[' | ',')).then_some(json.len());
        previous = c;
        json.push(c);
    }
    serde_json::from_str(&json).ok()
}

enum SettingsFile {
    Missing,
    Invalid(Vec<u8>),
    Legacy {
        settings: AppSettings,
        original: Vec<u8>,
    },
    Native {
        settings: AppSettings,
        previous_import: bool,
    },
}

impl SettingsFile {
    fn read(path: &Path) -> std::io::Result<Self> {
        use std::io::ErrorKind;
        let original = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::Missing),
            Err(e) => return Err(e),
        };
        let Some(value) = settings_json(&original).filter(|v| v.is_object()) else {
            return Ok(Self::Invalid(original));
        };
        if value.get("dragModifiers").is_some() || value.get("shortcuts").is_some() {
            return Ok(match AppSettings::legacy_preferences(&value) {
                Some(settings) => Self::Legacy { settings, original },
                None => Self::Invalid(original),
            });
        }
        let previous_import = value
            .get("hotkeys")
            .is_some_and(|keys| keys.get("screen_select").is_none());
        Ok(match serde_json::from_value(value) {
            Ok(settings) => Self::Native {
                settings,
                previous_import,
            },
            Err(_) => Self::Invalid(original),
        })
    }
}

impl AppSettings {
    pub fn resolved_theme(&self, system: ThemeMode) -> ThemeMode {
        let resolved = self.theme.resolve(system);
        #[cfg(feature = "panels-preview")]
        if self.paper_white && resolved == ThemeMode::Light {
            return ThemeMode::Paper;
        }
        resolved
    }

    pub fn sanitize(&mut self) -> Option<String> {
        self.transparency = self
            .transparency
            .map(|v| v.min(crate::theme::MAX_TRANSPARENCY));
        self.version = 1;
        self.gap_px = self.gap_px.clamp(0, 64);
        let original = self.hotkeys.clone();
        let mut inactive = Vec::new();
        for slot in HotkeySlot::ALL {
            let binding = self.hotkeys.binding_mut(slot);
            if !binding.combo.is_valid() {
                binding.combo = HotkeyConfig::default().binding(slot).combo;
            } else if !binding.enabled || original.duplicate_conflict(slot, binding.combo).is_none()
            {
                continue;
            }
            if binding.enabled {
                inactive.push(slot.label());
            }
            binding.enabled = false;
        }
        (!inactive.is_empty()).then(|| {
            format!(
                "快捷键无效或重复，已停用{}，请重新绑定。",
                inactive.join("、")
            )
        })
    }

    fn legacy_preferences(value: &serde_json::Value) -> Option<Self> {
        if value.get("version")?.as_u64()? != 1 {
            return None;
        }
        let theme = match value.get("theme").map_or(Some("System"), |v| v.as_str())? {
            "Light" => ThemePreference::Light,
            "Dark" => ThemePreference::Dark,
            "System" => ThemePreference::System,
            _ => return None,
        };
        let bits = value.get("dragModifiers").map_or(Some(4), |v| v.as_u64())?;
        let drag_modifier = DragModifier::ALL.into_iter().find(|m| *m as u64 == bits)?;
        let mut settings = Self {
            theme,
            drag_modifier,
            ..Self::default()
        };
        settings.hotkeys.screen_select = settings.hotkeys.mru2;
        settings.hotkeys.mru2.enabled = false;
        if let Some(keys) = value.get("shortcuts") {
            let keys = keys.as_object()?;
            for (name, slot) in [
                ("OpenPanel", HotkeySlot::ToggleHud),
                ("SelectScreen", HotkeySlot::SelectScreen),
                ("ArrangeScreen", HotkeySlot::ArrangeScreen),
                ("Restore", HotkeySlot::Undo),
            ] {
                let Some((_, v)) = keys.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)) else {
                    continue;
                };
                let binding = settings.hotkeys.binding_mut(slot);
                let parse = |name: &str| u32::try_from(v.get(name)?.as_u64()?).ok();
                binding.enabled = !v.is_null();
                if binding.enabled {
                    binding.combo = HotkeyCombo {
                        modifiers: parse("modifiers").unwrap_or_default(),
                        vk: parse("key").unwrap_or_default(),
                    };
                }
            }
        }
        Some(settings)
    }

    pub fn load_or_default(path: &Path) -> (Self, Option<String>) {
        let (mut settings, previous_import) = match SettingsFile::read(path) {
            Ok(SettingsFile::Missing) => return (Self::default(), None),
            Ok(SettingsFile::Legacy { mut settings, .. }) => {
                let notice = settings
                    .sanitize()
                    .unwrap_or_else(|| "已读取旧版设置，最近两窗快捷键已禁用。".into());
                return (settings, Some(notice));
            }
            Ok(SettingsFile::Native {
                settings,
                previous_import,
            }) => (settings, previous_import),
            Ok(SettingsFile::Invalid(_)) | Err(_) => {
                let mut settings = Self {
                    drag_enabled: false,
                    ..Self::default()
                };
                settings.hotkeys.mru2.enabled = false;
                settings.hotkeys.screen_all.enabled = false;
                settings.hotkeys.undo.enabled = false;
                return (
                    settings,
                    Some("配置无法读取。已停用排布、撤销快捷键和拖动投放。".into()),
                );
            }
        };
        let notice = settings.sanitize();
        if previous_import
            && let Ok(SettingsFile::Legacy { settings: old, .. }) =
                SettingsFile::read(&backup_path(path, ".v1.bak"))
        {
            let mut binding = old.hotkeys.screen_select;
            if binding.enabled && !binding.combo.is_valid() {
                return (settings, Some("原本屏选窗快捷键无效，请重新绑定。".into()));
            }
            let conflict = binding.enabled
                && settings
                    .hotkeys
                    .duplicate_conflict(HotkeySlot::SelectScreen, binding.combo)
                    .is_some();
            binding.enabled &= !conflict;
            settings.hotkeys.screen_select = binding;
            if conflict {
                return (
                    settings,
                    Some("原本屏选窗快捷键已被占用，请重新绑定。".into()),
                );
            }
        }
        (settings, notice)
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
        let backup = match SettingsFile::read(path)? {
            SettingsFile::Legacy { original, .. } => Some((original, ".v1.bak")),
            SettingsFile::Invalid(original) => Some((original, ".invalid.bak")),
            SettingsFile::Missing | SettingsFile::Native { .. } => None,
        };
        if let Some((original, suffix)) = backup {
            use std::io::Write;
            let backup = backup_path(path, suffix);
            match fs::File::create_new(&backup) {
                Ok(mut f) => {
                    f.write_all(&original)?;
                    f.sync_all()?;
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::AlreadyExists
                        && fs::read(&backup)? == original => {}
                Err(e) => return Err(e),
            }
        }
        fs::write(&tmp, bytes)?;
        if let Err(err) = fs::rename(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
        Ok(())
    }
}

#[cfg(windows)]
pub(crate) fn preview_directory() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(if cfg!(feature = "panels-preview") {
            "PaneSet-Panels-Preview"
        } else {
            "PaneSet-Paper-Preview"
        })
}

#[cfg(all(windows, feature = "panels-preview"))]
pub(crate) fn preview_settings_source(target: &Path, explicit: bool) -> PathBuf {
    if !explicit && matches!(target.try_exists(), Ok(false)) {
        let previous = target.with_file_name("settings.json");
        if !matches!(previous.try_exists(), Ok(false)) {
            return previous;
        }
    }
    target.to_owned()
}

pub fn default_settings_path() -> PathBuf {
    if let Some(override_path) = std::env::var_os("PANESET_SETTINGS_PATH") {
        return PathBuf::from(override_path);
    }
    #[cfg(windows)]
    {
        if cfg!(feature = "panels-preview") {
            return preview_directory().join("settings-v2.json");
        }
        if cfg!(feature = "paper-preview") {
            return preview_directory().join("settings.json");
        }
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

    #[cfg(all(windows, feature = "panels-preview"))]
    #[test]
    fn preview_reads_previous_preferences_without_overwriting_them() {
        let dir = std::env::temp_dir().join(format!("paneset-profiles-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let old = dir.join("settings.json");
        let target = dir.join("settings-v2.json");
        let bytes = br#"{"drag_modifier":"ctrl-shift","gap_px":16}"#;
        fs::write(&old, bytes).unwrap();
        assert!(matches!(target.try_exists(), Ok(false)));
        assert_eq!(preview_settings_source(&target, true), target);
        let (defaults, _) = AppSettings::load_or_default(&target);
        assert_eq!(defaults.drag_modifier, DragModifier::Alt);
        let path = preview_settings_source(&target, false);
        assert_eq!(path, old);
        let (mut settings, warn) = AppSettings::load_or_default(&path);
        assert_eq!(warn, None);
        assert_eq!(settings.gap_px, 16);
        assert_eq!(settings.drag_modifier, DragModifier::CtrlShift);
        assert!(!settings.paper_white);
        settings.paper_white = true;
        settings.drag_modifier = DragModifier::AltWin;
        settings.save_atomic(&target).unwrap();
        assert_eq!(preview_settings_source(&target, false), target);
        let (loaded, warn) = AppSettings::load_or_default(&target);
        assert_eq!(warn, None);
        assert_eq!(loaded, settings);
        assert_eq!(loaded.resolved_theme(ThemeMode::Light), ThemeMode::Paper);
        assert_eq!(loaded.resolved_theme(ThemeMode::Dark), ThemeMode::Dark);
        fs::write(&target, "{").unwrap();
        let (broken, warn) = AppSettings::load_or_default(&preview_settings_source(&target, false));
        assert!(warn.is_some() && !broken.drag_enabled);
        assert_eq!(fs::read(&old).unwrap(), bytes);
        fs::remove_file(&old).unwrap();
        fs::remove_file(&target).unwrap();
        fs::remove_dir(&dir).unwrap();
    }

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
            drag_modifier: DragModifier::CtrlAltWin,
            transparency: Some(27),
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
        assert!(fallback.hotkeys.summon.enabled);
        assert!(!fallback.hotkeys.undo.enabled);
        assert!(!fallback.hotkeys.mru2.enabled);
        assert!(!fallback.hotkeys.screen_all.enabled);
        assert!(!fallback.drag_enabled);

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
            Some("打开窗口总览")
        );
        assert_eq!(cfg.duplicate_conflict(HotkeySlot::Undo, combo), None);
    }

    #[test]
    fn imports_windows_v1_without_reusing_the_select_screen_key() {
        let root = std::env::temp_dir().join(format!(
            "paneset-v1-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let path = root.join("settings.json");
        let original=br#"{"version":1,"theme":"Dark","dragModifiers":9,"shortcuts":{"Restore":null,"OpenPanel":{"modifiers":3,"key":65},"SelectScreen":{"modifiers":3,"key":50}}}"#;
        fs::write(&path, original).unwrap();
        let (s, notice) = AppSettings::load_or_default(&path);
        assert!(notice.is_some());
        assert_eq!(s.theme, ThemePreference::Dark);
        assert_eq!(s.drag_modifier, DragModifier::AltWin);
        assert_eq!(s.hotkeys.binding(HotkeySlot::ToggleHud).combo.vk, 65);
        assert!(!s.hotkeys.binding(HotkeySlot::Undo).enabled);
        assert!(!s.hotkeys.binding(HotkeySlot::ArrangeMru2).enabled);
        s.save_atomic(&path).unwrap();
        let backup = root.join("settings.json.v1.bak");
        assert_eq!(fs::read(&backup).unwrap(), original);
        assert_eq!(AppSettings::load_or_default(&path).0, s);
        fs::remove_file(path).unwrap();
        fs::remove_file(backup).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn custom_drag_modifiers_and_legacy_settings() {
        for combo in DragModifier::ALL {
            for bits in 0..16 {
                assert_eq!(
                    combo.matches_exact(bits & 2 != 0, bits & 1 != 0, bits & 4 != 0, bits & 8 != 0),
                    combo as u8 == bits
                );
            }
            let json = serde_json::to_string(&combo).unwrap();
            assert_eq!(serde_json::from_str::<DragModifier>(&json).unwrap(), combo);
            for key in DragModifier::KEYS {
                match combo.toggle(key) {
                    Some(next) => assert_eq!(next.toggle(key), Some(combo)),
                    None => assert_eq!(combo, key),
                }
            }
        }
        let mut old: AppSettings =
            serde_json::from_str(r#"{"drag_modifier":"ctrl-shift"}"#).unwrap();
        assert_eq!(old.drag_modifier, DragModifier::CtrlShift);
        assert_eq!(old.transparency, None);
        old.transparency = Some(255);
        old.sanitize();
        assert_eq!(old.transparency, Some(crate::theme::MAX_TRANSPARENCY));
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
