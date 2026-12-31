use super::{
    CARD_GAP_DIP, FocusZone, HitTarget, HudInner, HudNotice, NoticeSeverity, Surface1State,
    WindowScope, columns, ensure_focused_card_visible, handle_hud_click, hide_hud_inner,
    render_and_sync_hud,
};
use crate::{
    ime_input::{SearchAction, SearchKey},
    settings::{MOD_ALT_BIT, MOD_CTRL_BIT, MOD_SHIFT_BIT, modifier_bits},
};
use paneset_protocol::ArrangementKind;
use windows::Win32::{
    Foundation::{HWND, LPARAM},
    UI::Input::KeyboardAndMouse::*,
};

fn letters(cols: usize) -> &'static [u8] {
    if !cfg!(feature = "paper-ui") {
        return &[];
    }
    match cols {
        #[cfg(feature = "panels-preview")]
        1 => b"QAZ",
        2 => b"QWASZX",
        #[cfg(feature = "panels-preview")]
        3 => b"QWEASDZXC",
        #[cfg(not(feature = "panels-preview"))]
        3 => b"QWEASD",
        _ => b"QWERASDF",
    }
}

pub(super) fn key_for_cell(cols: usize, index: usize, scroll: f32, height: f32) -> Option<u8> {
    let first_row = (scroll / (height + CARD_GAP_DIP)).ceil() as usize;
    letters(cols)
        .get(index.checked_sub(first_row * cols)?)
        .copied()
}

fn modifiers() -> u32 {
    let pressed = |key: VIRTUAL_KEY| unsafe { GetKeyState(i32::from(key.0)) < 0 };
    modifier_bits(
        pressed(VK_CONTROL),
        pressed(VK_MENU),
        pressed(VK_SHIFT),
        pressed(VK_LWIN) || pressed(VK_RWIN),
    )
}

#[cfg(feature = "paper-ui")]
pub(super) fn alt_guide(state: &Surface1State) -> bool {
    !state.search.is_composing() && !state.stage_controls() && modifiers() == MOD_ALT_BIT
}

fn feedback(state: &mut Surface1State, text: &str) {
    state.notice = Some(HudNotice {
        severity: NoticeSeverity::Info,
        text: text.to_owned(),
    });
}

fn toggle_and_search(state: &mut Surface1State) {
    if state.focus_zone != FocusZone::Grid && state.search.committed().trim().is_empty() {
        feedback(state, "先输入窗口标题或应用名称");
        return;
    }
    let Some(index) = state.focused_candidate() else {
        feedback(state, "没有匹配的窗口，请更换关键词");
        return;
    };
    let before = state.order_of(index);
    state.toggle_candidate(index);
    if before != state.order_of(index) {
        state.search.clear();
        state.search_changed();
    }
}

fn alt_target(state: &mut Surface1State, key: VIRTUAL_KEY) -> Option<HitTarget> {
    Some(match key {
        VK_0 => HitTarget::LayoutKind(ArrangementKind::Automatic),
        VK_1 => HitTarget::LayoutKind(ArrangementKind::Columns),
        VK_2 => HitTarget::LayoutKind(ArrangementKind::MainAndOthers),
        VK_3 => HitTarget::LayoutKind(ArrangementKind::Grid),
        VK_S => HitTarget::RotateSelected,
        VK_G => HitTarget::ToggleLiveGroup,
        #[cfg(feature = "panels-preview")]
        VK_R => HitTarget::BeginReplacement,
        VK_L => HitTarget::Scope(match state.scope {
            WindowScope::AllScreens => WindowScope::TargetScreen,
            WindowScope::TargetScreen => WindowScope::AllScreens,
        }),
        VK_M => {
            let i = state
                .displays
                .iter()
                .position(|d| d.id == state.target_display)?;
            HitTarget::DisplayTile(state.displays[(i + 1) % state.displays.len()].id)
        }
        VK_UP | VK_DOWN => {
            let Some(idx) = state
                .focused_candidate()
                .filter(|&i| state.order_of(i).is_some())
            else {
                feedback(state, "先勾选当前窗口，再调整顺序");
                return None;
            };
            HitTarget::MoveSelected(idx, if key == VK_UP { -1 } else { 1 })
        }
        _ => return None,
    })
}

pub(super) fn key_down(hwnd: HWND, inner: &mut HudInner, vk: u16, lparam: LPARAM) -> bool {
    let repeated = (lparam.0 & (1 << 30)) != 0;
    handle_key(hwnd, inner, VIRTUAL_KEY(vk), modifiers(), repeated)
}

