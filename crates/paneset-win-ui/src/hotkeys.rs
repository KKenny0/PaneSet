use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
    VK_LBUTTON, VK_RBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};

use crate::settings::{HotkeyConfig, HotkeySlot};
use crate::state::HotkeyConflict;

pub struct HotkeyManager {
    hwnd: HWND,
    registered: Vec<HotkeySlot>,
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
                Ok(()) => self.registered.push(slot),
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

    pub fn registered_count(&self) -> usize {
        self.registered.len()
    }

    pub fn unregister_all(&mut self) {
        for slot in self.registered.drain(..) {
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
    let vk = if mouse_buttons_swapped() {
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
