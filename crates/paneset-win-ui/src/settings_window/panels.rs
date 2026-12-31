use super::controls::{Keycaps, brand, lines, scroll_thumb, workspace};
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
        VK_NUMPAD6, VK_OEM_COMMA, VK_R, VK_RETURN, VK_S, VK_UP, VK_Z,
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
        DipRect::new(16., 76., SIDEBAR_W_DIP - 16., bounds.h - 96.)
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
        let ink = if active { pal.accent } else { pal.ink_primary };
        if active {
            p.fill_rounded_rect(r, corner::TILE, pal.hud_bg_solid);
            let marker = if side {
                DipRect::new(r.x + 5., r.y + (r.h - 18.) / 2., 3., 18.)
            } else {
                DipRect::new(r.x + (r.w - 16.) / 2., r.bottom() - 4., 16., 2.)
            };
            p.fill_capsule(marker, pal.accent);
        } else if view.hovered == Some(target) {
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
    if side && bounds.h >= 578. && view.tab == Shortcuts {
        let hints = strip.inset(12., 0.);
        p.draw_text(
            "选窗时",
            band(hints, 268., 24.),
            TextStyle::SmallMedium,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );
        for (idx, (key, text)) in [
            ("Ctrl+F", "搜索"),
            ("Shift+Enter", "勾选后继续"),
            ("字母键", "选择窗口"),
            ("Alt", "查看快捷键"),
            ("Enter", "排布"),
            ("Esc", "取消"),
        ]
        .into_iter()
        .enumerate()
        {
            let r = band(hints, 296. + idx as f32 * 24., 24.);
            p.draw_text(
                key,
                r,
                TextStyle::Caption,
                pal.ink_secondary,
                TextAlign::Left,
                true,
            );
            p.draw_text(
                text,
                r,
                TextStyle::Caption,
                pal.ink_secondary,
                TextAlign::Right,
                true,
            );
        }
    }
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
    workspace(p, pal, crate::panels::settings_canvas(pal));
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
    page.p.push_clip(body);
    page.p.fill_rounded_rect(a, corner::PANEL, pal.hud_bg_solid);
    page.p.fill_rounded_rect(b, corner::PANEL, pal.hud_bg_solid);
    page.p.panel_joint(a, b, Relation::Child, pal.hud_bg_solid);
    let inset = (body.w - width) / 2.;
    page.content(a.inset(inset, 0.), b.inset(inset, 0.), backdrop);
    page.p.pop_clip();
    hits.clip(body);
    scroll_thumb(p, pal, body, scroll, limit);
    brand(
        p,
        pal,
        DipRect::new(20., 0., 188., if side { 66. } else { 52. }),
    );
    if side {
        let title = TABS.iter().find(|(tab, _)| *tab == view.tab).unwrap().1;
        p.draw_text(
            title,
            DipRect::new(x, 0., 200., 66.),
            TextStyle::Heading,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );
    }
    let close = DipRect::new(bounds.w - 54., if side { 15. } else { 8. }, 36., 36.);
    if view.hovered == Some(HitTarget::SettingsClose) {
        p.fill_rounded_rect(close, corner::CONTROL, pal.crimson_soft);
    }
    p.draw_icon_close(close.inset_all(11.), pal.ink_primary);
    hits.push(close, HitTarget::SettingsClose);
    nav(p, pal, view, hits, side);
    let footer = band(body, body.h + 6., 50.);
    let info = if matches!(view.tab, General | Diagnostics) {
        footer
    } else {
        let (left, reset) = footer.split_right(if body.w < 460. { 96. } else { 150. }, 10.);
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
    let feedback = view
        .inline_feedback
        .unwrap_or(if view.recording_slot.is_some() {
            "按下组合键，Esc 取消录制"
        } else if view.tab == Shortcuts && !view.os_conflicts.is_empty() {
            "快捷键注册失败，可从托盘菜单选窗。"
        } else if limit > 0. {
            "滚轮或 PgUp / PgDn 翻页"
        } else {
            ""
        });
    let rows = lines(p.ctx, feedback, TextStyle::Caption, info.w);
    for (i, t) in rows.iter().take(2).enumerate() {
        p.draw_text(
            t,
            band(
                info,
                if rows.len() > 1 {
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
                let fix = if self.view.settings.hotkeys.has_photoshop_undo_conflict() {
                    if small { 76. } else { 44. }
                } else {
                    0.
                };
                (
                    62. + self.key_height() * HotkeySlot::ALL.len() as f32 + fix,
                    self.drag_height(),
                )
            }
            Layout => (if small { 232. } else { 194. }, self.drag_height() + 44.),
            LiveGroup => (158., 136.),
            Appearance => (178., 158.),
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
    fn switch(&mut self, r: DipRect, on: bool, target: HitTarget, key: usize) {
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
    fn key_height(&self) -> f32 {
        if self.width < 550. { 90. } else { 52. }
    }

    fn shortcuts(&mut self, r: DipRect) {
        let pal = self.pal;
        self.title(r, "键盘选窗");
        if r.w >= 360. {
            self.p.draw_text(
                "点击键位修改快捷键",
                band(r, 12., 32.).split_right(30., 0.).0,
                TextStyle::Caption,
                pal.ink_secondary,
                TextAlign::Right,
                true,
            );
        }
        keyboard(
            self.p,
            DipRect::new(r.right() - 18., r.y + 19., 18., 18.),
            pal.ink_secondary,
        );
        let h = self.key_height();
        let stacked = h > 52.;
        let slots = [
            HotkeySlot::SelectScreen,
            HotkeySlot::ToggleHud,
            HotkeySlot::ArrangeScreen,
            HotkeySlot::ArrangeMru2,
            HotkeySlot::Undo,
        ];
        for (i, slot) in slots.into_iter().enumerate() {
            let row = band(r, 48. + i as f32 * h, h);
            if i > 0 {
                self.rule(row);
            }
            let binding = self.view.settings.hotkeys.binding(slot);
            let value = binding.combo.format_label();
            let caps = Keycaps::new(self.p.ctx, &value);
            let conflict = self
                .view
                .os_conflicts
                .iter()
                .find(|c| c.action_label == slot.label());
            let recording = self.view.recording_slot == Some(slot);
            let target = HitTarget::SettingsRecordHotkey(slot);
            let (left, toggle) = row.split_right(44., 6.);
            let (caption, edit) = if stacked {
                (band(left, 4., 44.), band(row, 50., 34.))
            } else {
                left.split_right((caps.width + 34.).max(144.), 8.)
            };
            let color = if conflict.is_some() {
                pal.crimson
            } else {
                pal.ink_primary
            };
            self.text(
                band(caption, (caption.h - 42.) / 2., 21.),
                slot.label(),
                TextStyle::BodyMedium,
                color,
            );
            let detail;
            let (hint, ink) = if recording {
                detail = format!("原键位 {value}，Esc 取消录制");
                (detail.as_str(), pal.ink_secondary)
            } else if let Some(err) = conflict {
                (err.reason.as_str(), pal.crimson)
            } else if !binding.enabled {
                ("已禁用，可点击右侧开关启用", pal.ink_secondary)
            } else if self.view.hovered == Some(target)
                && let Some(scope) = shortcut_hint(self.view.settings, binding.combo)
            {
                detail = scope;
                (detail.as_str(), pal.ink_secondary)
            } else {
                (slot.description(), pal.ink_secondary)
            };
            self.text(
                band(caption, caption.h / 2., 21.),
                hint,
                TextStyle::Caption,
                ink,
            );
            let edit = edit.inset(0., (edit.h - 34.) / 2.);
            if recording {
                self.p
                    .fill_rounded_rect(edit, corner::CONTROL, pal.accent_soft);
                self.p
                    .stroke_rounded_rect(edit, corner::CONTROL, 1., pal.accent);
                self.p.draw_text(
                    "请按下组合键",
                    edit,
                    TextStyle::SmallMedium,
                    pal.accent_strong,
                    TextAlign::Center,
                    true,
                );
            } else {
                let (keys, pen) = edit.split_right(20., 8.);
                let keys = keys.split_right(caps.width.min(keys.w), 0.).1;
                let ink = if binding.enabled {
                    if conflict.is_some() {
                        pal.crimson
                    } else {
                        pal.kbd_ink
                    }
                } else {
                    pal.ink_tertiary
                };
                caps.draw(
                    self.p,
                    pal,
                    if stacked {
                        DipRect::new(edit.x, edit.y, keys.w, edit.h)
                    } else {
                        keys
                    },
                    ink,
                );
                let x = pen.x + 4.;
                let y = pen.y + 11.;
                let c = if self.view.hovered == Some(target) {
                    pal.accent
                } else {
                    pal.ink_secondary
                };
                for (a, b) in [
                    ((0., 12.), (1., 8.)),
                    ((1., 8.), (9., 0.)),
                    ((9., 0.), (12., 3.)),
                    ((12., 3.), (4., 11.)),
                    ((4., 11.), (0., 12.)),
                    ((7., 2.), (10., 5.)),
                ] {
                    self.p
                        .draw_line_round(x + a.0, y + a.1, x + b.0, y + b.1, 1.1, c);
                }
            }
            self.hits.push(edit, target);
            self.switch(
                band(toggle, if stacked { 7. } else { (h - 36.) / 2. }, 36.),
                binding.enabled,
                HitTarget::SettingsToggleHotkey(slot),
                i,
            );
        }
        if self.view.settings.hotkeys.has_photoshop_undo_conflict() {
            let area = band(r, 48. + h * HotkeySlot::ALL.len() as f32, 40.);
            let (caption, fix) = if self.width < 458. {
                (band(area, 0., 30.), band(area, 32., 34.))
            } else {
                area.split_right(156., 6.)
            };
            self.text(
                caption,
                "Ctrl+Alt+Z 可能与 Photoshop 冲突",
                TextStyle::Small,
                pal.amber,
            );
            self.p.fill_rounded_rect(fix, corner::CONTROL, pal.inset);
            self.p.draw_text(
                "改用 Ctrl+Shift+Z",
                fix,
                TextStyle::SmallMedium,
                pal.accent,
                TextAlign::Center,
                true,
            );
            self.hits.push(fix, HitTarget::SettingsFixPhotoshopUndo);
        }
    }

    fn drag_height(&self) -> f32 {
        if self.width < 420. {
            216.
        } else if self.width < 500. {
            182.
        } else {
            150.
        }
    }

    fn drag(&mut self, r: DipRect) {
        let s = self.view.settings;
        let pal = self.pal;
        let layout = self.view.tab == Layout;
        self.title(r, "拖动排布");
        let row = band(r, 10., 36.).split_right(148., 0.).1;
        self.text(row, "显示投放分区", TextStyle::Small, pal.ink_secondary);
        self.switch(row, s.drag_enabled, HitTarget::SettingsToggleDragEnabled, 6);
        let wide = self.width >= 500.;
        let key_y = if layout {
            96.
        } else if wide {
            52.
        } else {
            78.
        };
        let row = band(r, key_y, 36.);
        let keys = if layout && wide {
            row.split_right(244., 0.).1
        } else {
            row.split_left(280., 0.).0
        };
        let label = format!("修饰键  ·  {}", s.drag_modifier.label());
        let caption = if layout && wide {
            row.split_right(254., 0.).0
        } else if wide {
            row.split_left(280., 18.).1
        } else {
            band(r, key_y - 29., 24.)
        };
        self.text(caption, &label, TextStyle::SmallMedium, pal.ink_secondary);
        for (idx, key) in DragModifier::KEYS.into_iter().enumerate() {
            let cell = keys.grid_cell(4, 8., 0., 36., idx);
            let t = self.p.motion.value(
                Track::Toggle(20 + idx),
                u8::from(s.drag_modifier.contains(key)) as f32,
            );
            self.p.fill_rounded_rect(
                cell,
                corner::CONTROL,
                pal.hud_bg_solid.mix(pal.accent_soft, t),
            );
            self.p
                .stroke_rounded_rect(cell, corner::CONTROL, 1., pal.border.mix(pal.accent, t));
            self.p.draw_text(
                key.label(),
                cell,
                TextStyle::SmallMedium,
                pal.ink_primary.mix(pal.accent_strong, t),
                TextAlign::Center,
                true,
            );
            self.hits.push(cell, HitTarget::SettingsDragModifier(key));
        }
        if layout {
            self.note(
                band(r, 46., 42.),
                if wide {
                    "按住修饰键拖动标题栏，松开鼠标投放。"
                } else {
                    "按住修饰键拖动标题栏。"
                },
            );
        }
        let hint = if !s.drag_enabled {
            "投放分区已关闭，所选修饰键仍会保留。"
        } else if s.drag_modifier.contains(DragModifier::Win) {
            "含 Win 时，数字键由系统处理。用滚轮或划过模板切换布局。"
        } else if s.drag_modifier.is_fancyzones_conflict_risk() {
            "拖动时 1–6 只切换模板。Shift 可能与 FancyZones 冲突。"
        } else {
            "拖动时按 1–6、滚动滚轮或划过模板切换布局。"
        };
        self.note(
            band(r, key_y + 47., 52.),
            if layout {
                "多按或少按修饰键时，窗口照常移动。"
            } else {
                "按住所选修饰键拖动标题栏。多按或少按修饰键时，窗口照常移动。"
            },
        );
        self.note(
            band(r, key_y + if self.width < 420. { 91. } else { 70. }, 44.),
            hint,
        );
    }

    fn layout(&mut self, r: DipRect) {
        use ArrangementKind::*;
        let pal = self.pal;
        let s = self.view.settings;
        self.title(r, "窗口排布");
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
        let light = Palette::for_mode(ThemeMode::Light);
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
