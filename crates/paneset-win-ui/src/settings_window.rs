use std::cell::RefCell;
use std::rc::Rc;

use paneset_protocol::{ArrangementKind, DaemonStatus, Rect};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, ValidateRect,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
    GetCursorPos, GetWindowLongPtrW, HCURSOR, HWND_TOPMOST, IDC_ARROW, LoadCursorW, PostMessageW,
    RegisterClassW, SW_HIDE, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, WM_CLOSE, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SYSCHAR,
    WM_SYSKEYDOWN, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

use crate::d2d::{
    DCompSurface, FramePainter, GraphicsContext, TextAlign, TextStyle, apply_window_backdrop,
    rect_to_protocol, resolve_backdrop,
};
use crate::layout_box::{DipRect, DpiScale};
use crate::settings::{
    AppSettings, DragModifier, HotkeyCombo, HotkeySlot, ThemePreference, is_modifier_vk,
};
use crate::state::{HitMap, HitTarget, HotkeyConflict, SettingsTab};
use crate::theme::{BackdropKind, Palette, ThemeMode};

pub const SETTINGS_WINDOW_CLASS: windows::core::PCWSTR = w!("PaneSetSettingsWindow");
pub const WM_APP_SETTINGS_CHANGED: u32 = 0x8000 + 0x45;

const SETTINGS_W_DIP: f32 = 780.0;
const SETTINGS_H_DIP: f32 = 548.0;
const SETTINGS_RADIUS_DIP: f32 = 10.0;

struct SettingsInner {
    host_hwnd: HWND,
    graphics: Rc<GraphicsContext>,
    surface: Option<DCompSurface>,
    theme: ThemeMode,
    backdrop: BackdropKind,
    tab: SettingsTab,
    settings: AppSettings,
    status: Option<DaemonStatus>,
    os_conflicts: Vec<HotkeyConflict>,
    recording_slot: Option<HotkeySlot>,
    inline_feedback: Option<String>,
    hovered: Option<HitTarget>,
    hit_map: HitMap,
    dpi: u32,
    visible: bool,
}

pub struct SettingsWindow {
    hwnd: HWND,
    inner: Box<RefCell<SettingsInner>>,
}

impl SettingsWindow {
    pub fn create(
        host_hwnd: HWND,
        graphics: Rc<GraphicsContext>,
        theme: ThemeMode,
        settings: AppSettings,
    ) -> windows::core::Result<Self> {
        let hinstance = unsafe { GetModuleHandleW(None)? };
        let cursor = unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or(HCURSOR::default()) };
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(settings_wnd_proc),
            hInstance: hinstance.into(),
            hCursor: cursor,
            lpszClassName: SETTINGS_WINDOW_CLASS,
            ..Default::default()
        };
        unsafe {
            let _ = RegisterClassW(&wc);
        }

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                SETTINGS_WINDOW_CLASS,
                w!("PaneSet 快捷键与偏好设置"),
                WS_POPUP,
                0,
                0,
                780,
                548,
                Some(host_hwnd),
                None,
                Some(hinstance.into()),
                None,
            )?
        };

        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let backdrop = apply_window_backdrop(hwnd, theme, resolve_backdrop());

        let inner = Box::new(RefCell::new(SettingsInner {
            host_hwnd,
            graphics,
            surface: None,
            theme,
            backdrop,
            tab: SettingsTab::Shortcuts,
            settings,
            status: None,
            os_conflicts: Vec::new(),
            recording_slot: None,
            inline_feedback: None,
            hovered: None,
            hit_map: HitMap::default(),
            dpi,
            visible: false,
        }));
        let ptr = (&*inner as *const RefCell<SettingsInner>) as isize;
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr);
        }

        Ok(Self { hwnd, inner })
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn is_visible(&self) -> bool {
        self.inner.borrow().visible
    }

    pub fn current_settings(&self) -> AppSettings {
        self.inner.borrow().settings.clone()
    }

    pub fn set_theme(&self, theme: ThemeMode) {
        let mut inner = self.inner.borrow_mut();
        inner.theme = theme;
        inner.backdrop = apply_window_backdrop(self.hwnd, theme, resolve_backdrop());
        if inner.visible {
            render_settings(self.hwnd, &mut inner);
        }
    }

    pub fn sync_runtime_status(
        &self,
        settings: AppSettings,
        os_conflicts: Vec<HotkeyConflict>,
        status: Option<DaemonStatus>,
        feedback: Option<String>,
    ) {
        let mut inner = self.inner.borrow_mut();
        inner.settings = settings;
        inner.os_conflicts = os_conflicts;
        inner.status = status;
        if feedback.is_some() {
            inner.inline_feedback = feedback;
        }
        if inner.visible {
            render_settings(self.hwnd, &mut inner);
        }
    }

    pub fn show(
        &self,
        settings: AppSettings,
        os_conflicts: Vec<HotkeyConflict>,
        status: Option<DaemonStatus>,
    ) {
        let work_area = active_monitor_work_area();
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);
        let scale = DpiScale::from_dpi(dpi);
        let width_px = scale.to_px_i32(SETTINGS_W_DIP).min(work_area.width - 24);
        let height_px = scale.to_px_i32(SETTINGS_H_DIP).min(work_area.height - 24);
        let x = work_area.x + (work_area.width - width_px) / 2;
        let y = work_area.y + (work_area.height - height_px) / 2;

        {
            let mut inner = self.inner.borrow_mut();
            inner.settings = settings;
            inner.os_conflicts = os_conflicts;
            inner.status = status;
            inner.recording_slot = None;
            inner.inline_feedback = None;
            inner.dpi = dpi;
            ensure_settings_surface(&mut inner, self.hwnd, width_px as u32, height_px as u32);
            render_settings(self.hwnd, &mut inner);
        }

        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                width_px,
                height_px,
                SWP_SHOWWINDOW,
            );
            let _ = SetForegroundWindow(self.hwnd);
        }

        let mut inner = self.inner.borrow_mut();
        inner.visible = true;
        let actual_dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);
        if actual_dpi != inner.dpi {
            inner.dpi = actual_dpi;
            ensure_settings_surface(&mut inner, self.hwnd, width_px as u32, height_px as u32);
            render_settings(self.hwnd, &mut inner);
        }
    }

    pub fn hide(&self) {
        let mut inner = self.inner.borrow_mut();
        hide_settings_inner(self.hwnd, &mut inner);
    }
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn hide_settings_inner(hwnd: HWND, inner: &mut SettingsInner) {
    if !inner.visible && inner.surface.is_none() {
        return;
    }
    inner.visible = false;
    inner.recording_slot = None;
    inner.hovered = None;
    inner.hit_map.clear();
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
    inner.surface = None;
    inner.graphics.trim();
}

