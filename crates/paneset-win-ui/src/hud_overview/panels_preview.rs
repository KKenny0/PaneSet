use super::*;
use crate::panels::Relation;
use crate::panels::corner;
use crate::theme::Rgba;

mod inspector;
#[cfg(test)]
mod tests;

pub(super) const CARD_GAP_DIP: f32 = 14.;
const TITLE_HEIGHT: f32 = 38.;

pub(super) fn columns(width: f32) -> usize {
    if width < 360. {
        1
    } else if width < 630. {
        2
    } else {
        3
    }
}

pub(super) fn card_height(grid: DipRect) -> f32 {
    let cols = columns(grid.w) as f32;
    let width = (grid.w + CARD_GAP_DIP) / cols - CARD_GAP_DIP;
    let natural = (width * 0.58 + TITLE_HEIGHT).round().clamp(136., 218.);
    let pair = (grid.h - CARD_GAP_DIP) * 0.5;
    let limit = if pair >= 78. { pair } else { grid.h };
    let rows = ((grid.h + CARD_GAP_DIP) / (natural + CARD_GAP_DIP))
        .round()
        .max(1.);
    let fitted = (grid.h + CARD_GAP_DIP) / rows - CARD_GAP_DIP;
    natural.min(limit).min(fitted.max(natural * 0.88)).floor()
}

pub(super) fn preview_rect(cell: DipRect) -> DipRect {
    cell.split_bottom(TITLE_HEIGHT, 0.).0.inset_all(4.)
}

pub(super) fn size(w: f32, h: f32, state: &Surface1State) -> (f32, f32) {
    let width = (w - 32.).clamp(1., 1294.);
    let height = (h - 16.).clamp(1., 800.);
    let layout = Layout::new(DipRect::new(0., 0., width, height), state);
    let short = state.candidates().len() <= columns(layout.grid.w) * 2
        && state.minimized_windows.is_empty();
    let desired = if short {
        590. + if state.stage.is_some() { 40. } else { 0. }
    } else {
        800.
    };
    (width, height.min(desired))
}

pub(super) struct Layout {
    header: DipRect,
    pub(super) grid: DipRect,
    pub(super) rail: DipRect,
    footer: DipRect,
    stage: Option<DipRect>,
}

impl Layout {
    pub(super) fn new(bounds: DipRect, state: &Surface1State) -> Self {
        let stage = state.stage.as_ref().map(|_| {
            let row = bounds.split_bottom(48., 0.).1.inset(18., 9.);
            row.split_right(320., 0.).1
        });
        let area = bounds
            .split_bottom(if stage.is_some() { 40. } else { 0. }, 0.)
            .0;
        let pad = if area.h < 480. || area.w < 760. {
            10.
        } else if area.w < 1100. {
            16.
        } else {
            24.
        };
        let gap = (pad - 4_f32).max(8.);
        let (header, rest) = area.inset_all(pad).split_top(40., gap);
        let (body, footer) = rest.split_bottom(36., gap);
        let width = if body.w < 760. {
            (body.w * 0.40).clamp(212., 266.)
        } else if body.w < 980. {
            282.
        } else {
            (body.w * 0.27).clamp(308., 362.).round()
        };
        let (grid, rail) = body.split_right(width.min(body.w * 0.55), gap);
        Self {
            header,
            grid,
            rail,
            footer,
            stage,
        }
    }
}

pub(super) fn paint(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    state: &mut Surface1State,
    available: &HashSet<WindowId>,
    hits: &mut HitMap,
    badges: &mut Vec<Badge>,
) -> POINT {
    let layout = Layout::new(p.bounds_dip, state);
    let caret = header(p, pal, layout.header, state, hits);
    grid(p, pal, layout.grid, state, available, hits, badges);
    let preview = state.evaluate_preview();
    let ordered = state.selected_candidate_indices();
    inspector::paint(p, pal, layout.rail, state, hits, &preview, &ordered);
    let key = badges
        .iter()
        .filter_map(|b| match b.label {
            Label::Key(key, _) => Some(key),
            _ => None,
        })
        .max_by_key(|&key| (key == b'W', key == b'Q'));
    footer(p, pal, layout.footer, state, hits, &preview, key);
    if let Some(row) = layout.stage
        && state.replacement.is_none()
    {
        crate::stage::entry(p, pal, row, state, hits);
    }
    caret
}

