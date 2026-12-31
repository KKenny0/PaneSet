use super::controls::{Keycaps, lines, scroll_thumb};
use super::*;
use crate::motion::Track;
use crate::panels::Relation;
use crate::panels::corner;
use crate::theme::Rgba;
use SettingsTab::*;

pub(super) fn fit_window(suggested: windows::Win32::Foundation::RECT, dpi: u32) -> Rect {
    use windows::Win32::Graphics::Gdi::MonitorFromRect;
    let hmon = unsafe { MonitorFromRect(&suggested, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !unsafe { GetMonitorInfoW(hmon, &mut mi) }.as_bool() {
        return rect_to_protocol(suggested);
    }
    let work = rect_to_protocol(mi.rcWork);
    let scale = DpiScale::from_dpi(dpi);
    let w = scale.to_px_i32(SETTINGS_W_DIP).min(work.width - 32).max(1);
    let h = scale.to_px_i32(SETTINGS_H_DIP).min(work.height - 32).max(1);
    Rect::new(
        suggested.left.clamp(work.x, work.x + work.width - w),
        suggested.top.clamp(work.y, work.y + work.height - h),
        w,
        h,
    )
}

pub(super) fn scroll(hwnd: HWND, inner: &mut SettingsInner, delta: f32) {
    let next = (inner.scroll + delta).clamp(0., inner.limit);
    if next != inner.scroll {
        inner.scroll = next;
        inner.hovered = None;
        inner.focus = None;
        if inner.recording_slot.take().is_some() {
            inner.inline_feedback = Some("已取消录制".into());
        }
        render_settings(hwnd, inner);
    }
}

const TABS: [(SettingsTab, &str); 6] = [
    (General, "常规"),
    (Shortcuts, "快捷键"),
    (Layout, "窗口排布"),
    (LiveGroup, "活组"),
    (Appearance, "外观"),
    (Diagnostics, "关于与诊断"),
];

fn band(r: DipRect, y: f32, h: f32) -> DipRect {
    DipRect::new(r.x, r.y + y, r.w, h)
}

pub(super) fn shortcut_hint(settings: &AppSettings, combo: HotkeyCombo) -> Option<String> {
    use crate::drag_monitor::DragTemplateInput;
    use crate::drag_overlay::TemplateShortcuts;
    use crate::settings::{MOD_ALT_BIT, MOD_CTRL_BIT, MOD_SHIFT_BIT};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        VIRTUAL_KEY, VK_0, VK_1, VK_2, VK_3, VK_6, VK_DOWN, VK_F, VK_G, VK_L, VK_M, VK_NUMPAD1,
        VK_NUMPAD6, VK_O, VK_OEM_COMMA, VK_R, VK_RETURN, VK_S, VK_UP, VK_Z,
    };

    let key = VIRTUAL_KEY(u16::try_from(combo.vk).ok()?);
    let action = match (combo.modifiers, key) {
        (MOD_CTRL_BIT, VK_Z) => Some("撤销选窗或排序"),
        (MOD_CTRL_BIT, VK_F) => Some("搜索窗口"),
        (MOD_CTRL_BIT, VK_OEM_COMMA) => Some("打开设置"),
        (MOD_CTRL_BIT, VK_RETURN) => Some("快速排布最近两窗"),
        (MOD_SHIFT_BIT, VK_RETURN) => Some("勾选后继续搜索"),
        (MOD_ALT_BIT, VK_0) => Some("用自动布局"),
        (MOD_ALT_BIT, VK_1) => Some("用等分布局"),
        (MOD_ALT_BIT, VK_2) => Some("用主辅布局"),
        (MOD_ALT_BIT, VK_3) => Some("用网格布局"),
        (MOD_ALT_BIT, VK_UP | VK_DOWN) => Some("调整已选窗口顺序"),
        (MOD_ALT_BIT, VK_O) => Some("显示或收起排序面板"),
        (MOD_ALT_BIT, VK_S) => Some("轮换已选窗口顺序"),
        (MOD_ALT_BIT, VK_G) => Some("切换联动"),
        (MOD_ALT_BIT, VK_R) => Some("原位换窗"),
        (MOD_ALT_BIT, VK_L) => Some("切换选窗范围"),
        (MOD_ALT_BIT, VK_M) => Some("切换目标屏幕"),
        _ => None,
    };
    let template = settings.drag_enabled
        && combo.modifiers == settings.drag_modifier as u32
        && ((VK_1.0..=VK_6.0).contains(&key.0) || (VK_NUMPAD1.0..=VK_NUMPAD6.0).contains(&key.0))
        && DragTemplateInput::shortcuts(settings.drag_modifier, false)
            == TemplateShortcuts::DigitsAndWheel;
    match (action, template) {
        (Some(action), true) => Some(format!("总览内优先{action}，投放时切换模板")),
        (Some(action), false) => Some(format!("总览内优先{action}")),
        (None, true) => Some("拖动窗口时，这组键用于切换布局".into()),
        (None, false) => None,
    }
}

fn keyboard(p: &FramePainter<'_>, r: DipRect, color: Rgba) {
    let x = r.x + 1.;
    let y = r.y + 3.;
    p.stroke_rounded_rect(DipRect::new(x, y, 16., 12.), corner::SYMBOL, 1.2, color);
    for j in 0..2 {
        for i in 0..4 {
            p.fill_rect(
                DipRect::new(x + 2.6 + i as f32 * 3.2, y + 2.5 + j as f32 * 2.6, 1.3, 1.3),
                color,
            );
        }
    }
    p.draw_line_round(x + 5., y + 9., x + 11., y + 9., 1.2, color);
}

fn nav(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    view: &SettingsView<'_>,
    hits: &mut HitMap,
    side: bool,
) {
    let bounds = p.bounds_dip;
    let wide = side && bounds.h >= 420.;
    let cols = if side {
        1
    } else if bounds.w < 506. {
        3
    } else {
        6
    };
    let step = if side { 46. } else { 36. };
    let strip = if side {
        DipRect::new(22., 78., SIDEBAR_W_DIP - 30., bounds.h - 98.)
    } else {
        DipRect::new(12., 52., bounds.w - 24., 72.)
    };
    for (idx, (tab, name)) in TABS.into_iter().enumerate() {
        let mut r = strip.grid_cell(cols, 4., 4., step - 4., idx);
        if wide && tab == Diagnostics {
            r.y = strip.bottom() - r.h;
        }
        let active = tab == view.tab;
        let target = HitTarget::SettingsTab(tab);
        let ink = if active {
            pal.ink_primary
        } else {
            pal.ink_secondary
        };
        if active {
            p.fill_rounded_rect(r, corner::TILE, pal.accent_softer);
        } else if view.hovered == Some(target.into()) {
            p.fill_rounded_rect(r, corner::TILE, pal.elevated_hover);
        }
        let (label, align) = if side {
            let icon = DipRect::new(r.x + 14., r.y + (r.h - 18.) / 2., 18., 18.);
            match tab {
                General => p.draw_icon_settings(icon, ink),
                Shortcuts => keyboard(p, icon, ink),
                Layout => p.draw_layout_glyph(icon, ArrangementKind::Grid, ink),
                LiveGroup => p.draw_icon_link(icon, ink),
                Appearance => {
                    p.stroke_circle(icon.x + 9., icon.y + 9., 7., 1.3, ink);
                    p.push_clip(icon.split_left(9., 0.).0);
                    p.fill_capsule(icon.inset_all(2.), ink);
                    p.pop_clip();
                }
                Diagnostics => {
                    p.stroke_circle(icon.x + 9., icon.y + 9., 7., 1.3, ink);
                    p.fill_capsule(DipRect::new(icon.x + 8., icon.y + 4.5, 2., 2.), ink);
                    p.draw_line_round(
                        icon.x + 9.,
                        icon.y + 9.,
                        icon.x + 9.,
                        icon.y + 13.,
                        1.6,
                        ink,
                    );
                }
            }
            (r.split_left(44., 0.).1, TextAlign::Left)
        } else {
            (r, TextAlign::Center)
        };
        p.draw_text(
            if !side && tab == Diagnostics {
                "诊断"
            } else if !side && tab == Layout {
                "排布"
            } else {
                name
            },
            label,
            TextStyle::SmallMedium,
            ink,
            align,
            true,
        );
        if tab == Shortcuts && !view.os_conflicts.is_empty() {
            p.fill_capsule(DipRect::new(r.right() - 12., r.y + 6., 6., 6.), pal.crimson);
        }
        hits.push(r, target);
    }
}

fn alternative(view: &SettingsView<'_>, slot: HotkeySlot) -> Option<HotkeyCombo> {
    use crate::settings::{MOD_ALT_BIT, MOD_CTRL_BIT, MOD_SHIFT_BIT};
    let modifiers = MOD_CTRL_BIT | MOD_SHIFT_BIT | MOD_ALT_BIT;
    let keys = &view.settings.hotkeys;
    let old = keys.binding(slot).combo;
    [
        HotkeyCombo::ctrl_shift(old.vk),
        HotkeyCombo::ctrl_alt(old.vk),
        HotkeyCombo::new(modifiers, old.vk),
        HotkeyCombo::new(modifiers, b'1' as u32 + slot as u32),
    ]
    .into_iter()
    .find(|&c| {
        c != old
            && keys.duplicate_conflict(slot, c).is_none()
            && !view
                .os_conflicts
                .iter()
                .any(|err| err.shortcut == c.format_label())
    })
}

pub(super) fn paint(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    backdrop: BackdropKind,
    view: &SettingsView<'_>,
    hits: &mut HitMap,
    scroll: f32,
) -> f32 {
    let bounds = p.bounds_dip;
    let side = bounds.w >= 724. && bounds.h >= 400.;
    p.fill_rounded_rect(bounds.inset_all(p.one_px()), corner::WIDE, pal.rail_bg);
    let x = if side { SIDEBAR_W_DIP + 18. } else { 12. };
    let top = if side {
        66.
    } else if bounds.w < 506. {
        130.
    } else {
        94.
    };
    let body = DipRect::new(
        x,
        top,
        bounds.w - x - if side { 20. } else { 12. },
        (bounds.h - top - 70.).max(1.),
    );
    let width = body.w - if body.w >= 500. { 48. } else { 28. };
    let mut page = Page {
        p,
        pal,
        view,
        hits,
        width,
    };
    let (first, second) = page.heights();
    let limit = (first + 8. + second - body.h).max(0.);
    let scroll = scroll.min(limit);
    let a = band(body, -scroll, first);
    let b = band(body, first + 8. - scroll, second);
    let sheet = bounds.inset_all(if side { 9. } else { 5. });
    let surface = pal.hud_fill(backdrop);
    let linked = view.tab == Shortcuts && limit <= 0. && b.y > 332. && b.y + 30. < body.bottom();
    page.p.panel_layer(surface, || {
        if linked {
            let (keys, drag) = sheet.split_top(a.bottom() - sheet.y, 8.);
            page.p.fill_rounded_rect(keys, corner::PANEL, surface);
            page.p.fill_rounded_rect(drag, corner::PANEL, surface);
            page.p.panel_joint(keys, drag, Relation::Pair, surface);
        } else {
            page.p.fill_rounded_rect(sheet, corner::PANEL, surface);
        }
    });
    page.p.push_clip(body);
    let inset = (body.w - width) / 2.;
    if !linked {
        page.rule(band(b.inset(inset, 0.), -4., 1.));
    }
    page.content(a.inset(inset, 0.), b.inset(inset, 0.), backdrop);
    page.p.pop_clip();
    hits.clip(body);
    scroll_thumb(p, pal, body, scroll, limit);
    let head = DipRect::new(32., 6., 160., if side { 66. } else { 44. });
    p.draw_paneset_mark(head.x, head.y + head.h / 2. - 12., 24., pal.accent);
    p.draw_text(
        "PaneSet",
        head.split_left(34., 0.).1,
        TextStyle::Brand,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    if side {
        let title = TABS.iter().find(|(tab, _)| *tab == view.tab).unwrap().1;
        p.draw_text(
            title,
            DipRect::new(x + inset, 6., 200., 66.),
            TextStyle::Heading,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );
    }
    let close = DipRect::new(bounds.w - 62., if side { 21. } else { 8. }, 36., 36.);
    if view.hovered == Some(HitTarget::SettingsClose.into()) {
        p.fill_rounded_rect(close, corner::CONTROL, pal.crimson_soft);
    }
    p.draw_icon_close(close.inset_all(11.), pal.ink_primary);
    hits.push(close, HitTarget::SettingsClose);
    nav(p, pal, view, hits, side);
    let footer = band(body.inset(inset, 0.), body.h + 6., 50.);
    let mut info = if matches!(view.tab, General | Diagnostics) {
        footer
    } else {
        let (left, reset) = footer.split_right(if footer.w < 460. { 96. } else { 150. }, 10.);
        let reset = reset.inset(0., 7.);
        p.draw_icon_undo(reset.split_left(28., 0.).0.inset_all(4.), pal.ink_primary);
        p.draw_text(
            if reset.w < 120. {
                "恢复默认"
            } else {
                "恢复此页默认设置"
            },
            reset.split_left(28., 0.).1,
            TextStyle::SmallMedium,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );
        hits.push(reset, HitTarget::SettingsResetDefaults);
        left
    };

    if view.tab == Shortcuts && info.w >= 300. {
        let (show, rest) = info.split_left(114., 8.);
        info = rest;
        let show = show.inset(0., 7.);
        keyboard(
            p,
            DipRect::new(show.x + 4., show.y + 9., 18., 18.),
            pal.ink_secondary,
        );
        p.draw_text(
            "选窗快捷键",
            show.split_left(30., 0.).1,
            TextStyle::Small,
            pal.ink_secondary,
            TextAlign::Left,
            true,
        );
        hits.push(show, SettingsAction::ShowKeys);
    }
    let hint_visible = hits
        .bounds_for(SettingsAction::TrySelect)
        .is_some_and(|r| r.h >= 24.);
    let row_help = if view.tab == Shortcuts && view.recording_slot.is_none() && !hint_visible {
        view.shortcut_help()
    } else {
        None
    };
    let feedback =
        view.inline_feedback
            .or(row_help.as_deref())
            .unwrap_or(if view.recording_slot.is_some() {
                if hint_visible {
                    ""
                } else {
                    "按下组合键，Esc 取消录制"
                }
            } else if view.tab == Shortcuts && !view.os_conflicts.is_empty() {
                "可改用建议组合。"
            } else if limit > 0. {
                "滚轮或 PgUp / PgDn 翻页"
            } else {
                ""
            });
    if let Some(action) = view.hovered
        && action.slot().is_none()
        && !matches!(
            action,
            SettingsAction::Control(HitTarget::SettingsClose | HitTarget::SettingsTab(_))
        )
        && let Some(r) = hits.bounds_for(action)
    {
        p.fill_rounded_rect(r, corner::CONTROL, pal.ink_primary.with_alpha(0.045));
    }
    if let Some(r) = view.focus.and_then(|focus| hits.bounds_for(focus)) {
        let ring = if matches!(
            view.focus,
            Some(SettingsAction::Control(HitTarget::SettingsRecordHotkey(_)))
        ) {
            r.inset(-7., 2.)
        } else {
            r.inset_all(1.)
        };
        p.stroke_rounded_rect(ring, corner::CONTROL, 1.6, pal.accent_ring);
    }
    let rows = lines(p.ctx, feedback, TextStyle::Caption, info.w);
    for (i, t) in rows.iter().take(3).enumerate() {
        p.draw_text(
            t,
            band(
                info,
                if rows.len() > 2 {
                    16. * i as f32
                } else if rows.len() > 1 {
                    5. + 20. * i as f32
                } else {
                    15.
                },
                20.,
            ),
            TextStyle::Caption,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );
    }
    limit
}

impl SettingsView<'_> {
    fn shortcut_help(&self) -> Option<String> {
        let slot = self
            .hovered
            .and_then(SettingsAction::slot)
            .or_else(|| self.focus.and_then(SettingsAction::slot))?;
        let binding = self.settings.hotkeys.binding(slot);
        let desc = if slot == HotkeySlot::ToggleHud {
            "从所有屏幕选窗，确认后排布"
        } else {
            slot.description()
        };
        Some(match shortcut_hint(self.settings, binding.combo) {
            Some(scope) if binding.enabled => format!("{desc}。{scope}"),
            _ => desc.to_owned(),
        })
    }
}

struct Page<'a, 'ctx> {
    p: &'a mut FramePainter<'ctx>,
    pal: &'a Palette,
    view: &'a SettingsView<'a>,
    hits: &'a mut HitMap,
    width: f32,
}

impl Page<'_, '_> {
    fn heights(&self) -> (f32, f32) {
        let small = self.width < 458.;
        match self.view.tab {
            General => (140., 186.),
            Shortcuts => {
                let rows = HotkeySlot::ALL
                    .into_iter()
                    .map(|slot| self.key_height(slot))
                    .sum::<f32>();
                (
                    48. + rows + if small { 74. } else { 42. },
                    self.drag_height(),
                )
            }
            Layout => (if small { 232. } else { 194. }, self.drag_height() + 44.),
            LiveGroup => (158., 136.),
            Appearance => (178., 224.),
            Diagnostics => {
                let path = crate::settings::default_settings_path();
                let n = lines(
                    self.p.ctx,
                    &path.to_string_lossy(),
                    TextStyle::Small,
                    self.width,
                )
                .len();
                (
                    if small { 234. } else { 204. },
                    if small { 228. } else { 188. } + n as f32 * 22.,
                )
            }
        }
    }
    fn text(&self, r: DipRect, s: &str, style: TextStyle, color: Rgba) {
        self.p.draw_text(s, r, style, color, TextAlign::Left, true);
    }
    fn title(&self, r: DipRect, s: &str) {
        self.text(
            band(r, 12., 32.),
            s,
            TextStyle::BodySemiBold,
            self.pal.ink_primary,
        );
    }
    fn note(&self, r: DipRect, s: &str) {
        for (i, line) in lines(self.p.ctx, s, TextStyle::Small, r.w)
            .into_iter()
            .enumerate()
        {
            self.text(
                band(r, i as f32 * 21., 21.),
                line,
                TextStyle::Small,
                self.pal.ink_secondary,
            );
        }
    }
    fn rule(&self, r: DipRect) {
        self.p
            .draw_line(r.x, r.y, r.right(), r.y, self.p.one_px(), self.pal.divider);
    }
    fn switch(&mut self, r: DipRect, on: bool, target: impl Into<SettingsAction>, key: usize) {
        let track = DipRect::new(r.right() - 36., r.y + (r.h - 20.) / 2., 36., 20.);
        let t = self.p.motion.value(Track::Toggle(key), u8::from(on) as f32);
        self.p
            .fill_capsule(track, self.pal.border_strong.mix(self.pal.accent, t));
        self.p.fill_capsule(
            DipRect::new(track.x + 3. + 16. * t, track.y + 3., 14., 14.),
            self.pal.hud_bg_solid,
        );
        self.hits.push(r, target);
    }
    fn content(&mut self, a: DipRect, b: DipRect, backdrop: BackdropKind) {
        let s = self.view.settings;
        match self.view.tab {
            General => {
                self.title(a, "启动方式");
                self.text(
                    band(a, 52., 24.),
                    "手动启动",
                    TextStyle::BodyMedium,
                    self.pal.ink_primary,
                );
                self.note(
                    band(a, 80., 50.),
                    "预览版独立运行，不更改 Windows 登录启动项。",
                );
                self.title(b, "通知区域");
                self.note(
                    band(b, 54., 48.),
                    "单击托盘图标打开菜单，可选窗、排布或恢复窗口。",
                );
                self.rule(band(b, 112., 1.));
                self.note(
                    band(b, 126., 48.),
                    "关闭设置后继续运行。要结束运行，请在托盘菜单中选择「退出」。",
                );
            }
            Shortcuts => {
                self.shortcuts(a);
                self.drag(b);
            }
            Layout => {
                self.layout(a);
                self.drag(b);
            }
            LiveGroup => {
                self.title(a, "排布后联动");
                let row = band(a, 94., 42.);
                self.rule(row);
                self.text(
                    row,
                    "默认创建活组",
                    TextStyle::BodyMedium,
                    self.pal.ink_primary,
                );
                self.switch(
                    row,
                    s.default_live_group,
                    HitTarget::SettingsToggleDefaultLiveGroup,
                    7,
                );
                self.note(
                    band(a, 46., 48.),
                    "同组窗口一起置前，拖动中缝可联动调整大小。",
                );
                self.title(b, "同步滚动");
                self.note(
                    band(b, 54., 66.),
                    "在活组工具条中开启同步滚动。当前支持符合条件的 Chrome 和 Edge 窗口。",
                );
            }
            Appearance => self.appearance(a, b, backdrop),
            Diagnostics => self.diagnostics(a, b),
        }
    }
    fn conflict(&self, slot: HotkeySlot) -> Option<&HotkeyConflict> {
        let binding = self.view.settings.hotkeys.binding(slot);
        self.view.os_conflicts.iter().find(|c| {
            binding.enabled
                && c.action_label == slot.label()
                && c.shortcut == binding.combo.format_label()
        })
    }

    fn key_height(&self, slot: HotkeySlot) -> f32 {
        let base = if self.width < 458. { 82. } else { 48. };
        let warning = self.conflict(slot).is_some()
            || slot == HotkeySlot::Undo && self.view.settings.hotkeys.has_photoshop_undo_conflict();
        base + if !warning {
            0.
        } else if self.width < 458. {
            70.
        } else {
            36.
        }
    }

    fn link(&mut self, r: DipRect, text: &str, action: SettingsAction) {
        let ink = if self.view.hovered == Some(action) || self.view.focus == Some(action) {
            self.pal.accent
        } else {
            self.pal.ink_primary
        };
        self.p.draw_text(
            text,
            r.split_right(20., 0.).0,
            TextStyle::SmallMedium,
            ink,
            TextAlign::Right,
            true,
        );
        let x = r.right() - 9.;
        let y = r.y + r.h / 2.;
        self.p.draw_line_round(x, y - 4., x + 4., y, 1.3, ink);
        self.p.draw_line_round(x, y + 4., x + 4., y, 1.3, ink);
        self.hits.push(r, action);
    }

    fn shortcuts(&mut self, r: DipRect) {
        let pal = self.pal;
        self.title(r, "键盘选窗");
        self.p.draw_text(
            "点击键位编辑",
            band(r, 12., 32.),
            TextStyle::Caption,
            pal.ink_secondary,
            TextAlign::Right,
            true,
        );
        let stacked = r.w < 458.;
        let mut y = 48.;
        for slot in [
            HotkeySlot::SelectScreen,
            HotkeySlot::ToggleHud,
            HotkeySlot::ArrangeScreen,
            HotkeySlot::ArrangeMru2,
            HotkeySlot::Undo,
        ] {
            let row = band(r, y, if stacked { 82. } else { 48. });
            y += self.key_height(slot);
            let binding = self.view.settings.hotkeys.binding(slot);
            let value = binding.combo.format_label();
            let caps = Keycaps::new(self.p.ctx, &value);
            let recording = self.view.recording_slot == Some(slot);
            let active = recording
                || [self.view.focus, self.view.hovered]
                    .into_iter()
                    .flatten()
                    .any(|a| a.slot() == Some(slot));
            let edit = HitTarget::SettingsRecordHotkey(slot);
            let conflict = self.conflict(slot).is_some();
            let ink = if conflict {
                pal.crimson
            } else {
                pal.ink_primary
            };
            let caption = if stacked { band(row, 0., 38.) } else { row };
            let keys = if stacked {
                band(row, 38., 40.)
            } else {
                row.split_right((caps.width + 4.).max(144.).min(row.w - 180.), 0.)
                    .1
            };
            let toggle = if stacked {
                caption.split_right(52., 0.).1
            } else {
                row.split_right(keys.w, 6.)
                    .0
                    .split_right(52., 0.)
                    .1
                    .inset(0., 6.)
            };
            if active {
                self.p
                    .fill_rounded_rect(row.inset(-10., 1.), corner::TILE, pal.accent_softer);
            }
            self.text(caption, slot.label(), TextStyle::Body, ink);
            self.hits.push(row, edit);
            if active {
                self.p.draw_text(
                    if binding.enabled { "停用" } else { "启用" },
                    toggle,
                    TextStyle::SmallMedium,
                    if self.view.hovered == Some(HitTarget::SettingsToggleHotkey(slot).into()) {
                        pal.accent
                    } else {
                        pal.ink_secondary
                    },
                    TextAlign::Center,
                    true,
                );
            }
            self.hits.toggle(toggle, slot, active);
            if recording {
                let (prompt, close) = keys.split_right(32., 6.);
                let prompt = prompt.inset(0., (prompt.h - 32.) / 2.);
                self.p
                    .fill_rounded_rect(prompt, corner::CONTROL, pal.hud_bg_solid);
                self.p.draw_text(
                    "请按组合键",
                    prompt,
                    TextStyle::SmallMedium,
                    pal.accent,
                    TextAlign::Center,
                    true,
                );
                self.p
                    .draw_icon_close(close.inset(11., (close.h - 10.) / 2.), pal.ink_primary);
            } else if binding.enabled || active {
                let mut colors = *pal;
                colors.kbd_bg = if active {
                    pal.hud_bg_solid
                } else {
                    pal.accent_softer
                };
                colors.kbd_border = colors.kbd_bg;
                caps.draw(
                    self.p,
                    &colors,
                    keys,
                    if binding.enabled {
                        ink
                    } else {
                        pal.ink_secondary
                    },
                );
            } else {
                self.p.draw_text(
                    "已停用",
                    keys,
                    TextStyle::Small,
                    pal.ink_secondary,
                    TextAlign::Right,
                    true,
                );
            }
            let photoshop = slot == HotkeySlot::Undo
                && self.view.settings.hotkeys.has_photoshop_undo_conflict();
            if conflict || photoshop {
                let area = band(r, row.bottom() - r.y, 36.);
                let (reason, fix) = if stacked {
                    (band(area, 0., 32.), band(area, 32., 34.))
                } else {
                    area.split_right(190., 6.)
                };
                self.text(
                    reason,
                    self.conflict(slot)
                        .map(|c| c.reason.as_str())
                        .unwrap_or("Ctrl+Alt+Z 可能与 Photoshop 冲突"),
                    TextStyle::Caption,
                    if conflict {
                        pal.crimson
                    } else {
                        pal.ink_secondary
                    },
                );
                if let Some(combo) = alternative(self.view, slot) {
                    let action = if photoshop && combo == HotkeyCombo::ctrl_shift(b'Z' as u32) {
                        HitTarget::SettingsFixPhotoshopUndo.into()
                    } else {
                        SettingsAction::Suggest(slot, combo)
                    };
                    self.p.draw_text(
                        &format!("改用 {}", combo.format_label()),
                        fix,
                        TextStyle::SmallMedium,
                        pal.accent,
                        TextAlign::Right,
                        true,
                    );
                    self.hits.push(fix, action);
                }
            }
        }
        let strip = band(r, y, 42.);
        let (hint, trial) = if stacked {
            (strip, band(strip, 40., 32.).split_right(88., 0.).1)
        } else {
            strip.split_right(88., 8.)
        };
        let message = if self.view.recording_slot.is_some() {
            "按下新的组合键，按 Esc 取消。".to_owned()
        } else if let Some(help) = self.view.shortcut_help() {
            help
        } else if self.view.settings.hotkeys.screen_select.enabled {
            format!(
                "按 {} 选窗，再按字母加选。",
                self.view
                    .settings
                    .hotkeys
                    .screen_select
                    .combo
                    .format_label()
            )
        } else {
            "本屏选窗已停用，可从托盘菜单选窗。".to_owned()
        };
        let icon = DipRect::new(hint.x, hint.y + 12., 18., 18.);
        if self.width < 406. {
            self.hits
                .push(icon.inset_all(-4.), SettingsAction::ShowKeys);
        }
        if self.view.recording_slot.is_some() {
            keyboard(self.p, icon, pal.ink_secondary);
        } else {
            self.p
                .stroke_circle(icon.x + 9., icon.y + 9., 6.5, 1., pal.ink_secondary);
            self.p.draw_text(
                "i",
                icon,
                TextStyle::Caption,
                pal.ink_secondary,
                TextAlign::Center,
                true,
            );
        }
        let text = hint.split_left(25., 0.).1;
        let hint_lines = lines(self.p.ctx, &message, TextStyle::Caption, text.w);
        for (i, line) in hint_lines.iter().take(2).enumerate() {
            self.text(
                band(
                    text,
                    if hint_lines.len() > 1 {
                        1. + i as f32 * 19.
                    } else {
                        11.
                    },
                    20.,
                ),
                line,
                TextStyle::Caption,
                pal.ink_secondary,
            );
        }
        self.link(trial, "试选窗口", SettingsAction::TrySelect);
    }

    fn drag_height(&self) -> f32 {
        if self.width < 374. {
            238.
        } else if self.width < 510. {
            190.
        } else {
            150.
        }
    }

    fn drag(&mut self, r: DipRect) {
        let s = self.view.settings;
        let pal = self.pal;
        let layout = self.view.tab == Layout;
        self.title(r, "拖动排布");
        let row = band(r, 10., 36.)
            .split_right(if layout { 146. } else { 48. }, 0.)
            .1;
        if layout {
            self.text(row, "显示投放分区", TextStyle::Small, pal.ink_secondary);
        }
        self.switch(row, s.drag_enabled, HitTarget::SettingsToggleDragEnabled, 6);
        let stacked = self.width < 374.;
        let y = if self.width < 510. || layout {
            96.
        } else {
            74.
        };
        let row = band(r, y, 34.);
        let keys = if layout && !stacked {
            row.split_right(244., 0.).1
        } else {
            row.split_left(258., 0.).0
        };
        let trial = if stacked {
            band(r, y + 40., 34.).split_right(90., 0.).1
        } else if layout {
            row.split_left(96., 0.).0
        } else {
            row.split_right(90., 0.).1
        };
        let practice = self.view.practice != Practice::Off;
        let label = s.drag_modifier.label();
        let description = if !s.drag_enabled {
            format!("投放分区已关闭，仍保留修饰键 {label}。")
        } else if practice {
            format!("按住 {label} 拖动示例窗口，或聚焦分区后按 {label}+Enter。")
        } else {
            format!("按住 {label} 拖动标题栏。先松鼠标投放，先松修饰键继续移动。")
        };
        self.note(band(r, 45., 48.), &description);
        if s.drag_enabled {
            self.link(
                trial,
                if practice {
                    "结束试拖"
                } else {
                    "试拖窗口"
                },
                SettingsAction::TryDrag,
            );
        }
        if practice {
            for (i, title) in ["左侧", "右侧"].into_iter().enumerate() {
                let zone = keys.grid_cell(2, 6., 0., keys.h, i);
                let action = SettingsAction::Zone(i);
                let placed = self.view.practice == Practice::Placed(i)
                    || (self.view.practice == Practice::Ready && i == 0);
                let hot = self.view.hovered == Some(action);
                self.p.fill_rounded_rect(
                    zone,
                    corner::CONTROL,
                    if placed || hot {
                        pal.accent_soft
                    } else {
                        pal.accent_softer
                    },
                );
                self.p.draw_text(
                    if placed { "示例窗口" } else { title },
                    zone,
                    TextStyle::SmallMedium,
                    pal.ink_primary,
                    TextAlign::Center,
                    true,
                );
                self.hits.push(zone, action);
            }
        } else {
            for (idx, key) in DragModifier::KEYS.into_iter().enumerate() {
                let cell = keys.grid_cell(4, 6., 0., keys.h, idx);
                let t = self.p.motion.value(
                    Track::Toggle(20 + idx),
                    u8::from(s.drag_modifier.contains(key)) as f32,
                );
                self.p.fill_rounded_rect(
                    cell,
                    corner::CONTROL,
                    pal.accent_softer.mix(pal.ink_primary, t),
                );
                self.p.draw_text(
                    key.label(),
                    cell,
                    TextStyle::SmallMedium,
                    pal.ink_primary.mix(pal.hud_bg_solid, t),
                    TextAlign::Center,
                    true,
                );
                self.hits.push(cell, HitTarget::SettingsDragModifier(key));
            }
        }
        let hint = if practice {
            "试拖只移动示例窗口。按 Esc 退出。"
        } else if !s.drag_enabled {
            "开启投放分区后可试拖。"
        } else if s.drag_modifier.contains(DragModifier::Win) {
            "含 Win 时，数字键由系统处理。用滚轮或划过模板切换布局。"
        } else if s.drag_modifier.is_fancyzones_conflict_risk() {
            "拖动时按 1–6 切换模板。Shift 可能与 FancyZones 冲突。"
        } else {
            "拖动时按 1–6、滚动滚轮或划过模板切换布局。"
        };
        self.note(band(r, y + if stacked { 80. } else { 42. }, 44.), hint);
    }

    fn layout(&mut self, r: DipRect) {
        use ArrangementKind::*;
        let pal = self.pal;
        let s = self.view.settings;
        self.title(r, "布局与间距");
        let narrow = r.w < 458.;
        for (i, label) in ["默认布局", &format!("窗口间距   {} px", s.gap_px)]
            .into_iter()
            .enumerate()
        {
            let row = band(
                r,
                48. + i as f32 * if narrow { 86. } else { 64. },
                if narrow { 80. } else { 64. },
            );
            if i > 0 {
                self.rule(row);
            }
            let (title, bar) = if narrow {
                (band(row, 2., 32.), band(row, 36., 40.))
            } else {
                row.split_right(328., 8.)
            };
            self.text(title, label, TextStyle::BodyMedium, pal.ink_primary);
            let bar = bar.inset(0., (bar.h - 40.) * 0.5);
            self.p.fill_rounded_rect(bar, corner::TILE, pal.rail_bg);
            for j in 0..4 {
                let kind = [Automatic, Columns, MainAndOthers, Grid][j];
                let gap = [0, 6, 12, 16][j];
                let (target, active, value) = if i == 0 {
                    (
                        HitTarget::SettingsDefaultLayout(kind),
                        kind == s.default_layout,
                        ["自动", "等宽", "主辅", "网格"][j],
                    )
                } else {
                    (
                        HitTarget::SettingsGap(gap),
                        gap == s.gap_px,
                        ["0", "6", "12", "16"][j],
                    )
                };
                let cell = bar.inset_all(3.).grid_cell(4, 2., 0., 34., j);
                if active {
                    self.p
                        .fill_rounded_rect(cell, corner::CONTROL, pal.elevated);
                }
                let ink = if active {
                    pal.ink_primary
                } else {
                    pal.ink_secondary
                };
                let text = if i == 0 && cell.w >= 66. {
                    self.p.draw_layout_glyph(
                        DipRect::new(cell.x + 8., cell.y + 9., 16., 16.),
                        kind,
                        ink,
                    );
                    cell.split_left(21., 0.).1
                } else {
                    cell
                };
                self.p.draw_text(
                    value,
                    text,
                    TextStyle::SmallMedium,
                    ink,
                    TextAlign::Center,
                    true,
                );
                self.hits.push(cell, target);
            }
        }
    }
    fn appearance(&mut self, r: DipRect, b: DipRect, backdrop: BackdropKind) {
        let pal = self.pal;
        self.title(r, "主题");
        self.p.draw_text(
            &format!("显示缩放  {:.0}%", self.p.scale.factor() * 100.),
            band(r, 12., 32.),
            TextStyle::Small,
            pal.ink_secondary,
            TextAlign::Right,
            true,
        );
        let light = Palette::for_mode(if self.view.settings.paper_white {
            ThemeMode::Paper
        } else {
            ThemeMode::Light
        });
        let dark = Palette::for_mode(ThemeMode::Dark);
        for (i, (pref, name)) in [
            (ThemePreference::System, "跟随系统"),
            (ThemePreference::Light, "浅色"),
            (ThemePreference::Dark, "深色"),
        ]
        .into_iter()
        .enumerate()
        {
            let cell = band(r, 52., 110.).grid_cell(3, 10., 0., 110., i);
            let selected = pref == self.view.settings.theme;
            self.p.fill_rounded_rect(
                cell,
                corner::TILE,
                if selected { pal.accent_soft } else { pal.inset },
            );
            if selected {
                self.p
                    .stroke_rounded_rect(cell, corner::TILE, 1.5, pal.accent);
            }
            let sample = cell.inset(7., 0.).split_top(76., 0.).0.inset(0., 7.);
            let draw = |colors: &Palette| {
                self.p
                    .fill_rounded_rect(sample, corner::KEY, colors.rail_bg);
                let first = sample.inset(8., 8.).split_top(24., 0.).0;
                let second = band(first, 28., 18.);
                self.p
                    .fill_rounded_rect(first, corner::KEY, colors.hud_bg_solid);
                self.p
                    .fill_rounded_rect(second, corner::KEY, colors.hud_bg_solid);
                self.p
                    .panel_joint(first, second, Relation::Tight, colors.hud_bg_solid);
                self.p.fill_capsule(
                    first.inset(6., 9.).split_left(first.w * 0.4, 0.).0,
                    colors.accent,
                );
            };
            draw(if i == 2 { &dark } else { &light });
            if i == 0 {
                self.p.push_clip(sample.split_right(sample.w / 2., 0.).1);
                draw(&dark);
                self.p.pop_clip();
            }
            self.p.draw_text(
                name,
                band(cell, 74., 28.),
                TextStyle::SmallMedium,
                if selected {
                    pal.accent_strong
                } else {
                    pal.ink_primary
                },
                TextAlign::Center,
                true,
            );
            self.hits.push(cell, HitTarget::SettingsTheme(pref));
        }
        let enabled = backdrop != BackdropKind::SolidFallback;
        let value = pal.transparency_percent(backdrop);
        let narrow = b.w < 460.;
        let row = band(b, if narrow { 54. } else { 36. }, 38.);
        let (title, controls) = if narrow {
            (band(b, 12., 34.), row)
        } else {
            row.split_right(354., 8.)
        };
        self.text(
            title,
            "背景透明度",
            TextStyle::BodySemiBold,
            pal.ink_primary,
        );
        let (minus, rest) = controls.split_left(32., 6.);
        let (rest, number) = rest.split_right(42., 6.);
        let (track, plus) = rest.split_right(32., 6.);
        let ink = if enabled {
            pal.accent
        } else {
            pal.ink_tertiary
        };
        for (r, label, step) in [(minus, "−", -1), (plus, "+", 1)] {
            self.p.fill_rounded_rect(r, corner::CONTROL, pal.inset);
            self.p.draw_text(
                label,
                r,
                TextStyle::BodySemiBold,
                ink,
                TextAlign::Center,
                true,
            );
            if enabled {
                self.hits.push(r, HitTarget::SettingsTransparencyStep(step));
            }
        }
        let rail = track.inset(8., 17.);
        let w = rail.w * value as f32 / MAX_TRANSPARENCY as f32;
        self.p.fill_capsule(rail, pal.border_strong);
        self.p.fill_capsule(rail.split_left(w, 0.).0, ink);
        let knob = DipRect::new(rail.x + w - 8., rail.y - 6., 16., 16.);
        self.p.fill_capsule(knob, ink);
        self.p.fill_capsule(knob.inset_all(3.), pal.hud_bg_solid);
        if enabled {
            self.hits.push(track, HitTarget::SettingsTransparency);
        }
        self.p.draw_text_tabular(
            &format!("{value}%"),
            number,
            TextStyle::SmallMedium,
            ink,
            TextAlign::Right,
            true,
        );
        self.note(
            band(b, if narrow { 99. } else { 88. }, 48.),
            if enabled {
                "仅调整面板背景，文字、图标和窗口预览保持清晰。"
            } else {
                "系统透明效果不可用，当前使用不透明背景。"
            },
        );
        let paper = band(b, 154., 48.);
        self.rule(paper);
        self.text(paper, "纸白", TextStyle::BodyMedium, pal.ink_primary);
        self.text(
            paper.split_left(52., 0.).1.split_right(44., 0.).0,
            "仅用于浅色主题",
            TextStyle::Small,
            pal.ink_secondary,
        );
        self.switch(
            paper,
            self.view.settings.paper_white,
            SettingsAction::TogglePaperWhite,
            8,
        );
    }
    fn diagnostics(&self, a: DipRect, b: DipRect) {
        let status = self.view.status;
        let daemon = status
            .map(|s| {
                format!(
                    "PID {} · {} 个显示器 · {} 个窗口",
                    s.pid, s.display_count, s.window_count
                )
            })
            .unwrap_or_else(|| "未连接".into());
        self.title(a, "关于 PaneSet");
        self.title(b, "环境与配置");
        let narrow = self.width < 458.;
        let h = if narrow { 60. } else { 46. };
        for (r, items) in [
            (
                a,
                &[
                    ("预览版", env!("CARGO_PKG_VERSION")),
                    ("守护进程", &daemon),
                    ("权限", "跟随当前用户权限"),
                ][..],
            ),
            (
                b,
                &[
                    ("绘制方式", "Direct2D · DirectComposition · DWM"),
                    (
                        "窗口隐藏",
                        if status.is_some_and(|s| s.capabilities.cloak_supported) {
                            "DWM 隐藏"
                        } else {
                            "标准隐藏"
                        },
                    ),
                ][..],
            ),
        ] {
            for (i, &(title, value)) in items.iter().enumerate() {
                let row = band(r, 46. + i as f32 * h, h);
                if i > 0 {
                    self.rule(row);
                }
                let (name, data) = if narrow {
                    (band(row, 6., 22.), band(row, 30., 24.))
                } else {
                    row.split_left(108., 10.)
                };
                self.text(name, title, TextStyle::SmallMedium, self.pal.ink_primary);
                self.text(data, value, TextStyle::Small, self.pal.ink_secondary);
            }
        }
        let last = band(b, 46. + 2. * h, 40.);
        self.rule(last);
        self.text(
            last,
            "配置文件",
            TextStyle::SmallMedium,
            self.pal.ink_primary,
        );
        self.note(
            band(last, 38., 42.),
            &crate::settings::default_settings_path().to_string_lossy(),
        );
    }
}