fn active_monitor_work_area() -> Rect {
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    let hmon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(hmon, &mut mi).as_bool() } {
        rect_to_protocol(mi.rcWork)
    } else {
        Rect::new(0, 0, 1920, 1040)
    }
}

fn ensure_settings_surface(inner: &mut SettingsInner, hwnd: HWND, width_px: u32, height_px: u32) {
    match &mut inner.surface {
        Some(surface) => {
            if surface.resize(width_px, height_px, inner.dpi).is_err() {
                inner.surface =
                    DCompSurface::new(&inner.graphics, hwnd, width_px, height_px, inner.dpi).ok();
            }
        }
        None => {
            inner.surface =
                DCompSurface::new(&inner.graphics, hwnd, width_px, height_px, inner.dpi).ok();
        }
    }
}

struct SettingsView<'a> {
    tab: SettingsTab,
    settings: &'a AppSettings,
    status: Option<&'a DaemonStatus>,
    os_conflicts: &'a [HotkeyConflict],
    recording_slot: Option<HotkeySlot>,
    inline_feedback: Option<&'a str>,
    hovered: Option<HitTarget>,
}

fn render_settings(_hwnd: HWND, inner: &mut SettingsInner) {
    let palette = Palette::for_mode(inner.theme);
    let backdrop = inner.backdrop;
    let graphics = Rc::clone(&inner.graphics);

    let view = SettingsView {
        tab: inner.tab,
        settings: &inner.settings,
        status: inner.status.as_ref(),
        os_conflicts: &inner.os_conflicts,
        recording_slot: inner.recording_slot,
        inline_feedback: inner.inline_feedback.as_deref(),
        hovered: inner.hovered,
    };
    let hit_map = &mut inner.hit_map;
    hit_map.clear();

    let Some(surface) = inner.surface.as_mut() else {
        return;
    };

    let _ = surface.render(&graphics, |p| {
        paint_settings(p, &palette, backdrop, &view, hit_map);
    });
}