pub(super) fn change_dpi(
    hwnd: HWND,
    inner: &mut HudInner,
    suggested: windows::Win32::Foundation::RECT,
    dpi: u32,
) {
    use windows::Win32::Graphics::Gdi::MonitorFromRect;
    use windows::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER};
    if !inner.visible || inner.showing {
        return;
    }
    let Some(state) = inner.state.as_mut().filter(|s| !s.stage_controls()) else {
        return;
    };
    let mut monitor = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let handle = unsafe { MonitorFromRect(&suggested, MONITOR_DEFAULTTONEAREST) };
    let mut rect = rect_to_protocol(suggested);
    let scale = DpiScale::from_dpi(dpi);
    if unsafe { GetMonitorInfoW(handle, &mut monitor) }.as_bool() {
        let work = rect_to_protocol(monitor.rcWork);
        let (w, h) = size(
            scale.to_dip(work.width as f32),
            scale.to_dip(work.height as f32),
            state,
        );
        rect.width = scale.to_px_i32(w);
        rect.height = scale.to_px_i32(h);
        rect.x = rect.x.clamp(work.x, work.x + work.width - rect.width);
        rect.y = rect.y.clamp(work.y, work.y + work.height - rect.height);
    }
    if unsafe {
        SetWindowPos(
            hwnd,
            None,
            rect.x,
            rect.y,
            rect.width,
            rect.height,
            SWP_NOACTIVATE | SWP_NOZORDER,
        )
    }
    .is_err()
    {
        return;
    }
    inner.dpi = dpi;
    state.hovered = None;
    let bounds = DipRect::new(
        0.,
        0.,
        scale.to_dip(rect.width as f32),
        scale.to_dip(rect.height as f32),
    );
    let grid = Layout::new(bounds, state).grid;
    let count = state.filtered_candidate_indices().len();
    grid_geometry(grid, state, count);
    ensure_focused_card_visible(state, grid);
    inner.badges.clear();
    ensure_hud_surface(inner, hwnd, rect.width as u32, rect.height as u32);
    render_and_sync_hud(hwnd, inner);
    if inner
        .state
        .as_ref()
        .is_some_and(|s| s.search.is_composing())
    {
        update_ime_position(hwnd, inner.search_caret_px);
    }
}

fn centered(area: DipRect, w: f32, h: f32) -> DipRect {
    area.inset(((area.w - w) * 0.5).max(0.), ((area.h - h) * 0.5).max(0.))
}

fn segment(p: &FramePainter<'_>, pal: &Palette, area: DipRect, active: bool) -> Rgba {
    if active {
        let face = area.inset_all(3.);
        p.fill_rounded_rect(
            DipRect {
                y: face.y + 1.,
                ..face
            },
            corner::KEY,
            pal.shell_shadow,
        );
        p.fill_rounded_rect(face, corner::KEY, pal.hud_bg_solid);
        pal.ink_primary
    } else {
        pal.ink_secondary
    }
}

fn display_label(state: &Surface1State, id: DisplayId) -> String {
    if state.displays.len() > 2 {
        return state.display_short_tag(id);
    }
    match state.displays.iter().find(|d| d.id == id) {
        Some(d) if d.is_primary => "主屏".into(),
        Some(_) => "副屏".into(),
        None => "未连接".into(),
    }
}

