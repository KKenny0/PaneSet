use super::*;
use crate::panels::Relation;
use crate::panels::corner;
use crate::settings_window::controls::{Keycaps, brand, lines, scroll_thumb, workspace};
use HitTarget::*;
use paneset_protocol::ArrangementKind;

const ACTIONS: [(HotkeySlot, HitTarget); 5] = [
    (HotkeySlot::SelectScreen, TraySelectScreen),
    (HotkeySlot::ToggleHud, TraySummonHud),
    (HotkeySlot::ArrangeScreen, TrayArrangeScreen),
    (HotkeySlot::ArrangeMru2, TrayMru2),
    (HotkeySlot::Undo, TrayUndoLatest),
];
const FOOTER: [(HitTarget, &str); 3] = [
    (TrayOpenSettings, "设置"),
    (TrayRefresh, "刷新"),
    (TrayQuit, "退出"),
];
const HEADER_H: f32 = 58.;
const FOOTER_H: f32 = 60.;
const ENTRY_H: f32 = 54.;

fn conflict(state: &TrayPopoverState, slot: HotkeySlot) -> bool {
    state
        .hotkey_conflicts
        .iter()
        .any(|c| c.action_label == slot.label())
}

#[derive(Default, Clone, Copy)]
pub(super) struct QuickRows {
    notice: f32,
    heights: [f32; ACTIONS.len()],
}

impl QuickRows {
    pub(super) fn measure(state: &TrayPopoverState, ctx: &GraphicsContext, w: f32) -> Self {
        let notice = state.last_notice.as_ref().map_or(0., |n| {
            lines(ctx, &n.text, TextStyle::Caption, w - 56.).len() as f32 * 19. + 20.
        });
        let heights = ACTIONS.map(|(slot, _)| {
            let b = state.hotkeys.binding(slot);
            let shortcut = if b.enabled {
                Keycaps::new(ctx, &b.combo.format_label()).width
            } else {
                48.
            };
            let label = ctx.measure_text_width(slot.label(), TextStyle::BodyMedium, 400.);
            if shortcut + label + 90. > w || conflict(state, slot) {
                68.
            } else {
                42.
            }
        });
        Self { notice, heights }
    }

    fn actions_top(self, state: &TrayPopoverState) -> f32 {
        if state.hotkey_conflicts.is_empty() {
            10.
        } else {
            46.
        }
    }
    fn actions_height(self, state: &TrayPopoverState) -> f32 {
        self.actions_top(state) + self.heights.iter().sum::<f32>() + 10.
    }
    fn history_top(self, state: &TrayPopoverState) -> f32 {
        self.actions_height(state) + 8. + self.notice
    }
}

pub(super) fn compute_popover_height(state: &TrayPopoverState, quick: QuickRows) -> f32 {
    let history = if state.snapshots.is_empty() {
        40.
    } else {
        ENTRY_H * state.snapshots.len() as f32
    };
    HEADER_H + quick.history_top(state) + 44. + history + 10. + FOOTER_H
}

