use super::*;
use crate::settings::{HotkeyCombo, MOD_ALT_BIT, MOD_CTRL_BIT, MOD_SHIFT_BIT};

use crate::settings::DragModifier;

fn other_drag() -> Option<DragModifier> {
    unsafe { FindWindowW(w!("PaneSetAppHostWindow"), None) }.ok()?;
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let prefs = std::fs::read(local.join("PaneSet").join("settings.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .unwrap_or_default();
    if prefs["drag_enabled"].as_bool() == Some(false) {
        return None;
    }
    Some(serde_json::from_value(prefs["drag_modifier"].clone()).unwrap_or(DragModifier::Shift))
}

pub(super) fn drag_in_use(settings: &AppSettings) -> bool {
    settings.drag_enabled && other_drag() == Some(settings.drag_modifier)
}

pub(super) fn drag_hotkey(combo: HotkeyCombo, settings: &AppSettings) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        GUI_INMOVESIZE, GUITHREADINFO, GetGUIThreadInfo,
    };
    if !settings.drag_enabled || !crate::hotkeys::logical_primary_button_down() {
        return false;
    }
    if combo.modifiers == settings.drag_modifier as u32
        && matches!(combo.vk, 0x31..=0x36 | 0x61..=0x66)
    {
        return true;
    }
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetGUIThreadInfo(0, &mut info).is_ok() && info.flags.contains(GUI_INMOVESIZE) }
}

pub(super) fn show_on_launch(options: &AppOptions) -> bool {
    let flags: Vec<_> = std::env::args_os().skip(1).collect();
    !flags.iter().any(|arg| arg == "--background")
        && (options.mutex_name.is_none() || flags.into_iter().any(|arg| arg == "--show"))
}

pub(super) fn initial_keys(
    hwnd: HWND,
    settings: &mut AppSettings,
    first_use: bool,
) -> (HotkeyManager, Option<HudNotice>) {
    let mut manager = HotkeyManager::register_from_config(hwnd, &settings.hotkeys);
    let mut alternatives = Vec::new();
    let mut caution = None;
    if settings.drag_enabled
        && let Some(existing) = other_drag()
    {
        if existing == settings.drag_modifier {
            if first_use {
                settings.drag_modifier = if existing.contains(DragModifier::Ctrl) {
                    DragModifier::Alt
                } else {
                    DragModifier::Ctrl
                };
                alternatives.push(format!("拖动 {}", settings.drag_modifier.label()));
            } else {
                caution = Some(format!(
                    "另一版本正在使用 {} 拖动，请更改预览版拖动键",
                    existing.label()
                ));
            }
        } else if settings.drag_modifier as u8 & existing as u8 == existing as u8 {
            caution = Some(format!(
                "另一版本正在使用 {}，按 Esc 取消拖动",
                existing.label()
            ));
        }
    }
    if first_use && !manager.conflicts().is_empty() {
        let old = settings.hotkeys.clone();
        for slot in HotkeySlot::ALL {
            if !manager
                .conflicts()
                .iter()
                .any(|c| c.action_label == slot.label())
            {
                continue;
            }
            let vk = old.binding(slot).combo.vk;
            let mods = MOD_CTRL_BIT | MOD_ALT_BIT | MOD_SHIFT_BIT;
            let fallback = HotkeyCombo::new(mods, vk);
            if settings
                .hotkeys
                .duplicate_conflict(slot, fallback)
                .is_none()
            {
                settings.hotkeys.binding_mut(slot).combo = fallback;
            }
        }
        manager.rebind(&settings.hotkeys);
        for slot in HotkeySlot::ALL {
            let binding = settings.hotkeys.binding(slot);
            if binding != old.binding(slot)
                && !manager
                    .conflicts()
                    .iter()
                    .any(|c| c.action_label == slot.label())
            {
                alternatives.push(format!("{} {}", slot.label(), binding.display_label()));
            }
        }
    }
    let notice = if !manager.conflicts().is_empty() {
        let keys = manager
            .conflicts()
            .iter()
            .map(|c| c.shortcut.as_str())
            .collect::<Vec<_>>()
            .join("、");
        Some(HudNotice {
            severity: NoticeSeverity::Warning,
            text: format!("{keys} 已被占用，按 Ctrl+, 重新设置"),
        })
    } else if !alternatives.is_empty() {
        Some(HudNotice {
            severity: NoticeSeverity::Info,
            text: format!("预览版已避开占用的快捷键   {}", alternatives.join("   ")),
        })
    } else {
        None
    };
    let notice = if let Some(text) = caution {
        Some(HudNotice {
            severity: NoticeSeverity::Warning,
            text: notice.map_or_else(|| text.clone(), |n| format!("{text}   {}", n.text)),
        })
    } else {
        notice
    };
    (manager, notice)
}

impl HostApp {
    pub(super) fn result_toast(&self, display: Option<DisplayId>, undoable: bool) {
        let Some(notice) = &self.last_notice else {
            return;
        };
        let Some(monitor) = display.or_else(cursor_display_id) else {
            return;
        };
        let monitor =
            windows::Win32::Graphics::Gdi::HMONITOR(monitor.0 as usize as *mut core::ffi::c_void);
        let mut info = windows::Win32::Graphics::Gdi::MONITORINFO {
            cbSize: size_of::<windows::Win32::Graphics::Gdi::MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut dx = 96;
        let mut dy = 96;
        unsafe {
            if !windows::Win32::Graphics::Gdi::GetMonitorInfoW(monitor, &mut info).as_bool() {
                return;
            }
            use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        }
        let shortcut = if undoable && notice.severity == NoticeSeverity::Info {
            self.undo_shortcut()
        } else {
            String::new()
        };
        self.undo_toast.show(
            crate::d2d::rect_to_protocol(info.rcWork),
            dx,
            notice.text.clone(),
            shortcut,
        );
    }
}