fn header(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    row: DipRect,
    state: &Surface1State,
    hits: &mut HitMap,
) -> POINT {
    let wide = row.w >= 900.;
    let gap = if wide { 16. } else { 8. };
    let (brand, rest) = row.split_left(if wide { 122. } else { 26. }, gap);
    p.draw_paneset_mark(brand.x, brand.y + 7., 26., pal.accent);
    if wide {
        p.draw_text(
            "选窗排布",
            brand.split_left(34., 0.).1,
            TextStyle::Heading,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );
    }
    let (scope, rest) = rest.split_left(if wide { 100. } else { 86. }, gap);
    let scope = scope.inset(0., 3.);
    p.fill_rounded_rect(scope, corner::CONTROL, pal.rail_bg);
    for (i, (kind, text)) in [
        (WindowScope::AllScreens, "全部"),
        (WindowScope::TargetScreen, "本屏"),
    ]
    .into_iter()
    .enumerate()
    {
        let btn = scope.grid_cell(2, 0., 0., scope.h, i);
        let color = segment(p, pal, btn, state.scope == kind);
        p.draw_text(
            text,
            btn,
            TextStyle::SmallMedium,
            color,
            TextAlign::Center,
            true,
        );
        hits.push(btn, HitTarget::Scope(kind));
    }
    let (rest, tools) = rest.split_right(68., 8.);
    let (settings, close) = tools.split_left(34., 0.);
    p.draw_icon_settings(centered(settings, 16., 16.), pal.ink_secondary);
    p.draw_icon_close(centered(close, 14., 14.), pal.ink_secondary);
    hits.push(settings, HitTarget::OpenSettings);
    hits.push(close, HitTarget::CloseHud);
    let n = state.displays.len();
    let display_w = (n as f32 * if wide { 70. } else { 50. }).min((rest.w * 0.46).min(300.));
    let (rest, displays) = rest.split_right(display_w, gap);
    if n > 0 {
        let displays = displays.inset(0., 3.);
        p.fill_rounded_rect(displays, corner::CONTROL, pal.rail_bg);
        for (i, display) in state.displays.iter().enumerate() {
            let btn = displays.grid_cell(n, 0., 0., displays.h, i);
            let ink = segment(p, pal, btn, state.target_display == display.id);
            let label = display_label(state, display.id);
            let text = if btn.w >= 64. {
                let (icon, text) = centered(btn, 48., btn.h).split_left(14., 4.);
                let screen = centered(icon, 13., 9.);
                p.stroke_rounded_rect(screen, corner::SYMBOL, 1.2, ink);
                let x = screen.x + screen.w * 0.5;
                p.draw_line(x, screen.bottom(), x, screen.bottom() + 2., 1., ink);
                p.draw_line(
                    x - 3.,
                    screen.bottom() + 2.,
                    x + 3.,
                    screen.bottom() + 2.,
                    1.,
                    ink,
                );
                text
            } else {
                btn
            };
            p.draw_text(
                &label,
                text,
                TextStyle::SmallMedium,
                ink,
                TextAlign::Center,
                true,
            );
            hits.push(btn, HitTarget::DisplayTile(display.id));
        }
    }
    let compact = rest.w < 430.;
    let (rest, undo) = rest.split_right(
        if state.snapshots.is_empty() {
            0.
        } else if compact {
            32.
        } else {
            76.
        },
        4.,
    );
    if !undo.is_empty() {
        let (icon, text) = undo.split_left(32., 0.);
        p.draw_icon_undo(centered(icon, 15., 15.), pal.ink_secondary);
        p.draw_text(
            "恢复",
            text,
            TextStyle::Small,
            pal.ink_secondary,
            TextAlign::Left,
            true,
        );
        hits.push(undo, HitTarget::UndoLatest);
    }
    let (rest, quick) = rest.split_right(
        if rest.w >= 370. {
            156.
        } else if rest.w >= 196. {
            106.
        } else {
            0.
        },
        8.,
    );
    if !quick.is_empty() {
        for (idx, label) in (if quick.w > 120. {
            ["最近 2 窗", "最近 3 窗"]
        } else {
            ["最近 2", "最近 3"]
        })
        .iter()
        .enumerate()
        {
            let button = quick.grid_cell(2, 2., 0., quick.h, idx);
            p.draw_text(
                label,
                button,
                TextStyle::Small,
                pal.ink_secondary,
                TextAlign::Center,
                true,
            );
            hits.push(button, HitTarget::MruQuick(idx + 2));
        }
    }
    search(p, pal, rest.split_left(360., 0.).0, state, hits)
}