pub(super) fn paint_popover(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    backdrop: BackdropKind,
    state: &TrayPopoverState,
    hits: &mut HitMap,
    scroll: f32,
    quick: QuickRows,
) {
    workspace(p, pal, pal.rail_bg.with_alpha(pal.hud_fill(backdrop).a));
    let bounds = p.bounds_dip;
    let header = DipRect::new(20., 0., bounds.w - 40., HEADER_H);
    brand(p, pal, header);
    let (status, ink) = if state.status.is_some() {
        ("运行中", pal.accent)
    } else {
        ("未连接", pal.amber)
    };
    p.draw_text(
        status,
        header,
        TextStyle::SmallMedium,
        ink,
        TextAlign::Right,
        true,
    );
    if bounds.w >= 310. {
        p.fill_capsule(
            DipRect::new(header.right() - 55., header.h / 2. - 3., 6., 6.),
            ink,
        );
    }
    let viewport = DipRect::new(
        12.,
        HEADER_H,
        bounds.w - 24.,
        (bounds.h - HEADER_H - FOOTER_H).max(1.),
    );
    let top = HEADER_H - scroll;
    let action = DipRect::new(viewport.x, top, viewport.w, quick.actions_height(state));
    let history_y = action.bottom() + 8.;
    let height = compute_popover_height(state, quick);
    let history = DipRect::new(
        action.x,
        history_y,
        action.w,
        height - scroll - FOOTER_H - history_y,
    );
    p.push_clip(viewport);
    p.fill_rounded_rect(action, corner::PANEL, pal.hud_bg_solid);
    p.fill_rounded_rect(history, corner::PANEL, pal.hud_bg_solid);
    p.panel_joint(action, history, Relation::Child, pal.hud_bg_solid);
    if !state.hotkey_conflicts.is_empty() {
        let note = DipRect::new(action.x + 10., top + 10., action.w - 20., 32.);
        p.fill_rounded_rect(note, corner::CONTROL, pal.amber_soft);
        p.draw_text(
            "快捷键冲突，可直接点击下方操作",
            note,
            TextStyle::Caption,
            pal.amber,
            TextAlign::Center,
            true,
        );
    }
    let mut y = top + quick.actions_top(state);
    for (idx, (slot, target)) in ACTIONS.into_iter().enumerate() {
        let h = quick.heights[idx];
        let row = DipRect::new(action.x + 8., y, action.w - 16., h);
        y += h;
        let selected = state.hovered == Some(target);
        if matches!(target, TrayArrangeScreen | TrayUndoLatest)
            && !selected
            && state.hovered != Some(ACTIONS[idx - 1].1)
        {
            p.draw_line(
                row.x + 10.,
                row.y,
                row.right() - 10.,
                row.y,
                p.one_px(),
                pal.divider,
            );
        }
        if selected {
            p.fill_rounded_rect(row, corner::CONTROL, pal.accent_soft);
        }
        let ink = if selected {
            pal.accent_strong
        } else {
            pal.ink_primary
        };
        let inner = row.inset(10., 0.);
        let stacked = h > 42.;
        let label = if stacked {
            inner.split_top(34., 0.).0
        } else {
            inner
        };
        let icon = DipRect::new(label.x, label.y + (label.h - 16.) / 2., 16., 16.);
        match slot {
            HotkeySlot::SelectScreen => {
                p.stroke_rounded_rect(icon.split_top(12., 0.).0, corner::SYMBOL, 1.25, ink);
                p.draw_line(
                    icon.x + 8.,
                    icon.y + 12.,
                    icon.x + 8.,
                    icon.y + 15.,
                    1.2,
                    ink,
                );
                p.draw_line(
                    icon.x + 4.,
                    icon.y + 15.,
                    icon.x + 12.,
                    icon.y + 15.,
                    1.2,
                    ink,
                );
            }
            HotkeySlot::ToggleHud => {
                p.stroke_rounded_rect(
                    DipRect::new(icon.x, icon.y + 5., 11., 10.),
                    corner::SYMBOL,
                    1.2,
                    ink,
                );
                p.stroke_rounded_rect(
                    DipRect::new(icon.x + 5., icon.y, 11., 10.),
                    corner::SYMBOL,
                    1.2,
                    ink,
                );
            }
            HotkeySlot::Undo => p.draw_icon_undo(icon, ink),
            HotkeySlot::ArrangeMru2 => p.draw_layout_glyph(icon, ArrangementKind::Columns, ink),
            HotkeySlot::ArrangeScreen => p.draw_layout_glyph(icon, ArrangementKind::Grid, ink),
        }
        p.draw_text(
            slot.label(),
            label.split_left(26., 0.).1,
            TextStyle::BodyMedium,
            ink,
            TextAlign::Left,
            true,
        );
        let conflict = conflict(state, slot);
        if conflict {
            p.draw_text(
                "注册失败",
                label,
                TextStyle::Caption,
                pal.crimson,
                TextAlign::Right,
                true,
            );
        }
        let keys = if stacked {
            inner.split_bottom(36., 0.).1.inset(0., 4.)
        } else {
            inner
        };
        let b = state.hotkeys.binding(slot);
        if b.enabled {
            Keycaps::new(p.ctx, &b.combo.format_label()).draw(
                p,
                pal,
                keys,
                if conflict { pal.crimson } else { pal.kbd_ink },
            );
        } else {
            p.draw_text(
                "已禁用",
                keys,
                TextStyle::Caption,
                pal.ink_secondary,
                TextAlign::Right,
                true,
            );
        }
        hits.push(row, target);
    }
    if let Some(n) = &state.last_notice {
        let (bg, fg) = match n.severity {
            NoticeSeverity::Info => (pal.accent_soft, pal.accent_strong),
            NoticeSeverity::Warning => (pal.amber_soft, pal.amber),
            NoticeSeverity::Error => (pal.crimson_soft, pal.crimson),
        };
        let note = DipRect::new(
            history.x + 8.,
            history.y + 8.,
            history.w - 16.,
            quick.notice - 6.,
        );
        p.fill_rounded_rect(note, corner::CONTROL, bg);
        let mut text = DipRect::new(note.x + 8., note.y + 7., note.w - 16., 19.);
        for line in lines(p.ctx, &n.text, TextStyle::Caption, text.w) {
            p.draw_text(line, text, TextStyle::Caption, fg, TextAlign::Left, true);
            text.y += 19.;
        }
    }
    let title = DipRect::new(
        history.x + 18.,
        history.y + quick.notice,
        history.w - 36.,
        44.,
    );
    p.draw_text(
        "恢复窗口",
        title,
        TextStyle::BodySemiBold,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    p.draw_text(
        &format!("{} 条记录", state.snapshots.len()),
        title,
        TextStyle::Caption,
        pal.ink_secondary,
        TextAlign::Right,
        true,
    );
    if state.snapshots.is_empty() {
        let row = DipRect::new(title.x, title.bottom(), title.w, 36.);
        p.draw_text(
            "暂无排布记录",
            row,
            TextStyle::Small,
            pal.ink_secondary,
            TextAlign::Left,
            true,
        );
    }
    let titles =
        crate::d2d::titles::Titles::new(state.snapshots.iter().map(|s| ("", s.label.as_str())));
    for (idx, snap) in state.snapshots.iter().enumerate() {
        let row = DipRect::new(
            history.x + 8.,
            title.bottom() + idx as f32 * ENTRY_H,
            history.w - 16.,
            ENTRY_H,
        );
        if row.intersect(viewport).is_none() {
            continue;
        }
        let target = TrayRestoreSnapshot(idx);
        let selected = state.hovered == Some(target);
        if selected {
            p.fill_rounded_rect(row, corner::CONTROL, pal.accent_soft);
        } else if idx > 0 {
            p.draw_line(
                title.x,
                row.y,
                title.right(),
                row.y,
                p.one_px(),
                pal.divider,
            );
        }
        let (left, restore) = row.inset(10., 5.).split_right(80., 6.);
        let (label, detail) = left.split_top(23., 0.);
        p.draw_text(
            &titles.label(p.ctx, idx, &snap.label, TextStyle::SmallMedium, label.w),
            label,
            TextStyle::SmallMedium,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );
        p.draw_text(
            &format!("{} 个窗口 · 记录 #{}", snap.window_count, snap.id),
            detail,
            TextStyle::Caption,
            pal.ink_secondary,
            TextAlign::Left,
            true,
        );
        let restore = restore.inset(0., 6.);
        p.fill_rounded_rect(
            restore,
            corner::CONTROL,
            if selected { pal.primary } else { pal.inset },
        );
        p.draw_text(
            &format!("回退 {} 步", idx + 1),
            restore,
            TextStyle::SmallMedium,
            if selected {
                pal.ink_inverse
            } else {
                pal.accent
            },
            TextAlign::Center,
            true,
        );
        hits.push(row, target);
    }
    p.pop_clip();
    hits.clip(viewport);
    scroll_thumb(p, pal, viewport, scroll, height - bounds.h);
    let footer = DipRect::new(viewport.x, viewport.bottom() + 10., viewport.w, 38.);
    for (i, (target, label)) in FOOTER.into_iter().enumerate() {
        let cell = footer.grid_cell(3, 6., 0., 38., i);
        if state.hovered == Some(target) {
            p.fill_rounded_rect(cell, corner::CONTROL, pal.hud_bg_solid);
        }
        let color = if target == TrayQuit {
            pal.crimson
        } else {
            pal.ink_primary
        };
        if i == 0 && cell.w >= 82. {
            let icon = DipRect::new(cell.x + cell.w / 2. - 26., cell.y + 11., 16., 16.);
            p.draw_icon_settings(icon, color);
        }
        p.draw_text(
            label,
            if i == 0 && cell.w >= 82. {
                cell.split_left(24., 0.).1
            } else {
                cell
            },
            TextStyle::SmallMedium,
            color,
            TextAlign::Center,
            true,
        );
        hits.push(cell, target);
    }
}

pub(super) fn cancel_press(hwnd: HWND, inner: &mut PopoverInner) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture};
    if inner.pressed.take().is_some() && unsafe { GetCapture() } == hwnd {
        unsafe {
            let _ = ReleaseCapture();
        }
    }
}

