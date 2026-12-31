use super::*;
use crate::settings::{MOD_ALT_BIT, MOD_CTRL_BIT, MOD_SHIFT_BIT, MOD_WIN_BIT};
use crate::tray_popover::{PopoverCommand, WM_APP_POPOVER_ACTION};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_RETURN, VK_RMENU, VK_SPACE, VK_TAB};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum SettingsAction {
    Control(HitTarget),
    TogglePaperWhite,
    TrySelect,
    TryDrag,
    Zone(usize),
    Suggest(HotkeySlot, HotkeyCombo),
    ShowKeys,
}

impl From<HitTarget> for SettingsAction {
    fn from(value: HitTarget) -> Self {
        Self::Control(value)
    }
}

impl SettingsAction {
    pub(super) fn slot(self) -> Option<HotkeySlot> {
        match self {
            Self::Control(
                HitTarget::SettingsRecordHotkey(slot) | HitTarget::SettingsToggleHotkey(slot),
            )
            | Self::Suggest(slot, _) => Some(slot),
            _ => None,
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Practice {
    #[default]
    Off,
    Ready,
    Dragging,
    Placed(usize),
}

impl Practice {
    pub(super) fn dragging(self) -> bool {
        self == Self::Dragging
    }
}

struct Region {
    rect: DipRect,
    action: SettingsAction,
    shown: bool,
}

#[derive(Default)]
pub(super) struct HitMap {
    regions: Vec<Region>,
    body: Option<(usize, DipRect)>,
}

impl HitMap {
    pub(super) fn clear(&mut self) {
        self.regions.clear();
        self.body = None;
    }

    pub(super) fn push(&mut self, rect: DipRect, target: impl Into<SettingsAction>) {
        self.regions.push(Region {
            rect,
            action: target.into(),
            shown: true,
        });
    }

    pub(super) fn toggle(&mut self, rect: DipRect, slot: HotkeySlot, shown: bool) {
        self.regions.push(Region {
            rect,
            action: HitTarget::SettingsToggleHotkey(slot).into(),
            shown,
        });
    }

    pub(super) fn clip(&mut self, viewport: DipRect) {
        self.body = Some((self.regions.len(), viewport));
    }

    fn viewport(&self, i: usize) -> Option<DipRect> {
        self.body.filter(|(len, _)| i < *len).map(|(_, r)| r)
    }

    fn visible(&self, i: usize) -> Option<DipRect> {
        let region = &self.regions[i];
        if !region.shown {
            return None;
        }
        match self.viewport(i) {
            Some(body) => region.rect.intersect(body),
            None => Some(region.rect),
        }
    }

    pub(super) fn bounds_for(&self, target: impl Into<SettingsAction>) -> Option<DipRect> {
        let action = target.into();
        self.visible(self.regions.iter().position(|r| r.action == action)?)
    }

    pub(super) fn hit_test(&self, x: f32, y: f32) -> Option<SettingsAction> {
        self.regions
            .iter()
            .enumerate()
            .rev()
            .find(|(i, _)| self.visible(*i).is_some_and(|r| r.contains(x, y)))
            .map(|(_, r)| r.action)
    }

    fn next(
        &self,
        current: Option<SettingsAction>,
        backwards: bool,
    ) -> Option<(SettingsAction, f32)> {
        let n = self.regions.len();
        let at = self.regions.iter().position(|r| Some(r.action) == current);
        for step in 1..=n {
            let i = if backwards {
                (at.unwrap_or(0) + n - step) % n
            } else {
                (at.unwrap_or(n - 1) + step) % n
            };
            let region = &self.regions[i];
            if region.action == HitTarget::SettingsTransparency.into() {
                continue;
            }
            let mut delta = 0.;
            if let Some(body) = self.viewport(i) {
                delta = (region.rect.y - body.y - 4.).min(0.)
                    + (region.rect.bottom() - body.bottom() + 4.).max(0.);
            }
            return Some((region.action, delta));
        }
        None
    }
}

pub(super) fn keydown(
    hwnd: HWND,
    inner: &mut SettingsInner,
    vk: u32,
    repeat: bool,
    mods: u32,
) -> bool {
    let key = vk as u16;
    let accept = key == VK_RETURN.0 || key == VK_SPACE.0;
    if repeat && (accept || key == VK_ESCAPE.0 || inner.recording_slot.is_some()) {
        return true;
    }
    if inner.practice.dragging() {
        if key == VK_ESCAPE.0 {
            inner.practice = Practice::Ready;
            inner.inline_feedback = Some("已取消试拖".into());
            unsafe {
                let _ = ReleaseCapture();
            }
            render_settings(hwnd, inner);
        }
        return true;
    }
    if key == VK_TAB.0 && mods & !MOD_SHIFT_BIT == 0 {
        inner.recording_slot = None;
        inner.inline_feedback = None;
        inner.hovered = None;
        if let Some((focus, delta)) = inner.hit_map.next(inner.focus, mods == MOD_SHIFT_BIT) {
            inner.focus = Some(focus);
            inner.scroll = (inner.scroll + delta).clamp(0., inner.limit);
        }
        render_settings(hwnd, inner);
        return true;
    }
    if inner.recording_slot.is_some() {
        return try_capture_key(hwnd, inner, vk, mods);
    }
    if key == VK_ESCAPE.0 && inner.practice != Practice::Off {
        inner.practice = Practice::Off;
        inner.focus = Some(SettingsAction::TryDrag);
        inner.inline_feedback = None;
        render_settings(hwnd, inner);
        return true;
    }
    if key == VK_ESCAPE.0 {
        hide_settings_inner(hwnd, inner);
        return true;
    }
    if !accept {
        return false;
    }
    let Some(action) = inner.focus else {
        return false;
    };
    if inner.hit_map.bounds_for(action).is_none() {
        return true;
    }
    if matches!(action, SettingsAction::Zone(_)) {
        drop_sample(hwnd, inner, Some(action), mods);
        return true;
    }
    if mods != 0 {
        return false;
    }
    activate(hwnd, inner, action, true);
    true
}

pub(super) fn drop_sample(
    hwnd: HWND,
    inner: &mut SettingsInner,
    hit: Option<SettingsAction>,
    mods: u32,
) {
    let expected = inner.settings.drag_modifier;
    let matched = crate::drag_monitor::DragTemplateInput::matches_modifier(
        expected,
        mods & MOD_CTRL_BIT != 0,
        mods & MOD_ALT_BIT != 0,
        mods & MOD_SHIFT_BIT != 0,
        mods & MOD_WIN_BIT != 0,
        unsafe { GetKeyState(VK_RMENU.0 as i32) < 0 },
    );
    inner.practice = Practice::Ready;
    inner.inline_feedback = Some(match hit {
        Some(SettingsAction::Zone(i)) if matched => {
            inner.practice = Practice::Placed(i);
            if i == 0 {
                "示例窗口已放在左侧"
            } else {
                "示例窗口已放在右侧"
            }
            .into()
        }
        Some(SettingsAction::Zone(_)) => format!("请只按住 {}，先松开鼠标。", expected.label()),
        _ => "已取消试拖".into(),
    });
    render_settings(hwnd, inner);
}

pub(super) fn activate(
    hwnd: HWND,
    inner: &mut SettingsInner,
    action: SettingsAction,
    keyboard: bool,
) {
    use SettingsAction::*;
    inner.focus = keyboard.then_some(action);
    if keyboard {
        inner.hovered = None;
    }
    if !matches!(action, Control(_)) {
        inner.recording_slot = None;
    }
    match action {
        Control(target) => {
            if matches!(
                target,
                HitTarget::SettingsToggleDragEnabled | HitTarget::SettingsResetDefaults
            ) {
                inner.practice = Practice::Off;
            }
            if matches!(target, HitTarget::SettingsRecordHotkey(_)) {
                inner.focus = Some(action);
            }
            if target == HitTarget::SettingsFixPhotoshopUndo {
                inner.focus = Some(HitTarget::SettingsRecordHotkey(HotkeySlot::Undo).into());
            }
            handle_settings_click(hwnd, inner, target);
        }
        TogglePaperWhite => {
            inner.settings.paper_white = !inner.settings.paper_white;
            inner.inline_feedback = Some(
                if inner.settings.paper_white {
                    "浅色主题使用纸白"
                } else {
                    "浅色主题使用中性白"
                }
                .into(),
            );
            render_settings(hwnd, inner);
            notify_settings_changed(inner);
        }
        TrySelect => {
            let result = unsafe {
                PostMessageW(
                    Some(inner.host_hwnd),
                    WM_APP_POPOVER_ACTION,
                    WPARAM(PopoverCommand::SelectScreen as usize),
                    LPARAM(0),
                )
            };
            if result.is_ok() {
                hide_settings_inner(hwnd, inner);
            } else {
                inner.inline_feedback = Some("无法打开本屏选窗".into());
                render_settings(hwnd, inner);
            }
        }
        TryDrag => {
            inner.practice = if inner.practice == Practice::Off {
                Practice::Ready
            } else {
                Practice::Off
            };
            inner.inline_feedback = None;
            render_settings(hwnd, inner);
        }
        Suggest(slot, combo) => {
            inner.focus = Some(HitTarget::SettingsRecordHotkey(slot).into());
            record_combo(hwnd, inner, slot, combo);
        }
        ShowKeys => {
            inner.inline_feedback = Some(
                "Ctrl+F 搜索，按字母选窗，Shift+Enter 继续，Alt 查看快捷键，Enter 排布，Esc 取消"
                    .into(),
            );
            render_settings(hwnd, inner);
        }
        Zone(_) => {}
    }
}