fn search(
    p: &FramePainter<'_>,
    pal: &Palette,
    field: DipRect,
    state: &Surface1State,
    hits: &mut HitMap,
) -> POINT {
    let active = state.focus_zone == FocusZone::Search;
    p.fill_rounded_rect(field, corner::CONTROL, pal.inset);
    p.stroke_rounded_rect(
        field,
        corner::CONTROL,
        if active { 2. } else { 1. },
        if active {
            pal.accent_ring
        } else {
            pal.border_strong
        },
    );
    let (icon, inner) = field.split_left(if field.w > 120. { 36. } else { 8. }, 0.);
    if icon.w > 8. {
        p.draw_icon_search(centered(icon, 15., 15.), pal.ink_secondary);
    }
    let (text, clear) = inner.split_right(if state.search.is_empty() { 8. } else { 32. }, 0.);
    hits.push(field, HitTarget::SearchBox);
    let caret = if state.search.is_empty() {
        let hint = if !active && text.w > 154. {
            "搜索窗口　Ctrl F"
        } else if text.w > 72. {
            "搜索窗口"
        } else {
            "搜索"
        };
        p.draw_text(
            hint,
            text,
            TextStyle::Search,
            pal.ink_secondary,
            TextAlign::Left,
            true,
        );
        text.x - 2.
    } else {
        p.draw_icon_close(centered(clear, 12., 12.), pal.ink_secondary);
        hits.push(clear, HitTarget::SearchClear);
        p.search_text(text, &state.search, pal.ink_primary)
    };
    if active {
        p.draw_line(
            caret + 1.,
            text.y + 9.,
            caret + 1.,
            text.bottom() - 9.,
            1.5,
            pal.accent,
        );
    }
    POINT {
        x: p.scale.to_px_i32(caret),
        y: p.scale.to_px_i32(field.bottom() + 2.),
    }
}