pub(super) fn key(hwnd: HWND, inner: &mut PopoverInner, vk: u16) {
    if matches!(vk, 0x0d | 0x20) {
        if let Some(target) = inner.state.hovered {
            activate(hwnd, inner, target);
        }
        return;
    }
    let Some(surface) = &inner.surface else {
        return;
    };
    let visible = surface.bounds_dip().h - HEADER_H - FOOTER_H;
    let state = &inner.state;
    let quick = inner.quick;
    let mut y = quick.actions_top(state);
    let mut rows = Vec::new();
    for (idx, (_, target)) in ACTIONS.into_iter().enumerate() {
        let height = quick.heights[idx];
        rows.push((target, y, height));
        y += height;
    }
    y = quick.history_top(state) + 44.;
    for idx in 0..state.snapshots.len() {
        rows.push((TrayRestoreSnapshot(idx), y, ENTRY_H));
        y += ENTRY_H;
    }
    rows.extend(FOOTER.map(|(target, _)| (target, 0., 0.)));
    let n = rows.len();
    let pos = rows
        .iter()
        .position(|(target, _, _)| Some(*target) == state.hovered);
    let footer = n - FOOTER.len();
    let previous = (pos.unwrap_or(0) + n - 1) % n;
    let idx = match vk {
        0x24 => 0,
        0x23 => n - 1,
        0x26 => previous,
        0x09 if unsafe {
            GetKeyState(windows::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT.0 as i32)
        } < 0 =>
        {
            previous
        }
        0x25 | 0x27 => {
            let Some(i) = pos.filter(|&i| i >= footer) else {
                return;
            };
            let delta = if vk == 0x25 { FOOTER.len() - 1 } else { 1 };
            footer + (i - footer + delta) % FOOTER.len()
        }
        0x21 | 0x22 => {
            let i = pos.unwrap_or(0).min(footer - 1);
            let page = visible.max(ENTRY_H);
            if vk == 0x21 {
                (0..i)
                    .rev()
                    .find(|&j| rows[i].1 - rows[j].1 >= page)
                    .unwrap_or(0)
            } else {
                (i + 1..footer)
                    .find(|&j| rows[j].1 - rows[i].1 >= page)
                    .unwrap_or(footer - 1)
            }
        }
        _ => pos.map_or(0, |i| (i + 1) % n),
    };
    let (target, top, h) = rows[idx];
    let max_scroll = (compute_popover_height(state, quick) - surface.bounds_dip().h).max(0.);
    if idx == 0 {
        inner.scroll = 0.;
    } else if idx >= footer {
        inner.scroll = max_scroll;
    } else {
        inner.scroll = inner.scroll.min(top).max(top + h - visible).min(max_scroll);
    }
    inner.state.hovered = Some(target);
    render_popover(hwnd, inner);
}

pub(super) fn activate(hwnd: HWND, inner: &mut PopoverInner, target: HitTarget) {
    use PopoverCommand as Cmd;
    let command = match target {
        TraySummonHud => Cmd::SummonHud as usize,
        TraySelectScreen => Cmd::SelectScreen as usize,
        TrayArrangeScreen => Cmd::ArrangeScreen as usize,
        TrayMru2 => Cmd::Mru2 as usize,
        TrayUndoLatest => Cmd::UndoLatest as usize,
        TrayOpenSettings => Cmd::OpenSettings as usize,
        TrayRefresh => Cmd::Refresh as usize,
        TrayQuit => Cmd::Quit as usize,
        TrayRestoreSnapshot(i) => Cmd::RestoreSnapshotBase as usize + i,
        _ => return,
    };
    if target != TrayRefresh {
        inner.visible = false;
        inner.state.hovered = None;
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        inner.surface = None;
        inner.graphics.trim();
    }
    unsafe {
        let _ = PostMessageW(
            Some(inner.host_hwnd),
            WM_APP_POPOVER_ACTION,
            WPARAM(command),
            LPARAM(0),
        );
    }
}
