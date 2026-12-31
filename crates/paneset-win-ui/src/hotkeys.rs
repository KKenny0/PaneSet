use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetActiveWindow, GetAsyncKeyState, GetFocus, HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey,
    SetFocus, UnregisterHotKey, VK_LBUTTON, VK_RBUTTON, VK_RMENU,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_SWAPBUTTON, SetForegroundWindow,
};

use crate::settings::{HotkeyCombo, HotkeyConfig, HotkeySlot};
use crate::state::HotkeyConflict;

pub(crate) fn focus_keyboard_window(hwnd: HWND) {
    unsafe {
        let _ = SetForegroundWindow(hwnd);
        if GetActiveWindow() == hwnd && GetFocus().0.is_null() {
            let _ = SetFocus(Some(hwnd));
        }
    }
}

pub(crate) fn shortcut_label(
    config: &HotkeyConfig,
    conflicts: &[HotkeyConflict],
    slot: HotkeySlot,
) -> String {
    if conflicts.iter().any(|c| c.action_label == slot.label()) {
        return "注册失败".into();
    }
    config.binding(slot).display_label()
}

pub struct HotkeyManager {
    hwnd: HWND,
    registered: Vec<(HotkeySlot, HotkeyCombo)>,
    conflicts: Vec<HotkeyConflict>,
}

impl HotkeyManager {
    pub fn register_from_config(hwnd: HWND, config: &HotkeyConfig) -> Self {
        let mut mgr = Self {
            hwnd,
            registered: Vec::with_capacity(HotkeySlot::ALL.len()),
            conflicts: Vec::new(),
        };
        mgr.rebind(config);
        mgr
    }

    pub fn rebind(&mut self, config: &HotkeyConfig) {
        self.unregister_all();
        self.conflicts.clear();
        for slot in HotkeySlot::ALL {
            let binding = config.binding(slot);
            if !binding.enabled || !binding.combo.is_valid() {
                continue;
            }
            let modifiers = HOT_KEY_MODIFIERS(binding.combo.modifiers) | MOD_NOREPEAT;
            let result = unsafe {
                RegisterHotKey(Some(self.hwnd), slot as i32, modifiers, binding.combo.vk)
            };
            match result {
                Ok(()) => self.registered.push((slot, binding.combo)),
                Err(err) => {
                    self.conflicts.push(HotkeyConflict {
                        action_label: slot.label().into(),
                        shortcut: binding.combo.format_label(),
                        reason: format!("已被其他程序占用 ({})", err.code()),
                    });
                }
            }
        }
    }

    pub fn conflicts(&self) -> &[HotkeyConflict] {
        &self.conflicts
    }

    pub fn conflict_for(&self, slot: HotkeySlot) -> Option<&HotkeyConflict> {
        let label = slot.label();
        self.conflicts.iter().find(|c| c.action_label == label)
    }

    pub fn resolve(&self, id: i32, packed: u32) -> Option<HotkeySlot> {
        let modifiers = (packed & 0xffff) & !MOD_NOREPEAT.0;
        let ctrl_alt = crate::settings::MOD_CTRL_BIT | crate::settings::MOD_ALT_BIT;
        if packed & ctrl_alt == ctrl_alt && unsafe { GetAsyncKeyState(VK_RMENU.0 as i32) } < 0 {
            return None;
        }
        self.registered.iter().find_map(|&(slot, combo)| {
            (slot as i32 == id && combo.modifiers == modifiers && combo.vk == packed >> 16)
                .then_some(slot)
        })
    }

    pub fn registered_count(&self) -> usize {
        self.registered.len()
    }

    pub fn unregister_all(&mut self) {
        for (slot, _) in self.registered.drain(..) {
            unsafe {
                let _ = UnregisterHotKey(Some(self.hwnd), slot as i32);
            }
        }
    }
}

impl Drop for HotkeyManager {
    fn drop(&mut self) {
        self.unregister_all();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogicalMouseButton {
    Primary,
    Secondary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhysicalMouseButton {
    Left,
    Right,
}

pub fn mouse_buttons_swapped() -> bool {
    unsafe { GetSystemMetrics(SM_SWAPBUTTON) != 0 }
}

pub fn logical_primary_button_down() -> bool {
    let vk = if map_physical_button(PhysicalMouseButton::Right, mouse_buttons_swapped())
        == LogicalMouseButton::Primary
    {
        VK_RBUTTON.0 as i32
    } else {
        VK_LBUTTON.0 as i32
    };
    (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
}

pub fn map_physical_button(button: PhysicalMouseButton, swapped: bool) -> LogicalMouseButton {
    match (button, swapped) {
        (PhysicalMouseButton::Left, false) | (PhysicalMouseButton::Right, true) => {
            LogicalMouseButton::Primary
        }
        (PhysicalMouseButton::Right, false) | (PhysicalMouseButton::Left, true) => {
            LogicalMouseButton::Secondary
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_mouse_button_honors_sm_swapbutton() {
        assert_eq!(
            map_physical_button(PhysicalMouseButton::Left, false),
            LogicalMouseButton::Primary
        );
        assert_eq!(
            map_physical_button(PhysicalMouseButton::Left, true),
            LogicalMouseButton::Secondary
        );
        assert_eq!(
            map_physical_button(PhysicalMouseButton::Right, true),
            LogicalMouseButton::Primary
        );
    }
}