fn grid(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    viewport: DipRect,
    state: &mut Surface1State,
    available: &HashSet<WindowId>,
    hits: &mut HitMap,
    badges: &mut Vec<Badge>,
) {
    let filtered = state.filtered_candidate_indices();
    let (cols, height, area, cards_h) = grid_geometry(viewport, state, filtered.len());
    let grid_active = state.focus_zone == FocusZone::Grid && state.replacement.is_none();
    let mut focus = None;
    p.push_clip(viewport);
    if filtered.is_empty() {
        let empty = if state.minimized_windows.is_empty() {
            viewport
        } else {
            area.split_top(cards_h, 0.)
                .0
                .intersect(viewport)
                .unwrap_or_default()
        };
        if !empty.is_empty() {
            paper::empty(p, empty, pal, state, hits);
        }
    }
    for (index, &candidate) in filtered.iter().enumerate() {
        let cell = area.grid_cell(cols, CARD_GAP_DIP, CARD_GAP_DIP, height, index);
        let Some(visible) = cell.intersect(viewport) else {
            continue;
        };
        hits.push(visible, HitTarget::CandidateCard(candidate));
        let item = &state.candidates()[candidate];
        let info = &item.info;
        let order = state.order_of(candidate);
        let selected = order.is_some();
        let hover = matches!(
            state.hovered,
            Some(HitTarget::CandidateCard(i) | HitTarget::MoveSelected(i, _) | HitTarget::RemoveSelected(i)) if candidate == i
        );
        let (canvas, title) = cell.split_bottom(TITLE_HEIGHT, 0.);
        let warning = !item.valid || info.elevated;
        let (fill, ink, edge) = if warning {
            (pal.amber_soft, pal.amber, pal.amber_ring)
        } else if selected {
            (pal.accent_soft, pal.accent_strong, pal.accent)
        } else if hover {
            (pal.elevated_hover, pal.ink_primary, pal.border_strong)
        } else {
            (pal.card_header_bg, pal.ink_primary, pal.border)
        };
        p.fill_rounded_rect(cell, corner::TRAY, fill);
        p.fill_top_rounded_rect(canvas, 12., pal.inset);
        if !available.contains(&info.identity.id) {
            let side = (canvas.h - 12.).clamp(0., 42.);
            p.app_icon(
                info.identity.id.0,
                &info.app_name,
                centered(canvas, side, side),
                pal,
            );
        }
        let (icon, text) = title.inset(11., 0.).split_left(16., 6.);
        p.app_icon(
            info.identity.id.0,
            &info.app_name,
            centered(icon, 16., 16.),
            pal,
        );
        let tag = if !item.valid {
            Some("已失效".into())
        } else if info.elevated {
            Some("管理员".into())
        } else if state.displays.len() > 1 {
            Some(display_label(state, info.display_id))
        } else {
            None
        };
        let text = if let Some(tag) = tag {
            let (text, source) = text.split_right(if warning { 42. } else { 32. }, 6.);
            p.draw_text(
                &tag,
                source,
                TextStyle::Caption,
                if warning { ink } else { pal.ink_secondary },
                TextAlign::Right,
                true,
            );
            text
        } else {
            text
        };
        let label = if info.title.is_empty() {
            &info.app_name
        } else {
            &info.title
        };
        p.draw_text(
            &state
                .titles
                .label(p.ctx, candidate, label, TextStyle::SmallMedium, text.w),
            text,
            TextStyle::SmallMedium,
            ink,
            TextAlign::Left,
            true,
        );
        p.stroke_rounded_rect(cell, corner::TRAY, if selected { 2. } else { 1. }, edge);
        let full = cell.y >= viewport.y && cell.bottom() <= viewport.bottom() + 0.01;
        if grid_active && index == state.focused_filtered_idx {
            focus = Some((cell, full));
        }
        let id = info.identity.id.0;
        if let Some(n) = order {
            let width = if n >= 100 { 32. } else { 22. };
            let rect = DipRect::new(cell.right() - 8. - width, cell.y + 8., width, 22.);
            if rect.intersect(viewport).is_some() {
                badges.push(Badge {
                    id,
                    rect,
                    label: Label::Order(Some(n)),
                    alpha: 1.,
                    mode: pal.mode,
                });
            }
        }
        if !warning
            && grid_active
            && full
            && let Some(key) = keyboard::key_for_cell(cols, index, state.scroll_y, height)
        {
            let rect = DipRect::new(
                cell.x + 8.,
                cell.y + 8.,
                if key == b'W' { 26. } else { 22. },
                22.,
            );
            badges.push(Badge {
                id,
                rect,
                label: Label::Key(key, candidate),
                alpha: 1.,
                mode: pal.mode,
            });
        }
    }
    paint_grid_end(p, pal, state, hits, viewport, area, cards_h);
    if let Some((cell, full)) = focus {
        use crate::panels::paneset_tokens::shape::{FOCUS_OFFSET, FOCUS_WIDTH};
        let outset = (FOCUS_OFFSET + FOCUS_WIDTH) as f32;
        p.push_clip(viewport.inset(-outset, if full { -outset } else { 0. }));
        p.stroke_rounded_rect(
            cell.inset_all(-outset),
            12. + outset,
            FOCUS_WIDTH as f32,
            pal.accent_ring,
        );
        p.pop_clip();
    }
}

