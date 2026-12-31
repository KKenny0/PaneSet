use super::*;
use crate::panels::Relation;
use crate::panels::corner;
use crate::theme::Rgba;

mod inspector;
#[cfg(test)]
mod tests;
mod tray;

pub(super) const CARD_GAP_DIP: f32 = 14.;
const TITLE_HEIGHT: f32 = 38.;

pub(super) fn columns(width: f32) -> usize {
    if width < 360. {
        1
    } else if width < 630. {
        2
    } else if width < 1100. {
        3
    } else {
        4
    }
}

pub(super) fn card_height(grid: DipRect) -> f32 {
    let cols = columns(grid.w) as f32;
    let width = (grid.w + CARD_GAP_DIP) / cols - CARD_GAP_DIP;
    if cols == 4. && grid.h >= 496. {
        return ((grid.h - 2. * CARD_GAP_DIP) / 3.).floor();
    }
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
    let short = state.candidates().len() <= columns(width.min(953.) - 76.) * 2
        && state.minimized_windows.is_empty();
    if short {
        let extra = if state.stage.is_some() { 40. } else { 0. };
        (width.min(953.), height.min(686. + extra))
    } else {
        (width, height)
    }
}

pub(super) struct Layout {
    main: DipRect,
    header: DipRect,
    pub(super) grid: DipRect,
    pub(super) rail: Option<DipRect>,
    tray: Option<DipRect>,
    footer: DipRect,
    stage: Option<DipRect>,
    pad: f32,
}