fn paint_settings(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    backdrop: BackdropKind,
    view: &SettingsView<'_>,
    hit_map: &mut HitMap,
) {
    p.draw_window_shell(pal, backdrop, SETTINGS_RADIUS_DIP);
    let root = p.bounds_dip.inset(1.0, 1.0);
    let (sidebar, main_pane) = root.split_left(184.0, 1.0);
    p.fill_rect(
        DipRect::new(main_pane.x - p.one_px(), root.y, p.one_px(), root.h),
        pal.divider,
    );

    paint_sidebar(p, pal, sidebar, view, hit_map);

    let (head, rest) = main_pane.split_top(48.0, 1.0);
    p.fill_rect(
        DipRect::new(main_pane.x, head.bottom(), main_pane.w, p.one_px()),
        pal.divider,
    );
    let (body, footer) = rest.split_bottom(46.0, 1.0);
    p.fill_rect(
        DipRect::new(main_pane.x, footer.y - p.one_px(), main_pane.w, p.one_px()),
        pal.divider,
    );

    let head_title = match view.tab {
        SettingsTab::Shortcuts => "快捷键与冲突检测",
        SettingsTab::Layout => "排布几何与拖动投放",
        SettingsTab::Appearance => "光学主题、启动与系统状态",
    };
    let head_inner = head.inset(18.0, 10.0);
    p.draw_text(
        head_title,
        DipRect::new(
            head_inner.x,
            head_inner.y,
            head_inner.w - 34.0,
            head_inner.h,
        ),
        TextStyle::Brand,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    let close_btn = DipRect::new(head_inner.right() - 26.0, head_inner.y + 1.0, 26.0, 26.0);
    if view.hovered == Some(HitTarget::SettingsClose) {
        p.fill_rounded_rect(close_btn, 5.0, pal.elevated_hover);
    }
    p.draw_text(
        "×",
        close_btn,
        TextStyle::Brand,
        pal.ink_secondary,
        TextAlign::Center,
        true,
    );
    hit_map.push(close_btn, HitTarget::SettingsClose);

    let content = body.inset(18.0, 12.0);
    match view.tab {
        SettingsTab::Shortcuts => paint_shortcuts_tab(p, pal, content, view, hit_map),
        SettingsTab::Layout => {
            paint_layout_tab(p, pal, content, view.settings, view.hovered, hit_map)
        }
        SettingsTab::Appearance => paint_appearance_tab(
            p,
            pal,
            content,
            view.settings,
            view.status,
            view.hovered,
            hit_map,
        ),
    }

    paint_footer(p, pal, footer, view, hit_map);
}

fn paint_sidebar(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    sidebar: DipRect,
    view: &SettingsView<'_>,
    hit_map: &mut HitMap,
) {
    let active_tab = view.tab;
    let settings = view.settings;
    let os_conflicts = view.os_conflicts;
    let status = view.status;
    let hovered = view.hovered;
    let inner = sidebar.inset(12.0, 14.0);
    let (brand, rest) = inner.split_top(42.0, 14.0);
    p.draw_paneset_mark(brand.x + 2.0, brand.y + 5.0, 20.0, pal.jade);
    p.draw_text(
        "PaneSet",
        DipRect::new(brand.x + 28.0, brand.y + 1.0, brand.w - 28.0, 18.0),
        TextStyle::Brand,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    p.draw_text(
        "偏好设置 · v2",
        DipRect::new(brand.x + 28.0, brand.y + 19.0, brand.w - 28.0, 16.0),
        TextStyle::Caption,
        pal.ink_tertiary,
        TextAlign::Left,
        true,
    );

    let (mut nav_area, foot_area) = rest.split_bottom(42.0, 8.0);
    let key_warn = settings.hotkeys.has_photoshop_undo_conflict() || !os_conflicts.is_empty();
    let tabs = [
        (SettingsTab::Shortcuts, "快捷键", key_warn),
        (SettingsTab::Layout, "排布与拖动", false),
        (SettingsTab::Appearance, "外观与启动", false),
    ];
    for (tab_id, label, warn) in tabs {
        let (btn, next) = nav_area.split_top(34.0, 4.0);
        nav_area = next;
        let selected = active_tab == tab_id;
        let is_hover = hovered == Some(HitTarget::SettingsTab(tab_id));
        if selected {
            p.fill_rounded_rect(btn, 6.0, pal.jade_soft);
            p.stroke_rounded_rect(btn, 6.0, p.one_px(), pal.jade_ring);
        } else if is_hover {
            p.fill_rounded_rect(btn, 6.0, pal.elevated_hover);
        }
        p.draw_text(
            label,
            DipRect::new(btn.x + 10.0, btn.y, btn.w - 28.0, btn.h),
            TextStyle::BodyMedium,
            if selected { pal.jade } else { pal.ink_primary },
            TextAlign::Left,
            true,
        );
        if warn {
            let dot = DipRect::new(btn.right() - 14.0, btn.y + 13.0, 7.0, 7.0);
            p.fill_rounded_rect(dot, 3.5, pal.amber);
        }
        hit_map.push(btn, HitTarget::SettingsTab(tab_id));
    }

    p.fill_rect(
        DipRect::new(foot_area.x, foot_area.y, foot_area.w, p.one_px()),
        pal.divider,
    );
    let dot = DipRect::new(foot_area.x + 4.0, foot_area.y + 12.0, 6.0, 6.0);
    p.fill_rounded_rect(
        dot,
        3.0,
        if status.is_some() {
            pal.jade
        } else {
            pal.crimson
        },
    );
    p.draw_text(
        if status.is_some() {
            "panesetd 热生效"
        } else {
            "panesetd 未连接"
        },
        DipRect::new(
            foot_area.x + 15.0,
            foot_area.y + 6.0,
            foot_area.w - 15.0,
            17.0,
        ),
        TextStyle::Caption,
        pal.ink_secondary,
        TextAlign::Left,
        true,
    );
    let pid_text = match status {
        Some(s) => format!("PID {} · {} 窗", s.pid, s.window_count),
        None => "点击后自动重连".into(),
    };
    p.draw_text_tabular(
        &pid_text,
        DipRect::new(
            foot_area.x + 15.0,
            foot_area.y + 23.0,
            foot_area.w - 15.0,
            15.0,
        ),
        TextStyle::Caption,
        pal.ink_tertiary,
        TextAlign::Left,
        true,
    );
}

fn paint_shortcuts_tab(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    area: DipRect,
    view: &SettingsView<'_>,
    hit_map: &mut HitMap,
) {
    let settings = view.settings;
    let os_conflicts = view.os_conflicts;
    let recording_slot = view.recording_slot;
    let hovered = view.hovered;
    let (hdr, mut rest) = area.split_top(18.0, 6.0);
    p.draw_text(
        "全局快捷键（点击键帽录制，Esc 取消）",
        hdr,
        TextStyle::SmallMedium,
        pal.ink_secondary,
        TextAlign::Left,
        true,
    );

    for slot in HotkeySlot::ALL {
        let binding = settings.hotkeys.binding(slot);
        let is_rec = recording_slot == Some(slot);
        let is_ps_conflict =
            slot == HotkeySlot::Undo && settings.hotkeys.has_photoshop_undo_conflict();
        let os_conflict = os_conflicts.iter().find(|c| c.action_label == slot.label());
        let has_hint = is_ps_conflict || os_conflict.is_some();
        let row_h = if has_hint { 62.0 } else { 44.0 };
        let (row, next) = rest.split_top(row_h, 5.0);
        rest = next;

        p.fill_rounded_rect(
            row,
            7.0,
            if is_rec {
                pal.jade_softer
            } else {
                pal.elevated
            },
        );
        p.stroke_rounded_rect(
            row,
            7.0,
            p.one_px(),
            if is_rec {
                pal.jade
            } else if has_hint {
                pal.amber_ring
            } else {
                pal.border
            },
        );

        let text_w = row.w - 188.0;
        p.draw_text(
            slot.title(),
            DipRect::new(row.x + 10.0, row.y + 5.0, text_w, 17.0),
            TextStyle::SmallMedium,
            if binding.enabled {
                pal.ink_primary
            } else {
                pal.ink_tertiary
            },
            TextAlign::Left,
            true,
        );
        p.draw_text(
            slot.description(),
            DipRect::new(row.x + 10.0, row.y + 22.0, text_w, 15.0),
            TextStyle::Caption,
            pal.ink_tertiary,
            TextAlign::Left,
            true,
        );

        if is_ps_conflict {
            let hint_y = row.y + 40.0;
            p.draw_text(
                "⚠ 与 Adobe Photoshop 多步撤销默认键位冲突",
                DipRect::new(row.x + 10.0, hint_y, 240.0, 16.0),
                TextStyle::Caption,
                pal.amber,
                TextAlign::Left,
                true,
            );
            let fix_btn = DipRect::new(row.x + 252.0, hint_y - 1.0, 122.0, 18.0);
            let fix_hover = hovered == Some(HitTarget::SettingsFixPhotoshopUndo);
            p.fill_rounded_rect(
                fix_btn,
                4.0,
                if fix_hover {
                    pal.jade_soft
                } else {
                    pal.jade_softer
                },
            );
            p.stroke_rounded_rect(fix_btn, 4.0, p.one_px(), pal.jade_ring);
            p.draw_text(
                "一键改为 Ctrl+Shift+Z",
                fix_btn,
                TextStyle::Caption,
                pal.jade,
                TextAlign::Center,
                true,
            );
            hit_map.push(fix_btn, HitTarget::SettingsFixPhotoshopUndo);
        } else if let Some(conf) = os_conflict {
            let msg = format!("⚠ 系统注册冲突：{} 已被其他应用占用", conf.shortcut);
            p.draw_text(
                &msg,
                DipRect::new(row.x + 10.0, row.y + 40.0, text_w, 16.0),
                TextStyle::Caption,
                pal.amber,
                TextAlign::Left,
                true,
            );
        }

        let rec_rect = DipRect::new(row.right() - 172.0, row.y + 10.0, 122.0, 24.0);
        let rec_target = HitTarget::SettingsRecordHotkey(slot);
        let rec_hover = hovered == Some(rec_target);
        p.fill_rounded_rect(
            rec_rect,
            5.0,
            if is_rec {
                pal.jade_soft
            } else if rec_hover && binding.enabled {
                pal.elevated_hover
            } else {
                pal.kbd_bg
            },
        );
        p.stroke_rounded_rect(
            rec_rect,
            5.0,
            p.one_px(),
            if is_rec {
                pal.jade
            } else if has_hint {
                pal.amber_ring
            } else {
                pal.kbd_border
            },
        );
        let rec_label = if is_rec {
            "按下新组合键…".into()
        } else {
            binding.display_label()
        };
        p.draw_text(
            &rec_label,
            rec_rect,
            if is_rec || !binding.enabled {
                TextStyle::Caption
            } else {
                TextStyle::MonoSmall
            },
            if is_rec {
                pal.jade
            } else if binding.enabled {
                pal.kbd_ink
            } else {
                pal.ink_tertiary
            },
            TextAlign::Center,
            true,
        );
        if binding.enabled {
            hit_map.push(rec_rect, rec_target);
        }

        let sw_rect = DipRect::new(row.right() - 40.0, row.y + 13.0, 30.0, 18.0);
        paint_toggle_switch(p, pal, sw_rect, binding.enabled);
        hit_map.push(sw_rect, HitTarget::SettingsToggleHotkey(slot));
    }

    let (drag_hdr, next) = rest.split_top(18.0, 5.0);
    rest = next;
    p.draw_text(
        "单窗拖动投放（Shift+Drag）",
        drag_hdr,
        TextStyle::SmallMedium,
        pal.ink_secondary,
        TextAlign::Left,
        true,
    );

    let fz_hint = settings.drag_enabled && settings.drag_modifier.is_fancyzones_conflict_risk();
    let (drag_row, next) = rest.split_top(if fz_hint { 64.0 } else { 46.0 }, 8.0);
    rest = next;
    p.fill_rounded_rect(drag_row, 7.0, pal.elevated);
    p.stroke_rounded_rect(
        drag_row,
        7.0,
        p.one_px(),
        if fz_hint { pal.amber_ring } else { pal.border },
    );
    p.draw_text(
        "拖动投放辅助修饰键",
        DipRect::new(drag_row.x + 10.0, drag_row.y + 5.0, 260.0, 17.0),
        TextStyle::SmallMedium,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    p.draw_text(
        "按住辅助键拖动任意窗口标题栏唤出 6 模板蓝图分区",
        DipRect::new(drag_row.x + 10.0, drag_row.y + 22.0, 300.0, 15.0),
        TextStyle::Caption,
        pal.ink_tertiary,
        TextAlign::Left,
        true,
    );
    if fz_hint {
        p.draw_text(
            "⚠ 如同时使用 PowerToys FancyZones，建议改用 Alt 避免分区叠加",
            DipRect::new(
                drag_row.x + 10.0,
                drag_row.y + 42.0,
                drag_row.w - 20.0,
                16.0,
            ),
            TextStyle::Caption,
            pal.amber,
            TextAlign::Left,
            true,
        );
    }
    let seg = DipRect::new(drag_row.right() - 196.0, drag_row.y + 10.0, 186.0, 24.0);
    p.fill_rounded_rect(seg, 5.0, pal.inset);
    p.stroke_rounded_rect(seg, 5.0, p.one_px(), pal.border);
    let seg_in = seg.inset(2.0, 2.0);
    for (idx, modifier) in DragModifier::ALL.iter().enumerate() {
        let cell = seg_in.grid_cell(3, 2.0, 0.0, seg_in.h, idx);
        let active = settings.drag_modifier == *modifier;
        let target = HitTarget::SettingsDragModifier(*modifier);
        if active {
            p.fill_rounded_rect(cell, 4.0, pal.jade_soft);
            p.stroke_rounded_rect(cell, 4.0, p.one_px(), pal.jade_ring);
        } else if hovered == Some(target) {
            p.fill_rounded_rect(cell, 4.0, pal.elevated_hover);
        }
        p.draw_text(
            modifier.label(),
            cell,
            TextStyle::MonoSmall,
            if active { pal.jade } else { pal.ink_secondary },
            TextAlign::Center,
            true,
        );
        hit_map.push(cell, target);
    }

    if rest.h >= 42.0 {
        let (loc_hdr, loc_grid) = rest.split_top(16.0, 4.0);
        p.draw_text(
            "HUD 面板内局部键位（只读参考，不占用全局快捷键）",
            loc_hdr,
            TextStyle::Caption,
            pal.ink_tertiary,
            TextAlign::Left,
            true,
        );
        let refs = [
            ("等宽 / 主辅 / 网格", "Alt+1–3"),
            ("轮换已选顺序", "Alt+S"),
            ("MRU 最近 2 窗直达", "Ctrl+↵"),
            ("打开偏好设置", "Ctrl+,"),
        ];
        for (idx, (name, key)) in refs.iter().enumerate() {
            let cell = loc_grid.grid_cell(2, 8.0, 4.0, 22.0, idx);
            if cell.bottom() <= area.bottom() + 2.0 {
                p.fill_rounded_rect(cell, 5.0, pal.inset);
                p.draw_text(
                    name,
                    DipRect::new(cell.x + 8.0, cell.y, cell.w - 68.0, cell.h),
                    TextStyle::Caption,
                    pal.ink_secondary,
                    TextAlign::Left,
                    true,
                );
                p.draw_text(
                    key,
                    DipRect::new(cell.right() - 62.0, cell.y, 54.0, cell.h),
                    TextStyle::MonoSmall,
                    pal.kbd_ink,
                    TextAlign::Right,
                    true,
                );
            }
        }
    }
}

fn paint_layout_tab(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    area: DipRect,
    settings: &AppSettings,
    hovered: Option<HitTarget>,
    hit_map: &mut HitMap,
) {
    let mut rest = area;

    let (gap_row, next) = rest.split_top(58.0, 10.0);
    rest = next;
    p.fill_rounded_rect(gap_row, 7.0, pal.elevated);
    p.stroke_rounded_rect(gap_row, 7.0, p.one_px(), pal.border);
    p.draw_text(
        "窗口间距 (Gutter)",
        DipRect::new(gap_row.x + 12.0, gap_row.y + 10.0, 260.0, 18.0),
        TextStyle::BodyMedium,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    p.draw_text(
        "决定整组排布与拖动蓝图分区之间的物理像素缝隙",
        DipRect::new(gap_row.x + 12.0, gap_row.y + 30.0, 300.0, 16.0),
        TextStyle::Caption,
        pal.ink_tertiary,
        TextAlign::Left,
        true,
    );
    let gap_seg = DipRect::new(gap_row.right() - 208.0, gap_row.y + 16.0, 196.0, 26.0);
    p.fill_rounded_rect(gap_seg, 5.0, pal.inset);
    p.stroke_rounded_rect(gap_seg, 5.0, p.one_px(), pal.border);
    let gap_in = gap_seg.inset(2.0, 2.0);
    for (idx, g) in [0, 6, 12, 16].iter().enumerate() {
        let cell = gap_in.grid_cell(4, 2.0, 0.0, gap_in.h, idx);
        let active = settings.gap_px == *g;
        let target = HitTarget::SettingsGap(*g);
        if active {
            p.fill_rounded_rect(cell, 4.0, pal.jade_soft);
            p.stroke_rounded_rect(cell, 4.0, p.one_px(), pal.jade_ring);
        } else if hovered == Some(target) {
            p.fill_rounded_rect(cell, 4.0, pal.elevated_hover);
        }
        let label = format!("{g}px");
        p.draw_text_tabular(
            &label,
            cell,
            TextStyle::MonoSmall,
            if active { pal.jade } else { pal.ink_secondary },
            TextAlign::Center,
            true,
        );
        hit_map.push(cell, target);
    }

    let (lay_row, next) = rest.split_top(58.0, 10.0);
    rest = next;
    p.fill_rounded_rect(lay_row, 7.0, pal.elevated);
    p.stroke_rounded_rect(lay_row, 7.0, p.one_px(), pal.border);
    p.draw_text(
        "默认整组排布策略",
        DipRect::new(lay_row.x + 12.0, lay_row.y + 10.0, 260.0, 18.0),
        TextStyle::BodyMedium,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    p.draw_text(
        "自动模式在 2–3 窗使用等宽并排，4 窗及以上自动切网格",
        DipRect::new(lay_row.x + 12.0, lay_row.y + 30.0, 300.0, 16.0),
        TextStyle::Caption,
        pal.ink_tertiary,
        TextAlign::Left,
        true,
    );
    let lay_seg = DipRect::new(lay_row.right() - 224.0, lay_row.y + 16.0, 212.0, 26.0);
    p.fill_rounded_rect(lay_seg, 5.0, pal.inset);
    p.stroke_rounded_rect(lay_seg, 5.0, p.one_px(), pal.border);
    let lay_in = lay_seg.inset(2.0, 2.0);
    let layouts = [
        (ArrangementKind::Automatic, "自动"),
        (ArrangementKind::Columns, "等宽"),
        (ArrangementKind::MainAndOthers, "主辅"),
        (ArrangementKind::Grid, "网格"),
    ];
    for (idx, (kind, label)) in layouts.iter().enumerate() {
        let cell = lay_in.grid_cell(4, 2.0, 0.0, lay_in.h, idx);
        let active = settings.default_layout == *kind;
        let target = HitTarget::SettingsDefaultLayout(*kind);
        if active {
            p.fill_rounded_rect(cell, 4.0, pal.jade_soft);
            p.stroke_rounded_rect(cell, 4.0, p.one_px(), pal.jade_ring);
        } else if hovered == Some(target) {
            p.fill_rounded_rect(cell, 4.0, pal.elevated_hover);
        }
        p.draw_text(
            label,
            cell,
            TextStyle::Caption,
            if active { pal.jade } else { pal.ink_secondary },
            TextAlign::Center,
            true,
        );
        hit_map.push(cell, target);
    }

    let (drag_toggle_row, _) = rest.split_top(58.0, 10.0);
    p.fill_rounded_rect(drag_toggle_row, 7.0, pal.elevated);
    p.stroke_rounded_rect(drag_toggle_row, 7.0, p.one_px(), pal.border);
    p.draw_text(
        "启用单窗拖动投放蓝图 (Surface 2B)",
        DipRect::new(
            drag_toggle_row.x + 12.0,
            drag_toggle_row.y + 10.0,
            320.0,
            18.0,
        ),
        TextStyle::BodyMedium,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    let drag_desc = format!(
        "按住 {} 拖动标题栏显示 6 模板投放区，松手后独立入快照栈并弹出 5 秒撤销浮条",
        settings.drag_modifier.label()
    );
    p.draw_text(
        &drag_desc,
        DipRect::new(
            drag_toggle_row.x + 12.0,
            drag_toggle_row.y + 30.0,
            440.0,
            16.0,
        ),
        TextStyle::Caption,
        pal.ink_tertiary,
        TextAlign::Left,
        true,
    );
    let sw = DipRect::new(
        drag_toggle_row.right() - 44.0,
        drag_toggle_row.y + 20.0,
        32.0,
        18.0,
    );
    paint_toggle_switch(p, pal, sw, settings.drag_enabled);
    hit_map.push(sw, HitTarget::SettingsToggleDragEnabled);
}

fn paint_appearance_tab(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    area: DipRect,
    settings: &AppSettings,
    status: Option<&DaemonStatus>,
    hovered: Option<HitTarget>,
    hit_map: &mut HitMap,
) {
    let (hdr, mut rest) = area.split_top(18.0, 8.0);
    p.draw_text(
        "光学主题",
        hdr,
        TextStyle::SmallMedium,
        pal.ink_secondary,
        TextAlign::Left,
        true,
    );

    let (cards_row, next) = rest.split_top(108.0, 14.0);
    rest = next;
    let themes = [
        (ThemePreference::System, "跟随 Windows", "自动同步亮暗模式"),
        (ThemePreference::Dark, "Obsidian 暗色", "熏黑板岩 · 高对比"),
        (
            ThemePreference::Light,
            "Alabaster 亮色",
            "霜白纸感 · 日间明晰",
        ),
    ];
    for (idx, (pref, title, desc)) in themes.iter().enumerate() {
        let card = cards_row.grid_cell(3, 10.0, 0.0, cards_row.h, idx);
        let active = settings.theme == *pref;
        let target = HitTarget::SettingsTheme(*pref);
        p.fill_rounded_rect(
            card,
            8.0,
            if active {
                pal.jade_softer
            } else if hovered == Some(target) {
                pal.elevated_hover
            } else {
                pal.elevated
            },
        );
        p.stroke_rounded_rect(
            card,
            8.0,
            if active { 1.5 } else { p.one_px() },
            if active { pal.jade } else { pal.border },
        );

        let swatch = DipRect::new(card.x + 10.0, card.y + 10.0, card.w - 20.0, 44.0);
        let (sw_bg, sw_accent, sw_tag) = match pref {
            ThemePreference::Dark => (
                crate::theme::Rgba::from_hex(0x15181D, 1.0),
                crate::theme::Rgba::from_hex(0x38D39F, 1.0),
                "OBSIDIAN",
            ),
            ThemePreference::Light => (
                crate::theme::Rgba::from_hex(0xFAFAF8, 1.0),
                crate::theme::Rgba::from_hex(0x0D7A67, 1.0),
                "ALABASTER",
            ),
            ThemePreference::System => (pal.inset, pal.jade, "AUTO"),
        };
        p.fill_rounded_rect(swatch, 5.0, sw_bg);
        p.stroke_rounded_rect(swatch, 5.0, p.one_px(), pal.border);
        p.draw_text(
            sw_tag,
            DipRect::new(swatch.x + 8.0, swatch.y + 6.0, swatch.w - 16.0, 14.0),
            TextStyle::MonoSmall,
            if *pref == ThemePreference::Light {
                crate::theme::Rgba::from_hex(0x4C5662, 1.0)
            } else {
                crate::theme::Rgba::from_hex(0x9AA3AE, 1.0)
            },
            TextAlign::Left,
            true,
        );
        p.fill_rounded_rect(
            DipRect::new(swatch.x + 8.0, swatch.y + 28.0, 26.0, 5.0),
            2.5,
            sw_accent,
        );

        p.draw_text(
            title,
            DipRect::new(card.x + 10.0, card.y + 62.0, card.w - 20.0, 18.0),
            TextStyle::SmallMedium,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );
        p.draw_text(
            desc,
            DipRect::new(card.x + 10.0, card.y + 81.0, card.w - 20.0, 16.0),
            TextStyle::Caption,
            pal.ink_tertiary,
            TextAlign::Left,
            true,
        );
        hit_map.push(card, target);
    }

    let (startup_row, next) = rest.split_top(58.0, 12.0);
    rest = next;
    p.fill_rounded_rect(startup_row, 7.0, pal.elevated);
    p.stroke_rounded_rect(startup_row, 7.0, p.one_px(), pal.border);
    p.draw_text(
        "登录 Windows 时自动启动 PaneSet",
        DipRect::new(startup_row.x + 12.0, startup_row.y + 10.0, 340.0, 18.0),
        TextStyle::BodyMedium,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    p.draw_text(
        r"写入当前用户启动项 HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
        DipRect::new(startup_row.x + 12.0, startup_row.y + 30.0, 460.0, 16.0),
        TextStyle::Caption,
        pal.ink_tertiary,
        TextAlign::Left,
        true,
    );
    let sw = DipRect::new(startup_row.right() - 44.0, startup_row.y + 20.0, 32.0, 18.0);
    paint_toggle_switch(p, pal, sw, settings.launch_at_startup);
    hit_map.push(sw, HitTarget::SettingsToggleStartup);

    let (cap_hdr, cap_grid) = rest.split_top(18.0, 6.0);
    p.draw_text(
        "引擎能力与系统边界",
        cap_hdr,
        TextStyle::SmallMedium,
        pal.ink_secondary,
        TextAlign::Left,
        true,
    );
    let cloak_ok = status.is_some_and(|s| s.capabilities.cloak_supported);
    let chips = [
        ("WinEventHook", "就绪", true),
        ("DWM 缩略图", "零拷贝", true),
        (
            "WCA_CLOAK",
            if cloak_ok { "可用" } else { "SW_HIDE 降级" },
            cloak_ok,
        ),
        ("UIPI 边界", "asInvoker", false),
    ];
    for (idx, (name, val, ok)) in chips.iter().enumerate() {
        let cell = cap_grid.grid_cell(2, 8.0, 6.0, 30.0, idx);
        p.fill_rounded_rect(cell, 6.0, pal.inset);
        p.stroke_rounded_rect(cell, 6.0, p.one_px(), pal.border);
        p.draw_text(
            name,
            DipRect::new(cell.x + 10.0, cell.y, cell.w - 92.0, cell.h),
            TextStyle::Caption,
            pal.ink_secondary,
            TextAlign::Left,
            true,
        );
        p.draw_text(
            val,
            DipRect::new(cell.right() - 88.0, cell.y, 78.0, cell.h),
            TextStyle::Caption,
            if *ok { pal.jade } else { pal.amber },
            TextAlign::Right,
            true,
        );
    }
}

fn paint_footer(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    footer: DipRect,
    view: &SettingsView<'_>,
    hit_map: &mut HitMap,
) {
    let tab = view.tab;
    let settings = view.settings;
    let recording_slot = view.recording_slot;
    let inline_feedback = view.inline_feedback;
    let hovered = view.hovered;
    let row = footer.inset(18.0, 9.0);
    let status_text = if let Some(slot) = recording_slot {
        format!(
            "正在录制「{}」：请按下修饰键 + 主键，Esc 取消",
            slot.label()
        )
    } else if let Some(msg) = inline_feedback {
        msg.to_string()
    } else {
        r"配置自动保存至 %LOCALAPPDATA%\PaneSet\settings.json".into()
    };
    p.draw_text(
        &status_text,
        DipRect::new(row.x, row.y, row.w - 208.0, row.h),
        TextStyle::Caption,
        if recording_slot.is_some() {
            pal.jade
        } else {
            pal.ink_tertiary
        },
        TextAlign::Left,
        true,
    );

    if tab == SettingsTab::Shortcuts {
        let custom = settings.hotkeys.is_customized();
        let reset_btn = DipRect::new(row.right() - 188.0, row.y, 108.0, row.h);
        let reset_hover = custom && hovered == Some(HitTarget::SettingsResetDefaults);
        p.fill_rounded_rect(
            reset_btn,
            6.0,
            if reset_hover {
                pal.elevated_hover
            } else {
                pal.elevated
            },
        );
        p.stroke_rounded_rect(reset_btn, 6.0, p.one_px(), pal.border);
        p.draw_text(
            "恢复全部默认",
            reset_btn,
            TextStyle::SmallMedium,
            if custom {
                pal.ink_primary
            } else {
                pal.ink_tertiary
            },
            TextAlign::Center,
            true,
        );
        if custom {
            hit_map.push(reset_btn, HitTarget::SettingsResetDefaults);
        }
    }

    let done_btn = DipRect::new(row.right() - 72.0, row.y, 72.0, row.h);
    let done_hover = hovered == Some(HitTarget::SettingsClose);
    p.fill_rounded_rect(
        done_btn,
        6.0,
        if done_hover {
            pal.jade_strong
        } else {
            pal.jade
        },
    );
    p.draw_text(
        "完成",
        done_btn,
        TextStyle::SmallMedium,
        pal.ink_inverse,
        TextAlign::Center,
        true,
    );
    hit_map.push(done_btn, HitTarget::SettingsClose);
}

fn paint_toggle_switch(p: &mut FramePainter<'_>, pal: &Palette, rect: DipRect, on: bool) {
    let radius = rect.h * 0.5;
    p.fill_rounded_rect(rect, radius, if on { pal.jade } else { pal.kbd_bg });
    if !on {
        p.stroke_rounded_rect(rect, radius, p.one_px(), pal.border_strong);
    }
    let knob = rect.h - 4.0;
    let kx = if on {
        rect.right() - knob - 2.0
    } else {
        rect.x + 2.0
    };
    p.fill_rounded_rect(
        DipRect::new(kx, rect.y + 2.0, knob, knob),
        knob * 0.5,
        if on {
            pal.ink_inverse
        } else {
            pal.ink_secondary
        },
    );
}

fn notify_settings_changed(inner: &SettingsInner) {
    unsafe {
        let _ = PostMessageW(
            Some(inner.host_hwnd),
            WM_APP_SETTINGS_CHANGED,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

fn try_capture_key(hwnd: HWND, inner: &mut SettingsInner, vk: u32) -> bool {
    let Some(slot) = inner.recording_slot else {
        return false;
    };
    if vk == VK_ESCAPE.0 as u32 {
        inner.recording_slot = None;
        inner.inline_feedback = Some("已取消录制".into());
        render_settings(hwnd, inner);
        return true;
    }
    if is_modifier_vk(vk) {
        return true;
    }
    let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
    let alt = unsafe { GetKeyState(VK_MENU.0 as i32) } < 0;
    let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
    let win = unsafe { GetKeyState(VK_LWIN.0 as i32) } < 0
        || unsafe { GetKeyState(VK_RWIN.0 as i32) } < 0;

    let Some(combo) = HotkeyCombo::from_capture(ctrl, alt, shift, win, vk) else {
        inner.inline_feedback = Some("请至少组合 Ctrl、Alt、Shift 或 Win 之一".into());
        render_settings(hwnd, inner);
        return true;
    };
    if let Some(existing) = inner.settings.hotkeys.duplicate_conflict(slot, combo) {
        inner.inline_feedback = Some(format!(
            "{} 已被「{}」占用，请换一个组合键",
            combo.format_label(),
            existing
        ));
        render_settings(hwnd, inner);
        return true;
    }

    let binding = inner.settings.hotkeys.binding_mut(slot);
    binding.combo = combo;
    binding.enabled = true;
    inner.recording_slot = None;
    inner.inline_feedback = Some(format!(
        "已更新「{}」为 {}",
        slot.label(),
        combo.format_label()
    ));
    render_settings(hwnd, inner);
    notify_settings_changed(inner);
    true
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<SettingsInner>;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let cell = unsafe { &*ptr };

    match msg {
        WM_PAINT => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                render_settings(hwnd, &mut inner);
            }
            let _ = unsafe { ValidateRect(Some(hwnd), None) };
            LRESULT(0)
        }
        WM_CLOSE => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                hide_settings_inner(hwnd, &mut inner);
            }
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = wparam.0 as u32;
            if let Ok(mut inner) = cell.try_borrow_mut() {
                if try_capture_key(hwnd, &mut inner, vk) {
                    return LRESULT(0);
                }
                if msg == WM_KEYDOWN && vk == VK_ESCAPE.0 as u32 {
                    hide_settings_inner(hwnd, &mut inner);
                    return LRESULT(0);
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_SYSCHAR => {
            if let Ok(inner) = cell.try_borrow()
                && inner.recording_slot.is_some()
            {
                return LRESULT(0);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_MOUSEMOVE => {
            let x_px = (lparam.0 & 0xFFFF) as i16 as f32;
            let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                let scale = DpiScale::from_dpi(inner.dpi);
                let hit = inner
                    .hit_map
                    .hit_test(scale.to_dip(x_px), scale.to_dip(y_px));
                if hit != inner.hovered {
                    inner.hovered = hit;
                    render_settings(hwnd, &mut inner);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x_px = (lparam.0 & 0xFFFF) as i16 as f32;
            let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                let scale = DpiScale::from_dpi(inner.dpi);
                let hit = inner
                    .hit_map
                    .hit_test(scale.to_dip(x_px), scale.to_dip(y_px));
                if let Some(target) = hit {
                    handle_settings_click(hwnd, &mut inner, target);
                }
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn handle_settings_click(hwnd: HWND, inner: &mut SettingsInner, target: HitTarget) {
    let mut changed = false;
    match target {
        HitTarget::SettingsTab(tab) => {
            inner.tab = tab;
            inner.recording_slot = None;
            inner.inline_feedback = None;
        }
        HitTarget::SettingsRecordHotkey(slot) => {
            inner.recording_slot = if inner.recording_slot == Some(slot) {
                None
            } else {
                Some(slot)
            };
        }
        HitTarget::SettingsToggleHotkey(slot) => {
            if inner.recording_slot == Some(slot) {
                inner.recording_slot = None;
            }
            let b = inner.settings.hotkeys.binding_mut(slot);
            b.enabled = !b.enabled;
            inner.inline_feedback = Some(format!(
                "已{}「{}」",
                if b.enabled { "启用" } else { "禁用" },
                slot.label()
            ));
            changed = true;
        }
        HitTarget::SettingsFixPhotoshopUndo => {
            inner.recording_slot = None;
            inner.settings.hotkeys.apply_photoshop_undo_fix();
            inner.inline_feedback = Some("已将撤销快捷键改为 Ctrl+Shift+Z".into());
            changed = true;
        }
        HitTarget::SettingsToggleDragEnabled => {
            inner.settings.drag_enabled = !inner.settings.drag_enabled;
            inner.inline_feedback = Some(if inner.settings.drag_enabled {
                "已启用单窗拖动投放蓝图".into()
            } else {
                "已关闭单窗拖动投放蓝图".into()
            });
            changed = true;
        }
        HitTarget::SettingsDragModifier(modifier) => {
            if inner.settings.drag_modifier != modifier {
                inner.settings.drag_modifier = modifier;
                inner.inline_feedback =
                    Some(format!("拖动投放辅助键已切换为 {}", modifier.label()));
                changed = true;
            }
        }
        HitTarget::SettingsGap(gap) => {
            if inner.settings.gap_px != gap {
                inner.settings.gap_px = gap;
                inner.inline_feedback = Some(format!("窗口间距已更新为 {gap}px"));
                changed = true;
            }
        }
        HitTarget::SettingsDefaultLayout(kind) => {
            if inner.settings.default_layout != kind {
                inner.settings.default_layout = kind;
                inner.inline_feedback = Some("默认排布策略已更新".into());
                changed = true;
            }
        }
        HitTarget::SettingsTheme(pref) => {
            if inner.settings.theme != pref {
                inner.settings.theme = pref;
                inner.inline_feedback = Some("外观主题已实时生效".into());
                changed = true;
            }
        }
        HitTarget::SettingsToggleStartup => {
            inner.settings.launch_at_startup = !inner.settings.launch_at_startup;
            changed = true;
        }
        HitTarget::SettingsResetDefaults => {
            inner.recording_slot = None;
            inner.settings.hotkeys.reset_defaults();
            inner.inline_feedback = Some("已恢复全部默认全局快捷键".into());
            changed = true;
        }
        HitTarget::SettingsClose => {
            hide_settings_inner(hwnd, inner);
            return;
        }
        _ => {}
    }

    render_settings(hwnd, inner);
    if changed {
        notify_settings_changed(inner);
    }
}