pub(super) fn clear_hint(state: &mut Surface1State) {
    if state
        .notice
        .as_ref()
        .is_some_and(|n| n.severity == NoticeSeverity::Info)
    {
        state.notice = None;
    }
}

fn footer(
    p: &FramePainter<'_>,
    pal: &Palette,
    row: DipRect,
    state: &Surface1State,
    hits: &mut HitMap,
    preview: &paneset_core::OverviewPreview,
    key: Option<u8>,
) {
    let count = state.selected().len();
    let (left, button) = row.split_right(132., 16.);
    let replacing = state.replacement.is_some();
    let can_replace = state.replacement_source().is_some();
    let enabled = preview.can_confirm || can_replace;
    let (fill, ink) = if enabled {
        (pal.primary, pal.ink_inverse)
    } else {
        (pal.rail_bg, pal.ink_secondary)
    };
    p.fill_rounded_rect(button, corner::CONTROL, fill);
    p.draw_text(
        if replacing {
            "确认替换   Enter"
        } else if can_replace {
            "原位换窗   Enter"
        } else {
            "确认排布   Enter"
        },
        button,
        TextStyle::SmallMedium,
        ink,
        TextAlign::Center,
        true,
    );
    if enabled {
        let action = if replacing {
            HitTarget::ConfirmReplacement
        } else if can_replace {
            HitTarget::BeginReplacement
        } else {
            HitTarget::CommitArrange
        };
        hits.push(button, action);
    }
    if let Some(choices) = &state.replacement {
        let (back, note) = left.split_left(106., 10.);
        p.fill_rounded_rect(back, corner::CONTROL, pal.hud_bg_solid);
        p.draw_text(
            "Esc   返回",
            back,
            TextStyle::SmallMedium,
            pal.ink_primary,
            TextAlign::Center,
            true,
        );
        hits.push(back, HitTarget::CancelReplacement);
        let n = choices.targets.len();
        let hint = if n <= 9 {
            format!("按 1–{n} 或方向键选择位置，其他窗口保持原位")
        } else {
            "按方向键选择位置，其他窗口保持原位".into()
        };
        p.draw_text(
            &hint,
            note,
            TextStyle::Small,
            pal.ink_secondary,
            TextAlign::Left,
            true,
        );
        return;
    }
    let guide = keyboard::alt_guide(state);
    if let Some(notice) = &state.notice
        && !(guide && notice.severity == NoticeSeverity::Info)
    {
        let (bg, fg) = match notice.severity {
            NoticeSeverity::Info => (pal.accent_soft, pal.accent_strong),
            NoticeSeverity::Warning => (pal.amber_soft, pal.amber),
            NoticeSeverity::Error => (pal.crimson_soft, pal.crimson),
        };
        let width = p
            .measure_text_width(&notice.text, TextStyle::Small, left.w)
            .ceil()
            + 62.;
        let banner = if left.w - width >= 194. {
            let (keys, banner) = left.split_right(width, 14.);
            key_hints(p, pal, keys, state, key, guide);
            banner
        } else {
            left
        };
        p.fill_rounded_rect(banner, corner::CONTROL, bg);
        let (text, close) = banner.split_right(34., 4.);
        p.draw_text(
            &notice.text,
            text.inset(10., 0.),
            TextStyle::Small,
            fg,
            TextAlign::Left,
            true,
        );
        p.draw_icon_close(centered(close, 12., 12.), fg);
        hits.push(close, HitTarget::DismissNotice);
        return;
    }
    let blocked = !enabled && (count >= 2 || !state.search.is_empty());
    let note = match state.hovered {
        _ if state.search.is_composing() => "请先完成输入".into(),
        _ if blocked => preview.message.clone(),
        Some(HitTarget::MruQuick(n)) => format!("排布最近使用的 {n} 个窗口"),
        Some(HitTarget::UndoLatest) => format!("恢复上次排布   {}", state.undo_shortcut),
        Some(HitTarget::MoveSelected(_, -1)) => "向前移动   Alt + ↑".into(),
        Some(HitTarget::MoveSelected(_, _)) => "向后移动   Alt + ↓".into(),
        Some(HitTarget::RemoveSelected(_)) => "取消选择".into(),
        Some(HitTarget::DisplayTile(id)) => {
            format!("目标屏幕   {}   Alt + M", state.display_badge_tag(id))
        }
        Some(HitTarget::Scope(_)) => "切换选窗范围   Alt + L".into(),
        Some(HitTarget::OpenSettings) => "设置   Ctrl + ,".into(),
        Some(HitTarget::CandidateCard(index)) => {
            let window = &state.candidates()[index].info;
            format!(
                "{} · {}   {}",
                window.app_name,
                state.display_short_tag(window.display_id),
                window.title
            )
        }
        Some(HitTarget::RotateSelected) => "轮换顺序   Alt + S".into(),
        _ if can_replace => "可替换活组中的一窗，或继续选窗".into(),
        _ if count == 0 => "至少选择 2 扇窗口".into(),
        _ if count == 1 => "再选 1 扇窗口".into(),
        _ if state.create_live_group => "可一起移动和调整".into(),
        _ => "窗口可独立移动".into(),
    };
    let reserve = if guide {
        580.
    } else if left.w >= 900. {
        700.
    } else if blocked {
        180.
    } else {
        304.
    };
    let note_width = (p.measure_text_width(&note, TextStyle::Small, left.w).ceil() + 4.)
        .min((left.w - reserve - 14.).max(0.));
    let (keys, status) = if note_width < 60. && !blocked {
        (left, DipRect::default())
    } else {
        left.split_right(note_width, 14.)
    };
    p.draw_text(
        &note,
        status,
        TextStyle::Small,
        pal.ink_secondary,
        TextAlign::Right,
        true,
    );
    key_hints(p, pal, keys, state, key, guide);
}