impl Layout {
    pub(super) fn new(bounds: DipRect, state: &Surface1State) -> Self {
        let (area, stage) = if state.stage.is_some() {
            let (area, row) = bounds.split_bottom(40., 0.);
            (area, Some(row.inset(12., 5.).split_right(320., 0.).1))
        } else {
            (bounds, None)
        };
        let compact = area.h < 480. || area.w < 760.;
        let tight = area.h < 600. || compact;
        let pad: f32 = if compact {
            8.
        } else if tight {
            16.
        } else {
            28.
        };
        let gap = if compact { 4. } else { 8. };
        let shell = area.inset_all(if compact { 5. } else { 10. });
        let (body, footer) = shell.split_bottom(if tight { 32. } else { 48. }, gap);
        let (main, mut rail, tray) = if state.order_expanded || state.replacement.is_some() {
            let width = (body.w * 0.28).clamp(224., 328.).min(body.w * 0.55);
            let (main, rail) = body.split_right(width.round(), gap);
            (main, Some(rail), None)
        } else {
            let h = if compact {
                50.
            } else if tight {
                62.
            } else {
                84.
            };
            let (main, tray) = body.split_bottom(h, gap);
            (main, None, Some(tray))
        };
        let pad = if main.w < 700. { pad.min(12.) } else { pad };
        let inside = main.inset(
            pad,
            if compact {
                6.
            } else if tight {
                12.
            } else {
                20.
            },
        );
        let (header, grid) = inside.split_top(
            if compact { 32. } else { 38. },
            if compact { 6. } else { 16. },
        );
        let header = if let Some(side) = &mut rail
            && main.w < 650.
        {
            *side = side.split_top(grid.y - side.y, 0.).1;
            DipRect {
                w: body.w - 2. * pad,
                ..header
            }
        } else {
            header
        };
        Self {
            main,
            header,
            grid,
            rail,
            tray,
            footer,
            stage,
            pad,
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
    let surface = pal.footer_bg;
    p.fill_rounded_rect(
        p.bounds_dip.inset_all(p.one_px()),
        HUD_RADIUS_DIP,
        pal.rail_bg,
    );
    p.panel_layer(surface, || {
        for area in [layout.main, layout.footer] {
            p.fill_rounded_rect(area, corner::PANEL, surface);
        }
        if layout.header.right() > layout.main.right() {
            p.fill_rounded_rect(layout.header.inset_all(-4.), corner::CONTROL, surface);
        }
        if let Some(bar) = layout.tray {
            p.fill_rounded_rect(bar, corner::PANEL, surface);
            p.panel_joint(layout.main, bar, Relation::Pair, surface);
            p.panel_joint(bar, layout.footer, Relation::Child, surface);
        } else {
            p.panel_joint(layout.main, layout.footer, Relation::Pair, surface);
        }
    });
    let caret = header(p, pal, layout.header, state, hits);
    grid(p, pal, layout.grid, state, available, hits, badges);
    let preview = state.evaluate_preview();
    let ordered = state.selected_candidate_indices();
    let hidden = hidden_count(state);
    let bar = tray::Selection {
        state,
        ordered: &ordered,
        preview: &preview,
        hidden,
    };
    if let Some(area) = layout.tray {
        bar.paint(p, pal, area.inset(layout.pad, 0.), hits);
    }
    let mut footer_row = layout.footer.inset(layout.pad, 0.);
    if let Some(rail) = layout.rail {
        let (rest, button) =
            footer_row.split_right(if footer_row.w < 600. { 102. } else { 132. }, 8.);
        footer_row = rest;
        bar.confirm(p, pal, centered(button, button.w, 36.), hits);
        inspector::paint(p, pal, rail, state, hits, &preview, &ordered);
    }
    let (footer_row, tools) = footer_row.split_right(64., 8.);
    let (settings, close) = tools.split_left(32., 0.);
    p.draw_icon_settings(centered(settings, 16., 16.), pal.ink_secondary);
    p.draw_icon_close(centered(close, 14., 14.), pal.ink_secondary);
    hits.push(settings, HitTarget::OpenSettings);
    hits.push(close, HitTarget::CloseHud);
    footer(p, pal, footer_row, state, hits, (&preview, hidden), badges);
    if let Some(row) = layout.stage
        && state.replacement.is_none()
    {
        crate::stage::entry(p, pal, row, state, hits);
    }
    if let FocusZone::Control(target) = state.focus_zone {
        let rect = hits.bounds_for(target).or_else(|| {
            state.focus_zone = FocusZone::Control(HitTarget::ToggleOrder);
            hits.bounds_for(HitTarget::ToggleOrder)
        });
        if let Some(rect) = rect {
            p.stroke_rounded_rect(rect.inset_all(1.), corner::CONTROL, 2., pal.accent_ring);
        }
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
    let wide = row.w >= 650.;
    let gap = if wide { 16. } else { 8. };
    let (brand, rest) = row.split_left(if wide { 122. } else { 26. }, gap);
    p.draw_paneset_mark(brand.x, brand.y + (brand.h - 26.) * 0.5, 26., pal.accent);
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
    let (scope, rest) = rest.split_left(if wide { 100. } else { 76. }, gap);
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
    let n = state.displays.len();
    let display_w = (n as f32 * if wide { 70. } else { 46. }).min((rest.w * 0.32).min(300.));
    let (displays, rest) = rest.split_left(display_w, gap);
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
    let reserve = if state.snapshots.is_empty() {
        112.
    } else {
        148.
    };
    let (actions, field) = rest.split_right((rest.w - reserve).clamp(76., 244.), 6.);
    let compact = actions.w < 240.;
    let (rest, undo) = actions.split_right(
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
    let (_, quick) = rest.split_right(
        if rest.w >= 156. {
            156.
        } else if rest.w >= 106. {
            106.
        } else {
            rest.w
        },
        8.,
    );
    if !quick.is_empty() {
        for (idx, label) in (if quick.w < 100. {
            ["近2", "近3"]
        } else if quick.w > 120. {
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
    search(p, pal, field, state, hits)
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
            (pal.hud_bg_solid, pal.ink_primary, pal.ink_primary)
        } else if hover {
            (pal.elevated_hover, pal.ink_primary, pal.border_strong)
        } else {
            (pal.card_header_bg, pal.ink_primary, pal.border)
        };
        p.fill_rounded_rect(cell, corner::TRAY, fill);
        p.fill_rounded_rect(canvas, 12., pal.inset);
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
        p.stroke_rounded_rect(canvas, corner::TRAY, if selected { 2. } else { 1. }, edge);
        let full = cell.y >= viewport.y && cell.bottom() <= viewport.bottom() + 0.01;
        if grid_active && index == state.focused_filtered_idx {
            focus = Some((canvas, full));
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

pub(super) fn hidden_count(state: &Surface1State) -> usize {
    if state.scope == WindowScope::AllScreens && state.search.is_empty() {
        return 0;
    }
    let visible = state.filtered_candidate_indices();
    state
        .selected_candidate_indices()
        .iter()
        .filter(|i| !visible.contains(i))
        .count()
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
    (preview, hidden): (&paneset_core::OverviewPreview, usize),
    badges: &[Badge],
) {
    let count = state.selected().len();
    let can_replace = state.replacement_source().is_some();
    let enabled = preview.can_confirm || can_replace;
    let left = if hidden > 0 {
        let (left, status) = row.split_right(110., 6.);
        p.draw_text_tabular(
            &format!("范围外已选 {hidden} 窗"),
            status,
            TextStyle::Caption,
            pal.amber,
            TextAlign::Right,
            true,
        );
        left
    } else {
        row
    };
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
    let key = suggested_key(state, badges);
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
    let target = state
        .hovered
        .or(match state.focus_zone {
            FocusZone::Control(target) => Some(target),
            _ => None,
        })
        .filter(|target| hits.bounds_for(*target).is_some());
    let note = match target {
        _ if state.search.is_composing() => "请先完成输入".into(),
        Some(HitTarget::ToggleOrder) if state.order_expanded => "返回底栏   Alt + O".into(),
        Some(HitTarget::ToggleOrder) => "展开已选窗口，调整顺序   Alt + O".into(),
        Some(HitTarget::PreviewWindow(i)) => {
            let window = &state.candidates()[i].info;
            let order = state.order_of(i).unwrap_or_default();
            let details = format!(
                "{} · {}",
                window.app_name,
                display_label(state, window.display_id)
            );
            let width = p.measure_text_width(&details, TextStyle::Small, left.w);
            let title = if window.title.is_empty() {
                &window.app_name
            } else {
                &window.title
            };
            let title = state.titles.label(
                p.ctx,
                i,
                title,
                TextStyle::SmallMedium,
                (left.w - width - 48.).max(78.),
            );
            format!("{order}  {title}   {details}")
        }
        _ if blocked
            && state.focus_zone == FocusZone::Search
            && state.focused_candidate().is_some() =>
        {
            "按 ↓ 进入列表，Shift+Enter 切换选择".into()
        }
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
        Some(HitTarget::RotateSelected) if count == 2 => "交换顺序   Alt + S".into(),
        Some(HitTarget::RotateSelected) => "轮换顺序   Alt + S".into(),
        Some(HitTarget::ToggleLiveGroup) => "排布后联动   Alt + G".into(),
        Some(HitTarget::LayoutKind(_)) => "切换布局   Alt + 0–3".into(),
        _ if can_replace => "可替换活组中的一窗，或继续选窗".into(),
        _ if state.focus_zone == FocusZone::Search => String::new(),
        _ if count == 0 => "至少选择 2 扇窗口".into(),
        _ if count == 1 => "再选 1 扇窗口".into(),
        _ if state.create_live_group => "可一起移动和调整".into(),
        _ => "窗口可独立移动".into(),
    };
    let reserve = if guide {
        left.w
    } else if blocked || target.is_some() || can_replace {
        0.
    } else if left.w > 720. {
        512.
    } else {
        left.w
    };
    let note_width = (p.measure_text_width(&note, TextStyle::Small, left.w).ceil() + 6.)
        .min((left.w - reserve).max(0.));
    let (keys, status) = left.split_right(note_width, 12.);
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

fn suggested_key(state: &Surface1State, badges: &[Badge]) -> Option<(u8, bool)> {
    let mut first = None;
    for badge in badges {
        if let Label::Key(key, index) = badge.label {
            if state.order_of(index).is_none() {
                return Some((key, true));
            }
            if first.is_none() || state.focused_candidate() == Some(index) {
                first = Some((key, false));
            }
        }
    }
    first
}

fn key_hints(
    p: &FramePainter<'_>,
    pal: &Palette,
    keys: DipRect,
    state: &Surface1State,
    key: Option<(u8, bool)>,
    guide: bool,
) {
    if keys.w < 48. {
        return;
    }
    let letter = key.map(|(k, _)| char::from(k).to_string());
    let select = match (key, letter.as_deref()) {
        (Some((_, true)), Some(k)) => (k, "加选窗口"),
        (Some((_, false)), Some(k)) => (k, "取消选择"),
        _ => ("Space", "选窗"),
    };
    let toggle = (
        "Alt+O",
        if state.order_expanded {
            "返回底栏"
        } else {
            "展开排序"
        },
    );
    let hints: &[(&str, &str)] = if guide {
        &[
            ("0–3", "布局"),
            ("G", "联动"),
            ("M", "屏幕"),
            ("S", "交换或轮换"),
            ("↑↓", "排序"),
            ("L", "范围"),
            ("O", "侧栏"),
            ("R", "换窗"),
        ]
    } else if state.focus_zone == FocusZone::Search {
        &[
            ("↓", "进入列表"),
            ("Esc", "返回"),
            ("Shift+Enter", "切换选择"),
        ]
    } else if matches!(state.focus_zone, FocusZone::Control(_)) {
        &[
            ("Tab", "下一项"),
            ("Enter", "执行"),
            ("Esc", "返回网格"),
            toggle,
        ]
    } else if state.order_expanded {
        &[
            toggle,
            ("Alt+↑↓", "排序"),
            select,
            ("Alt", "快捷键"),
            ("Ctrl+Z", "撤销选择"),
        ]
    } else {
        &[
            select,
            toggle,
            ("Alt", "查看快捷键"),
            ("Ctrl+Z", "撤销选择"),
            ("Tab", "切换焦点"),
        ]
    };
    paper::key_hints(p, centered(keys, keys.w, 30.), pal, hints, TextAlign::Left);
}
