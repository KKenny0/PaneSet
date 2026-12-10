use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
    VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};

use crate::state::HotkeyConflict;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyAction {
    ToggleHud = 1,
    ArrangeMru2 = 2,
    ArrangeScreen = 3,
    Undo = 4,
}

impl HotkeyAction {
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            1 => Some(Self::ToggleHud),
            2 => Some(Self::ArrangeMru2),
            3 => Some(Self::ArrangeScreen),
            4 => Some(Self::Undo),
            _ => None,
        }
    }

    pub fn spec(self) -> HotkeySpec {
        match self {
            Self::ToggleHud => HotkeySpec {
                action: self,
                label: "窗口总览 HUD",
                shortcut: "Ctrl+Alt+Space",
                modifiers: MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                vk: VK_SPACE.0 as u32,
            },
            Self::ArrangeMru2 => HotkeySpec {
                action: self,
                label: "MRU 并排最近 2 窗",
                shortcut: "Ctrl+Alt+2",
                modifiers: MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                vk: b'2' as u32,
            },
            Self::ArrangeScreen => HotkeySpec {
                action: self,
                label: "本屏全部排布",
                shortcut: "Ctrl+Alt+1",
                modifiers: MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                vk: b'1' as u32,
            },
            Self::Undo => HotkeySpec {
                action: self,
                label: "撤销上一步",
                shortcut: "Ctrl+Alt+Z",
                modifiers: MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                vk: b'Z' as u32,
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HotkeySpec {
    pub action: HotkeyAction,
    pub label: &'static str,
    pub shortcut: &'static str,
    pub modifiers: HOT_KEY_MODIFIERS,
    pub vk: u32,
}

const DEFAULT_ACTIONS: [HotkeyAction; 4] = [
    HotkeyAction::ToggleHud,
    HotkeyAction::ArrangeMru2,
    HotkeyAction::ArrangeScreen,
    HotkeyAction::Undo,
];

pub struct HotkeyManager {
    hwnd: HWND,
    registered: Vec<HotkeyAction>,
    conflicts: Vec<HotkeyConflict>,
}

impl HotkeyManager {
    pub fn register_defaults(hwnd: HWND) -> Self {
        let mut registered = Vec::with_capacity(DEFAULT_ACTIONS.len());
        let mut conflicts = Vec::new();
        for action in DEFAULT_ACTIONS {
            let spec = action.spec();
            let result =
                unsafe { RegisterHotKey(Some(hwnd), action as i32, spec.modifiers, spec.vk) };
            match result {
                Ok(()) => registered.push(action),
                Err(err) => {
                    conflicts.push(HotkeyConflict {
                        action_label: spec.label.into(),
                        shortcut: spec.shortcut.into(),
                        reason: format!("已被其他程序占用 ({})", err.code()),
                    });
                }
            }
        }
        Self {
            hwnd,
            registered,
            conflicts,
        }
    }

    pub fn conflicts(&self) -> &[HotkeyConflict] {
        &self.conflicts
    }

    pub fn registered_count(&self) -> usize {
        self.registered.len()
    }

    pub fn unregister_all(&mut self) {
        for action in self.registered.drain(..) {
            unsafe {
                let _ = UnregisterHotKey(Some(self.hwnd), action as i32);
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