fn key_hints(
    p: &FramePainter<'_>,
    pal: &Palette,
    keys: DipRect,
    state: &Surface1State,
    key: Option<u8>,
    guide: bool,
) {
    let key = key.map(|k| char::from(k).to_string());
    let select = key
        .as_deref()
        .map_or(("Space", "勾选"), |key| (key, "选窗"));
    let escape = if state.search.is_empty() {
        ("Esc", "取消")
    } else {
        ("Esc", "清空")
    };
    let hints: &[(&str, &str)] = if guide && keys.w < 280. {
        &[("0–3", "自动 / 等分 / 主辅 / 网格"), ("G", "联动")]
    } else if guide && keys.w < 580. {
        &[
            ("0", "自动"),
            ("1", "等分"),
            ("2", "主辅"),
            ("3", "网格"),
            ("G", "联动"),
            ("S", "轮换"),
            ("↑↓", "排序"),
        ]
    } else if guide {
        &[
            ("L", "范围"),
            ("M", "切屏"),
            ("G", "联动"),
            ("S", "轮换"),
            ("↑↓", "排序"),
            ("0–3", "自动 / 等分 / 主辅 / 网格"),
        ]
    } else if state.focus_zone == FocusZone::Search {
        &[
            ("Esc", "返回"),
            ("↓", "进入列表"),
            ("Shift+Enter", "切换选择"),
        ]
    } else if keys.w < 300. {
        &[select, escape, ("Alt", "快捷键")]
    } else if keys.w < 460. {
        &[select, ("Alt+2", "主辅"), escape, ("Alt+G", "联动")]
    } else {
        &[
            key.as_deref()
                .map_or(("Space", "勾选"), |key| (key, "字母选窗")),
            ("Alt+2", "主辅"),
            ("Alt+G", "联动"),
            escape,
            ("Ctrl+Z", "撤销选择"),
            ("Alt", "查看快捷键"),
        ]
    };
    paper::key_hints(p, centered(keys, keys.w, 30.), pal, hints, TextAlign::Left);
}