pub(super) fn handle_key(
    hwnd: HWND,
    inner: &mut HudInner,
    key: VIRTUAL_KEY,
    mods: u32,
    repeated: bool,
) -> bool {
    let Some(state) = inner.state.as_mut() else {
        return false;
    };
    if key == VK_PROCESSKEY || state.search.is_composing() || !inner.visible {
        return false;
    }
    if state.stage_controls() {
        if (mods, key) == (0, VK_ESCAPE) {
            hide_hud_inner(hwnd, inner);
        }
        return true;
    }
    if repeated
        && !matches!(
            (mods, key),
            (0, VK_BACK | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN)
        )
    {
        return false;
    }
    #[cfg(feature = "panels-preview")]
    if let Some(choices) = &state.replacement {
        let n = choices.targets.len();
        let current = choices.selected;
        let choice = match (mods, key) {
            (0, VK_ESCAPE) | (MOD_ALT_BIT, VK_R) => HitTarget::CancelReplacement,
            (0, VK_RETURN) => HitTarget::ConfirmReplacement,
            (0, VK_LEFT | VK_UP) => HitTarget::SelectReplacement((current + n - 1) % n),
            (0, VK_RIGHT | VK_DOWN) => HitTarget::SelectReplacement((current + 1) % n),
            (0, k) if (VK_1.0..=VK_9.0).contains(&k.0) => {
                HitTarget::SelectReplacement((k.0 - VK_1.0) as usize)
            }
            (0, k) if (VK_NUMPAD1.0..=VK_NUMPAD9.0).contains(&k.0) => {
                HitTarget::SelectReplacement((k.0 - VK_NUMPAD1.0) as usize)
            }
            _ => return true,
        };
        handle_hud_click(hwnd, inner, choice);
        return true;
    }
    let viewport = inner.cards_viewport_dip;
    let cols = columns(viewport.w);
    state.hovered = None;
    let target = match (mods, key) {
        #[cfg(feature = "panels-preview")]
        (MOD_CTRL_BIT, VK_Z) if state.focus_zone == FocusZone::Grid || state.search.is_empty() => {
            if state.undo_selection() {
                ensure_focused_card_visible(state, viewport);
            } else {
                feedback(state, "没有可撤销的选择");
            }
            None
        }
        (MOD_CTRL_BIT, VK_F) => Some(HitTarget::SearchBox),
        (MOD_CTRL_BIT, VK_OEM_COMMA) => Some(HitTarget::OpenSettings),
        (MOD_CTRL_BIT, VK_RETURN) if state.can_quick_arrange() => Some(HitTarget::MruQuick(2)),
        (MOD_CTRL_BIT, VK_RETURN) => {
            feedback(state, "已保留本次选择。按 Enter 确认排布");
            None
        }
        (MOD_SHIFT_BIT, VK_RETURN) => {
            toggle_and_search(state);
            None
        }
        (MOD_ALT_BIT, key) => {
            let action = alt_target(state, key);
            if action.is_none() && !matches!(key, VK_UP | VK_DOWN) {
                return false;
            }
            action
        }
        (0, VK_ESCAPE) if state.focus_zone == FocusZone::Search || !state.search.is_empty() => {
            state.search.clear();
            state.search_changed();
            state.focus_zone = FocusZone::Grid;
            None
        }
        (0, VK_ESCAPE) => Some(HitTarget::CloseHud),
        #[cfg(feature = "panels-preview")]
        (0, VK_RETURN) if state.replacement_source().is_some() => Some(HitTarget::BeginReplacement),
        (0, VK_RETURN) => Some(HitTarget::CommitArrange),
        (0, VK_BACK) => {
            if state.search.on_key(SearchKey::Backspace) != SearchAction::Changed {
                return true;
            }
            state.search_changed();
            None
        }
        (0, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) => {
            if state.focus_zone == FocusZone::Initial {
                state.focus_zone = FocusZone::Grid;
            }
            if state.focus_zone == FocusZone::Search && key != VK_DOWN {
                return false;
            }
            let delta = match key {
                VK_LEFT => -1,
                VK_RIGHT => 1,
                VK_UP => -(cols as isize),
                _ => cols as isize,
            };
            #[cfg(feature = "panels-preview")]
            super::panels_preview::clear_hint(state);
            state.navigate_grid(delta);
            ensure_focused_card_visible(state, viewport);
            None
        }
        (0, VK_SPACE) if state.focus_zone != FocusZone::Search => {
            state.focus_zone = FocusZone::Grid;
            ensure_focused_card_visible(state, viewport);
            state.toggle_focused();
            None
        }
        (0, _)
            if state.focus_zone == FocusZone::Grid
                && reserved_letter(cols, &inner.badges, key.0 as u8) =>
        {
            let Some(index) = inner.badges.candidate_for_key(key.0 as u8) else {
                return true;
            };
            Some(HitTarget::CandidateCard(index))
        }
        _ => return false,
    };
    if let Some(action) = target {
        handle_hud_click(hwnd, inner, action);
    } else {
        render_and_sync_hud(hwnd, inner);
    }
    true
}

fn reserved_letter(cols: usize, _badges: &crate::badges::BadgeLayer, key: u8) -> bool {
    #[cfg(feature = "panels-preview")]
    if cols == 3 && b"ZXC".contains(&key) {
        return _badges.candidate_for_key(key).is_some();
    }
    letters(cols).contains(&key)
}

pub(super) fn character(hwnd: HWND, inner: &mut HudInner, ch: char) {
    let Some(state) = inner.state.as_mut() else {
        return;
    };
    #[cfg(feature = "panels-preview")]
    if state.replacement.is_some() {
        return;
    }
    if ch.is_control() || state.stage_controls() || !inner.visible {
        return;
    }
    if state.focus_zone == FocusZone::Grid
        && ch.is_ascii()
        && (ch == ' '
            || reserved_letter(
                columns(inner.cards_viewport_dip.w),
                &inner.badges,
                ch.to_ascii_uppercase() as u8,
            ))
    {
        return;
    }
    if state.search.on_char(ch) {
        state.search_changed();
        render_and_sync_hud(hwnd, inner);
    }
}
