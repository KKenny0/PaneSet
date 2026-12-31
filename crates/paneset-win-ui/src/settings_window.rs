use crate::theme::MAX_TRANSPARENCY;
use std::cell::RefCell;
use std::rc::Rc;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};

use paneset_protocol::{ArrangementKind, DaemonStatus, Rect};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, ScreenToClient,
    ValidateRect,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
    GetCursorPos, GetWindowLongPtrW, HCURSOR, HTCAPTION, HTCLIENT, HWND_TOPMOST, IDC_ARROW,
    LoadCursorW, PostMessageW, RegisterClassW, SW_HIDE, SWP_SHOWWINDOW, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, WM_CLOSE, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCMOUSEMOVE, WM_PAINT, WM_SYSCHAR, WM_SYSKEYDOWN,
    WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

use crate::d2d::{
    DCompSurface, FramePainter, GraphicsContext, TextAlign, TextStyle, apply_window_backdrop,
    rect_to_protocol, resolve_backdrop,
};
#[cfg(not(feature = "panels-preview"))]
use crate::layout_box::controls as dim;
use crate::layout_box::{DipRect, DpiScale};
#[cfg(feature = "panels-preview")]
pub(crate) mod controls;
#[cfg(feature = "panels-preview")]
mod panels;
use crate::settings::{
    AppSettings, DragModifier, HotkeyCombo, HotkeySlot, ThemePreference, is_modifier_vk,
};
#[cfg(not(feature = "panels-preview"))]
use crate::state::{HitMap, HitTarget as SettingsAction};
use crate::state::{HitTarget, HotkeyConflict, SettingsTab};
#[cfg(feature = "panels-preview")]
mod interaction;
use crate::theme::{BackdropKind, Palette, ThemeMode};
#[cfg(feature = "panels-preview")]
use interaction::{HitMap, Practice, SettingsAction};

pub const SETTINGS_WINDOW_CLASS: windows::core::PCWSTR = w!("PaneSetSettingsWindow");
pub const WM_APP_SETTINGS_CHANGED: u32 = 0x8000 + 0x45;
#[cfg(feature = "panels-preview")]
const WM_MOUSELEAVE: u32 = 0x02a3;

const SETTINGS_W_DIP: f32 = 880.0;
const SETTINGS_H_DIP: f32 = 660.0;
#[cfg(all(feature = "paper-ui", not(feature = "panels-preview")))]
use crate::paper::{self, tokens, windows::rgba};
#[cfg(all(feature = "paper-ui", not(feature = "panels-preview")))]
const SETTINGS_RADIUS_DIP: f32 = tokens::RADIUS_SHELL;
#[cfg(not(feature = "paper-ui"))]
const SETTINGS_RADIUS_DIP: f32 = 20.0;
const SIDEBAR_W_DIP: f32 = 196.0;

struct SettingsInner {
    host_hwnd: HWND,
    graphics: Rc<GraphicsContext>,
    surface: Option<DCompSurface>,
    theme: ThemeMode,
    backdrop: BackdropKind,
    preview: Option<u8>,
    tab: SettingsTab,
    settings: AppSettings,
    status: Option<DaemonStatus>,
    os_conflicts: Vec<HotkeyConflict>,
    recording_slot: Option<HotkeySlot>,
    inline_feedback: Option<String>,
    hovered: Option<SettingsAction>,
    #[cfg(feature = "panels-preview")]
    focus: Option<SettingsAction>,
    #[cfg(feature = "panels-preview")]
    practice: Practice,
    hit_map: HitMap,
    #[cfg(feature = "panels-preview")]
    scroll: f32,
    #[cfg(feature = "panels-preview")]
    limit: f32,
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
                840,
                640,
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
            preview: None,
            recording_slot: None,
            inline_feedback: None,
            hovered: None,
            #[cfg(feature = "panels-preview")]
            focus: None,
            #[cfg(feature = "panels-preview")]
            practice: Practice::Off,
            hit_map: HitMap::default(),
            #[cfg(feature = "panels-preview")]
            scroll: 0.,
            #[cfg(feature = "panels-preview")]
            limit: 0.,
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

    #[cfg(feature = "paper-ui")]
    pub fn select_tab(&self, tab: SettingsTab) {
        let mut inner = self.inner.borrow_mut();
        inner.tab = tab;
        #[cfg(feature = "panels-preview")]
        {
            inner.focus = None;
            inner.practice = Practice::Off;
            inner.scroll = 0.;
            inner.hovered = None;
        }
        inner.recording_slot = None;
        inner.inline_feedback = None;
        if inner.visible {
            render_settings(self.hwnd, &mut inner);
        }
    }

    pub(crate) fn capture_hotkey(&self, combo: HotkeyCombo) -> bool {
        let mut inner = self.inner.borrow_mut();
        if inner.visible
            && let Some(slot) = inner.recording_slot
        {
            record_combo(self.hwnd, &mut inner, slot, combo);
            return true;
        }
        false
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
        #[cfg(feature = "panels-preview")]
        let feedback = feedback.or_else(|| {
            os_conflicts
                .iter()
                .find(|c| !inner.os_conflicts.contains(c))
                .map(|c| {
                    format!(
                        "{} 注册失败，仍可从托盘选择「{}」",
                        c.shortcut, c.action_label
                    )
                })
        });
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
        #[cfg(feature = "panels-preview")]
        let dpi = controls::monitor_dpi(work_area, self.hwnd);
        #[cfg(not(feature = "panels-preview"))]
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);
        let scale = DpiScale::from_dpi(dpi);
        let width_px = scale.to_px_i32(SETTINGS_W_DIP).min(work_area.width - 32);
        let height_px = scale.to_px_i32(SETTINGS_H_DIP).min(work_area.height - 32);
        let x = work_area.x + (work_area.width - width_px) / 2;
        let y = work_area.y + (work_area.height - height_px) / 2;

        {
            let mut inner = self.inner.borrow_mut();
            #[cfg(feature = "panels-preview")]
            {
                inner.focus = None;
                inner.practice = Practice::Off;
                inner.scroll = 0.;
                inner.hovered = None;
            }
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
        }
        crate::hotkeys::focus_keyboard_window(self.hwnd);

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
    #[cfg(feature = "panels-preview")]
    if inner.practice.dragging() {
        inner.practice = Practice::Off;
        unsafe {
            let _ = ReleaseCapture();
        }
    }
    if inner.preview.take().is_some() {
        unsafe {
            let _ = ReleaseCapture();
        }
    }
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
    hovered: Option<SettingsAction>,
    #[cfg(feature = "panels-preview")]
    focus: Option<SettingsAction>,
    #[cfg(feature = "panels-preview")]
    practice: Practice,
}

fn render_settings(_hwnd: HWND, inner: &mut SettingsInner) {
    let palette = Palette::for_mode(inner.theme).with_transparency(
        inner.preview.or(inner.settings.transparency),
        inner.backdrop,
    );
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
        #[cfg(feature = "panels-preview")]
        focus: inner.focus,
        #[cfg(feature = "panels-preview")]
        practice: inner.practice,
    };
    let hit_map = &mut inner.hit_map;
    hit_map.clear();

    let Some(surface) = inner.surface.as_mut() else {
        return;
    };

    let _ = surface.render_panel(&graphics, |p| {
        #[cfg(not(feature = "panels-preview"))]
        paint_settings(p, &palette, backdrop, &view, hit_map);
        #[cfg(feature = "panels-preview")]
        {
            inner.limit = panels::paint(p, &palette, backdrop, &view, hit_map, inner.scroll);
            inner.scroll = inner.scroll.min(inner.limit);
        }
        #[cfg(not(feature = "panels-preview"))]
        hit_map.feedback(p, view.hovered, &palette);
    });
}

#[cfg(not(feature = "panels-preview"))]
fn paint_settings(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    backdrop: BackdropKind,
    view: &SettingsView<'_>,
    hit_map: &mut HitMap,
) {
    p.draw_window_shell(pal, backdrop, SETTINGS_RADIUS_DIP);
    let root = p.bounds_dip.inset(1.0, 1.0);
    use crate::motion::Track;
    use SettingsTab::*;
    let compact = root.h < 540. || root.w < 760.;
    let (head, body) = root.split_top(if compact { 40. } else { 56. }, 1.);
    let (side, main) = body.split_left(if compact { 148. } else { SIDEBAR_W_DIP }, 1.);
    #[cfg(feature = "paper-ui")]
    {
        p.push_clip(side);
        let inner = DipRect::new(side.x, side.y, side.w + SETTINGS_RADIUS_DIP, side.h);
        p.panel_background(
            inner,
            SETTINGS_RADIUS_DIP,
            rgba(tokens::MENU_FILL, pal.mode).with_alpha(pal.hud_fill(backdrop).a),
        );
        p.pop_clip();
    }
    p.fill_rect(DipRect::new(root.x, head.bottom(), root.w, 1.), pal.divider);
    p.draw_paneset_mark(head.x + 20., head.y + (head.h - 24.) / 2., 24., pal.accent);
    p.draw_text(
        if cfg!(feature = "paper-ui") {
            "PaneSet"
        } else {
            "PaneSet   设置"
        },
        head.split_left(54., 0.).1,
        TextStyle::Brand,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    let close = DipRect::new(head.right() - 48., head.y + head.h / 2. - 16., 32., 32.);
    if view.hovered == Some(HitTarget::SettingsClose) {
        p.fill_rounded_rect(close, dim::RADIUS_FIELD, pal.elevated_hover);
    }
    p.draw_icon_close(close.inset_all(9.), pal.ink_secondary);
    hit_map.push(close, HitTarget::SettingsClose);
    let sidebar = side.inset(12., if compact { 8. } else { 20. });
    let tabs = [
        (General, "常规"),
        (Shortcuts, "快捷键"),
        (Layout, "窗口排布"),
        (LiveGroup, "活组"),
        (Appearance, "外观"),
        (Diagnostics, "关于与诊断"),
    ];
    let h = (sidebar.h / tabs.len() as f32 - dim::NAV_GAP).min(dim::NAV_HEIGHT);
    let nav = |i: usize| {
        DipRect::new(
            sidebar.x,
            if i == 5 {
                sidebar.bottom() - h
            } else {
                sidebar.y + i as f32 * (h + dim::NAV_GAP)
            },
            sidebar.w,
            h,
        )
    };
    let active = tabs.iter().position(|(t, _)| *t == view.tab).unwrap_or(1);
    let slider = p.motion.rect(Track::Nav, nav(active));
    #[cfg(feature = "paper-ui")]
    paper::selected(p, slider, pal, tokens::NAV_ACTIVE);
    #[cfg(not(feature = "paper-ui"))]
    {
        p.fill_rounded_rect(slider, dim::RADIUS_SEGMENT, pal.indicator);
        p.stroke_rounded_rect(slider, dim::RADIUS_SEGMENT, p.one_px(), pal.border);
    }
    for (i, (tab, label)) in tabs.iter().enumerate() {
        let r = nav(i);
        let target = HitTarget::SettingsTab(*tab);
        if view.hovered == Some(target) && active != i {
            p.fill_rounded_rect(r, dim::RADIUS_SEGMENT, pal.elevated_hover)
        }
        let icon = DipRect::new(r.x + 12., r.y + (r.h - 16.) / 2., 16., 16.);
        let ink = if active == i {
            pal.accent
        } else {
            pal.ink_secondary
        };
        match tab {
            General => p.draw_icon_settings(icon, ink),
            Shortcuts => {
                p.stroke_rounded_rect(icon.inset(0., 2.), 3., 1.4, ink);
                for j in 0..3 {
                    p.fill_rounded_rect(
                        DipRect::new(icon.x + 3. + 4. * j as f32, icon.y + 5., 2., 2.),
                        1.,
                        ink,
                    )
                }
                p.draw_line(
                    icon.x + 4.,
                    icon.y + 10.,
                    icon.x + 12.,
                    icon.y + 10.,
                    1.4,
                    ink,
                );
            }
            Layout => p.draw_layout_glyph(icon, ArrangementKind::Grid, ink),
            LiveGroup => p.draw_icon_link(icon, ink),
            Appearance => {
                p.stroke_circle(icon.x + 8., icon.y + 8., 7., 1.5, ink);
                p.fill_rounded_rect(icon.inset_all(4.), 4., ink);
            }
            Diagnostics => {
                p.stroke_circle(icon.x + 8., icon.y + 8., 7., 1.5, ink);
                p.draw_text(
                    "i",
                    icon,
                    TextStyle::SmallMedium,
                    ink,
                    TextAlign::Center,
                    true,
                );
            }
        }
        p.draw_text(
            label,
            r.split_left(38., 0.).1,
            TextStyle::Body,
            if cfg!(feature = "paper-ui") {
                ink
            } else {
                pal.ink_primary
            },
            TextAlign::Left,
            true,
        );
        if *tab == Shortcuts && !view.os_conflicts.is_empty() {
            p.fill_rounded_rect(
                DipRect::new(r.right() - 14., r.y + r.h / 2. - 3., 6., 6.),
                3.,
                pal.crimson,
            )
        }
        hit_map.push(r, target)
    }
    p.fill_rect(
        DipRect::new(side.right(), side.y, p.one_px(), side.h),
        pal.divider,
    );
    #[cfg(not(feature = "paper-ui"))]
    p.panel_background(main, SETTINGS_RADIUS_DIP, pal.rail_bg);
    p.opacity = p.motion.change(Track::Page, active as u64);
    let area = main.inset(
        if compact { 16. } else { 32. },
        if compact { 8. } else { 24. },
    );
    let (title, rest) = area.split_top(
        if compact { 26. } else { 38. },
        if compact { 4. } else { 20. },
    );
    p.draw_text(
        tabs[active].1,
        title,
        TextStyle::Heading,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    let (content, footer) = rest.split_bottom(32., 6.);
    let settings = view.settings;
    let row_h = (content.h / 4.).clamp(dim::SETTING_MIN_HEIGHT, dim::SETTING_HEIGHT);
    let row = |i: usize| content.grid_cell(1, 0., 0., row_h, i);
    let line = |p: &FramePainter<'_>, r: DipRect| {
        p.fill_rect(
            DipRect::new(r.x, r.bottom() - p.one_px(), r.w, p.one_px()),
            pal.divider,
        );
    };
    let toggle =
        |p: &mut FramePainter<'_>, r: DipRect, label: &str, sub: &str, on: bool, key: usize| {
            let text = r.split_right(dim::SWITCH_WIDTH, dim::SPACE_12).0;
            #[cfg(feature = "paper-ui")]
            let (first, second) = paper::setting_lines(text);
            #[cfg(not(feature = "paper-ui"))]
            let (first, second) = if r.h >= 50. {
                text.split_top(r.h * 0.54, 0.)
            } else {
                (text, DipRect::default())
            };
            p.draw_text(
                label,
                first,
                TextStyle::Body,
                pal.ink_primary,
                TextAlign::Left,
                true,
            );
            if !second.is_empty() {
                p.draw_text(
                    sub,
                    second,
                    TextStyle::Caption,
                    pal.ink_secondary,
                    TextAlign::Left,
                    true,
                );
            }
            p.switch(pal, r.switch_at(r.right() - dim::SWITCH_WIDTH), on, key);
            line(p, r)
        };
    match view.tab {
        #[cfg(feature = "paper-preview")]
        General => {
            let r = row(0);
            let (caption, message) = paper::setting_lines(r);
            p.draw_text(
                "启动方式",
                caption,
                TextStyle::Body,
                pal.ink_primary,
                TextAlign::Left,
                true,
            );
            p.draw_text(
                "预览版仅支持手动启动，不会更改登录启动项。",
                message,
                TextStyle::Caption,
                pal.ink_secondary,
                TextAlign::Left,
                true,
            );
            line(p, r);
        }
        #[cfg(not(feature = "paper-preview"))]
        General => {
            toggle(
                p,
                row(0),
                "登录时启动 PaneSet",
                "登录 Windows 后在通知区域运行。",
                settings.launch_at_startup,
                5,
            );
            hit_map.push(row(0), HitTarget::SettingsToggleStartup);
        }
        Shortcuts => {
            let short = content.h < dim::HOTKEY_COMPACT_LIMIT;
            let (hdr, rest) =
                content.split_top(if short { 0. } else { 22. }, if short { 0. } else { 8. });
            if !short {
                p.draw_text(
                    "全局快捷键",
                    hdr,
                    TextStyle::BodySemiBold,
                    pal.ink_primary,
                    TextAlign::Left,
                    true,
                )
            }
            let slots = HotkeySlot::ALL.len() as f32;
            let footer_h = if short {
                dim::HOTKEY_FOOTER_COMPACT_HEIGHT
            } else {
                dim::HOTKEY_FOOTER_HEIGHT
            };
            let rh =
                ((rest.h - footer_h) / slots).clamp(dim::HOTKEY_ROW_MIN, dim::HOTKEY_ROW_HEIGHT);
            #[cfg(feature = "paper-ui")]
            let control_width = HotkeySlot::ALL
                .into_iter()
                .map(|slot| settings.hotkeys.binding(slot))
                .filter(|b| b.enabled)
                .map(|b| b.display_label())
                .map(|label| crate::d2d::typography::settings_width(p.ctx, &label))
                .fold(dim::HOTKEY_MIN_WIDTH, f32::max)
                + dim::SWITCH_WIDTH
                + dim::HOTKEY_GAP;
            #[cfg(not(feature = "paper-ui"))]
            let control_width = dim::HOTKEY_MIN_WIDTH + dim::SWITCH_WIDTH + dim::HOTKEY_GAP;
            for (idx, slot) in HotkeySlot::ALL.into_iter().enumerate() {
                let r = rest.grid_cell(1, 0., 0., rh, idx);
                let binding = settings.hotkeys.binding(slot);
                let rec = view.recording_slot == Some(slot);
                let page_alpha = p.opacity;
                p.opacity *= p.motion.change(Track::Recording(idx), rec as u64);
                let conflict = view
                    .os_conflicts
                    .iter()
                    .find(|c| c.action_label == slot.label());
                let (label, controls) = r.split_right(control_width, dim::HOTKEY_GAP);
                let (key, sw) = controls.split_right(dim::SWITCH_WIDTH, dim::HOTKEY_GAP);
                let key = key.inset(
                    0.,
                    ((r.h - dim::HOTKEY_HEIGHT) * 0.5).max(dim::HOTKEY_INSET_MIN),
                );
                let target = HitTarget::SettingsRecordHotkey(slot);
                #[cfg(feature = "paper-ui")]
                let (caption, info) = paper::setting_lines(label);
                #[cfg(not(feature = "paper-ui"))]
                let (caption, info) = if rh >= 50. {
                    label.split_top(rh * 0.55, 0.)
                } else {
                    (label, DipRect::default())
                };
                let fg = if conflict.is_some() {
                    pal.crimson
                } else {
                    pal.ink_primary
                };
                p.draw_text(
                    slot.label(),
                    caption,
                    TextStyle::Body,
                    fg,
                    TextAlign::Left,
                    true,
                );
                if !info.is_empty() {
                    p.draw_text(
                        conflict
                            .map(|c| c.reason.as_str())
                            .unwrap_or(slot.description()),
                        info,
                        TextStyle::Caption,
                        if conflict.is_some() {
                            pal.crimson
                        } else {
                            pal.ink_secondary
                        },
                        TextAlign::Left,
                        true,
                    )
                }
                p.fill_rounded_rect(
                    key,
                    dim::RADIUS_FIELD,
                    if rec {
                        pal.accent_soft
                    } else if view.hovered == Some(target) {
                        pal.elevated_hover
                    } else {
                        pal.inset
                    },
                );
                p.stroke_rounded_rect(
                    key,
                    dim::RADIUS_FIELD,
                    p.one_px(),
                    if rec {
                        pal.accent
                    } else if conflict.is_some() {
                        pal.crimson
                    } else {
                        pal.border
                    },
                );
                let value = if rec {
                    "按下组合键…".to_owned()
                } else {
                    binding.display_label()
                };
                p.draw_text(
                    &value,
                    key,
                    if cfg!(feature = "paper-ui") && !rec && binding.enabled {
                        TextStyle::Mono
                    } else {
                        TextStyle::Small
                    },
                    if rec { pal.accent } else { fg },
                    TextAlign::Center,
                    true,
                );
                hit_map.push(key, target);
                p.switch(pal, sw.switch_at(sw.x), binding.enabled, idx);
                hit_map.push(sw, HitTarget::SettingsToggleHotkey(slot));
                p.opacity = page_alpha;
                line(p, r);
            }
            let mut rest = rest.split_top(slots * rh, 0.).1;
            if settings.hotkeys.has_photoshop_undo_conflict() {
                let (hint, next) = rest.split_top(if short { 24. } else { 32. }, 0.);
                rest = next;
                #[cfg(feature = "paper-ui")]
                let hint = {
                    p.fill_rounded_rect(hint, tokens::RADIUS_CONTROL, pal.amber_soft);
                    hint.inset(tokens::SPACE_12, 0.)
                };
                let (msg, fix) = hint.split_right(140., 4.);
                p.draw_text(
                    "Ctrl+Alt+Z 可能与 Photoshop 冲突",
                    msg,
                    TextStyle::Caption,
                    if cfg!(feature = "paper-ui") {
                        pal.amber
                    } else {
                        pal.ink_secondary
                    },
                    TextAlign::Left,
                    true,
                );
                p.draw_text(
                    "改用 Ctrl+Shift+Z",
                    fix,
                    TextStyle::Caption,
                    if cfg!(feature = "paper-ui") {
                        pal.amber
                    } else {
                        pal.accent
                    },
                    TextAlign::Right,
                    true,
                );
                hit_map.push(fix, HitTarget::SettingsFixPhotoshopUndo)
            }
            let (jump, keys) = rest.split_top(if short { 26. } else { 36. }, 0.);
            p.draw_text(
                &format!("拖动修饰键 · {}    ›", settings.drag_modifier.label()),
                jump,
                TextStyle::Small,
                pal.accent,
                TextAlign::Left,
                true,
            );
            hit_map.push(jump, HitTarget::SettingsTab(Layout));
            if keys.h >= 20. {
                #[cfg(feature = "paper-ui")]
                paper::key_hints(
                    p,
                    keys,
                    pal,
                    &[
                        ("Ctrl+F", "搜索"),
                        ("Shift+Enter", "勾选后继续"),
                        ("Alt", "按住查看快捷键"),
                        ("Enter", "排布"),
                    ],
                    TextAlign::Left,
                );
                #[cfg(not(feature = "paper-ui"))]
                p.draw_text(
                    "Ctrl+F 搜索       Alt+1 / 2 / 3 切换布局       Alt+S 轮换       Enter 排布",
                    keys.split_top(32., 0.).0,
                    TextStyle::Caption,
                    pal.ink_secondary,
                    TextAlign::Left,
                    true,
                )
            }
        }
        Layout => {
            let mut segment = |p: &mut FramePainter<'_>,
                               idx: usize,
                               name: &str,
                               items: &[(HitTarget, &str)],
                               current: HitTarget| {
                let r = row(idx);
                let (label, box_rect) =
                    r.split_right(dim::SETTING_CONTROL_WIDTH, dim::SETTING_CONTROL_GAP);
                let box_rect = box_rect.inset(0., (box_rect.h - dim::SEGMENT_HEIGHT) / 2.);
                p.draw_text(
                    name,
                    label,
                    TextStyle::Body,
                    pal.ink_primary,
                    TextAlign::Left,
                    true,
                );
                p.fill_rounded_rect(box_rect, dim::RADIUS_SEGMENT, pal.inset);
                for (i, (target, text)) in items.iter().enumerate() {
                    let cell = box_rect.segment(items.len(), i);
                    if *target == current {
                        let active = p.motion.rect(Track::Toggle(idx + 10), cell);
                        #[cfg(feature = "paper-ui")]
                        paper::selected(p, active, pal, tokens::TOGGLE_PICKED);
                        #[cfg(not(feature = "paper-ui"))]
                        p.fill_rounded_rect(active, dim::RADIUS_CONTROL, pal.indicator);
                    }
                    p.draw_text(
                        text,
                        cell,
                        TextStyle::Small,
                        if *target == current {
                            pal.accent
                        } else {
                            pal.ink_secondary
                        },
                        TextAlign::Center,
                        true,
                    );
                    hit_map.push(cell, *target)
                }
                line(p, r)
            };
            let layout = |kind| HitTarget::SettingsDefaultLayout(kind);
            segment(
                p,
                0,
                "默认布局",
                &[
                    (layout(ArrangementKind::Automatic), "自动"),
                    (layout(ArrangementKind::Columns), "等宽"),
                    (layout(ArrangementKind::MainAndOthers), "主辅"),
                    (layout(ArrangementKind::Grid), "网格"),
                ],
                layout(settings.default_layout),
            );
            segment(
                p,
                1,
                &format!("窗口间距   {} px", settings.gap_px),
                &[
                    (HitTarget::SettingsGap(0), "0"),
                    (HitTarget::SettingsGap(6), "6"),
                    (HitTarget::SettingsGap(12), "12"),
                    (HitTarget::SettingsGap(16), "16"),
                ],
                HitTarget::SettingsGap(settings.gap_px),
            );
            let r = row(3);
            let (title, keys) = r.split_right(dim::SETTING_CONTROL_WIDTH, dim::SETTING_CONTROL_GAP);
            #[cfg(feature = "paper-ui")]
            let (first, second) = paper::setting_lines(title);
            #[cfg(not(feature = "paper-ui"))]
            let (first, second) = if r.h >= 50. {
                title.split_top(r.h * 0.54, 0.)
            } else {
                (title, DipRect::default())
            };
            p.draw_text(
                "拖动修饰键",
                first,
                TextStyle::Body,
                pal.ink_primary,
                TextAlign::Left,
                true,
            );
            p.draw_text(
                &format!("可多选   ·   {}", settings.drag_modifier.label()),
                second,
                TextStyle::Caption,
                pal.ink_secondary,
                TextAlign::Left,
                true,
            );
            for (idx, key) in DragModifier::KEYS.into_iter().enumerate() {
                let cell = keys
                    .inset(0., (r.h - dim::MODIFIER_HEIGHT) * 0.5)
                    .grid_cell(
                        DragModifier::KEYS.len(),
                        dim::MODIFIER_GAP,
                        0.,
                        dim::MODIFIER_HEIGHT,
                        idx,
                    );
                let target = HitTarget::SettingsDragModifier(key);
                let selected = settings.drag_modifier.contains(key);
                let t = p
                    .motion
                    .value(Track::Toggle(20 + idx), u8::from(selected) as f32);
                #[cfg(feature = "paper-ui")]
                let (radius, edge) = (
                    tokens::RADIUS_CONTROL,
                    rgba(tokens::SELECTION_EDGE, pal.mode),
                );
                #[cfg(not(feature = "paper-ui"))]
                let (radius, edge) = (dim::RADIUS_FIELD, pal.accent);
                p.fill_rounded_rect(cell, radius, pal.inset.mix(pal.accent_soft, t));
                p.stroke_rounded_rect(cell, radius, p.one_px(), pal.border.mix(edge, t));
                p.draw_text(
                    key.label(),
                    cell,
                    TextStyle::SmallMedium,
                    pal.ink_secondary.mix(pal.accent, t),
                    TextAlign::Center,
                    true,
                );
                hit_map.push(cell, target);
            }
            line(p, r);
            let hint = if settings.drag_modifier.is_fancyzones_conflict_risk() {
                "当前修饰键可能与 FancyZones 冲突。"
            } else if cfg!(feature = "paper-ui")
                && settings.drag_modifier.contains(DragModifier::Win)
            {
                "按住修饰键拖动标题栏，用滚轮或划过模板切换。"
            } else if cfg!(feature = "paper-ui") {
                "按住修饰键拖动标题栏，用 1 至 6 或滚轮切换模板。"
            } else {
                "按住修饰键拖动窗口标题栏时显示布局区域。"
            };
            toggle(p, row(2), "显示投放分区", hint, settings.drag_enabled, 6);
            hit_map.push(row(2), HitTarget::SettingsToggleDragEnabled);
        }
        LiveGroup => {
            toggle(
                p,
                row(0),
                "默认创建活组",
                "同组窗口一起置前，拖动中缝可联动调整大小。",
                settings.default_live_group,
                7,
            );
            hit_map.push(row(0), HitTarget::SettingsToggleDefaultLiveGroup);
            #[cfg(feature = "paper-ui")]
            let (heading, description) = paper::setting_lines(row(1));
            #[cfg(not(feature = "paper-ui"))]
            let (heading, description) = row(1).split_top(32., 0.);
            p.draw_text(
                "同步滚动",
                heading,
                TextStyle::BodySemiBold,
                pal.ink_primary,
                TextAlign::Left,
                true,
            );
            p.draw_text(
                "在活组工具条开启。当前支持符合条件的 Chrome 与 Edge 窗口。",
                if description.h >= 18. {
                    description
                } else {
                    row(2)
                },
                TextStyle::Small,
                pal.ink_secondary,
                TextAlign::Left,
                true,
            );
        }
        Appearance => {
            let remaining = {
                let card_h = if content.h < 240. {
                    dim::THEME_COMPACT_HEIGHT
                } else {
                    dim::THEME_HEIGHT
                };
                for (i, (theme, label)) in [
                    (ThemePreference::System, "跟随系统"),
                    (ThemePreference::Light, "浅色"),
                    (ThemePreference::Dark, "深色"),
                ]
                .into_iter()
                .enumerate()
                {
                    let r = content.grid_cell(3, dim::THEME_GAP, 0., card_h, i);
                    let target = HitTarget::SettingsTheme(theme);
                    let active = settings.theme == theme;
                    #[cfg(feature = "paper-ui")]
                    let (radius, edge, weight, selected) = (
                        tokens::RADIUS_TILE,
                        rgba(tokens::SELECTION_EDGE, pal.mode),
                        p.one_px(),
                        rgba(tokens::CONTROL_SELECTED, pal.mode),
                    );
                    #[cfg(not(feature = "paper-ui"))]
                    let (radius, edge, weight, selected) = (13., pal.accent, 1.5, pal.accent_soft);
                    p.fill_rounded_rect(
                        r,
                        radius,
                        if active {
                            selected
                        } else if view.hovered == Some(target) {
                            pal.elevated_hover
                        } else {
                            pal.inset
                        },
                    );
                    let (sample, label_rect) = r.inset_all(dim::THEME_INSET).split_bottom(25., 8.);
                    #[cfg(feature = "paper-ui")]
                    paper::theme_sample(p, sample, i, pal);
                    #[cfg(not(feature = "paper-ui"))]
                    {
                        let dark = Palette::for_mode(crate::theme::ThemeMode::Dark);
                        let light = Palette::for_mode(crate::theme::ThemeMode::Light);
                        let (left, right) = sample.split_left(sample.w * 0.36, 0.);
                        p.fill_rounded_rect(
                            sample,
                            8.,
                            if i == 2 {
                                dark.hud_bg_solid
                            } else {
                                light.hud_bg_solid
                            },
                        );
                        p.fill_rounded_rect(
                            left,
                            7.,
                            if i == 1 { light.inset } else { dark.rail_bg },
                        );
                        p.fill_rounded_rect(
                            left.inset_all(5.).split_top(10., 0.).0,
                            4.,
                            pal.accent_soft,
                        );
                        p.fill_rounded_rect(
                            right.inset_all(6.).split_bottom(12., 0.).1,
                            4.,
                            if i == 2 { dark.primary } else { light.primary },
                        );
                    }
                    if active {
                        let slider = p.motion.rect(Track::Theme, r);
                        p.stroke_rounded_rect(slider, radius, weight, edge);
                    }
                    p.draw_text(
                        label,
                        label_rect,
                        TextStyle::Body,
                        if active { pal.accent } else { pal.ink_primary },
                        TextAlign::Center,
                        true,
                    );
                    hit_map.push(r, target)
                }
                content.split_top(card_h, if compact { 6. } else { 24. }).1
            };
            let (r, help) = remaining.split_top(38., 4.);
            let (title, controls) = r.split_right((r.w * 0.66).min(370.), 8.);
            let value = pal.transparency_percent(backdrop);
            p.draw_text(
                "背景透明度",
                title,
                TextStyle::Body,
                pal.ink_primary,
                TextAlign::Left,
                true,
            );
            let (minus, rest) = controls.split_left(28., 6.);
            let (rest, number) = rest.split_right(48., 6.);
            let (track, plus) = rest.split_right(28., 6.);
            let enabled = backdrop != BackdropKind::SolidFallback;
            let tint = if enabled {
                pal.accent
            } else {
                pal.ink_tertiary
            };
            for (rect, label, step) in [(minus, "−", -1), (plus, "+", 1)] {
                let button = rect.inset(0., 5.);
                p.fill_rounded_rect(button, 8., pal.inset);
                p.draw_text(
                    label,
                    button,
                    TextStyle::BodySemiBold,
                    pal.ink_secondary,
                    TextAlign::Center,
                    true,
                );
                if enabled {
                    hit_map.push(button, HitTarget::SettingsTransparencyStep(step));
                }
            }
            let rail = track.inset(8., (track.h - 4.) / 2.);
            let w = rail.w * value as f32 / MAX_TRANSPARENCY as f32;
            p.fill_rounded_rect(rail, 2., pal.border_strong);
            p.fill_rounded_rect(DipRect::new(rail.x, rail.y, w, 4.), 2., tint);
            let knob = DipRect::new(rail.x + w - 8., rail.y - 6., 16., 16.);
            p.fill_rounded_rect(knob, 8., tint);
            p.fill_rounded_rect(knob.inset_all(3.), 5., pal.hud_bg_solid);
            if enabled {
                hit_map.push(track, HitTarget::SettingsTransparency);
            }
            p.draw_text_tabular(
                &format!("{value}%"),
                number,
                TextStyle::BodySemiBold,
                tint,
                TextAlign::Right,
                true,
            );
            if help.h >= 18. {
                p.draw_text(
                    if enabled {
                        "仅调整面板背景，文字、图标和窗口预览保持清晰。"
                    } else {
                        "系统透明效果不可用，当前使用不透明背景。"
                    },
                    help.split_top(24., 0.).0,
                    TextStyle::Caption,
                    pal.ink_secondary,
                    TextAlign::Left,
                    true,
                );
            }
        }
        Diagnostics => {
            let daemon = view
                .status
                .map(|st| {
                    format!(
                        "运行中 · PID {} · {} 个显示器 · {} 个窗口",
                        st.pid, st.display_count, st.window_count
                    )
                })
                .unwrap_or_else(|| "未连接".into());
            let config = crate::settings::default_settings_path();
            for (i, (name, value)) in [
                ("PaneSet", env!("CARGO_PKG_VERSION")),
                ("守护进程", daemon.as_str()),
                ("绘制方式", "Direct2D · DirectComposition · DWM"),
                ("权限", "跟随当前用户权限"),
                (
                    "窗口隐藏",
                    if view.status.is_some_and(|s| s.capabilities.cloak_supported) {
                        "DWM 隐藏"
                    } else {
                        "标准隐藏"
                    },
                ),
                ("配置文件", config.to_string_lossy().as_ref()),
            ]
            .into_iter()
            .enumerate()
            {
                let r = content.grid_cell(1, 0., 0., (content.h / 6.).min(56.), i);
                let (label, val) = r.split_left(92., 4.);
                p.draw_text(
                    name,
                    label,
                    TextStyle::Body,
                    pal.ink_primary,
                    TextAlign::Left,
                    true,
                );
                p.draw_text(
                    value,
                    val,
                    TextStyle::Small,
                    pal.ink_secondary,
                    TextAlign::Right,
                    true,
                );
                line(p, r);
            }
        }
    }
    let can_reset =
        view.tab != Diagnostics && !(cfg!(feature = "paper-preview") && view.tab == General);
    let (info, button) = footer.split_right(if can_reset { 146. } else { 0. }, 8.);
    let alpha = p
        .motion
        .change(Track::Notice, u64::from(view.inline_feedback.is_some()));
    if let Some(feedback) = view.inline_feedback {
        p.draw_text(
            feedback,
            info,
            TextStyle::Caption,
            pal.ink_secondary.with_alpha(alpha),
            TextAlign::Left,
            true,
        )
    }
    if !button.is_empty() {
        if view.hovered == Some(HitTarget::SettingsResetDefaults) {
            p.fill_rounded_rect(button, 9., pal.elevated_hover)
        }
        p.stroke_rounded_rect(button, 9., p.one_px(), pal.border);
        p.draw_text(
            "恢复此页默认设置",
            button,
            TextStyle::Small,
            pal.ink_primary,
            TextAlign::Center,
            true,
        );
        hit_map.push(button, HitTarget::SettingsResetDefaults);
    }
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

fn request_replacement(
    hwnd: HWND,
    inner: &mut SettingsInner,
    slot: HotkeySlot,
    combo: HotkeyCombo,
) -> bool {
    if let Some(existing) = inner.settings.hotkeys.duplicate_conflict(slot, combo) {
        inner.recording_slot = Some(slot);
        #[cfg(feature = "panels-preview")]
        {
            inner.focus = Some(HitTarget::SettingsRecordHotkey(slot).into());
        }
        inner.inline_feedback = Some(format!(
            "{} 已被「{}」占用，请换一个组合键",
            combo.format_label(),
            existing
        ));
        render_settings(hwnd, inner);
        return true;
    }
    false
}

fn modifiers() -> u32 {
    let down = |key: u16| unsafe { GetKeyState(key as i32) < 0 };
    crate::settings::modifier_bits(
        down(VK_CONTROL.0),
        down(VK_MENU.0),
        down(VK_SHIFT.0),
        down(VK_LWIN.0) || down(VK_RWIN.0),
    )
}

fn try_capture_key(hwnd: HWND, inner: &mut SettingsInner, vk: u32, mods: u32) -> bool {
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
    let combo = HotkeyCombo::new(mods, vk);
    if !combo.is_valid() {
        inner.inline_feedback = Some(
            if vk == 0x7b {
                "F12 为系统保留键，请换一个按键"
            } else {
                "请至少组合 Ctrl、Alt、Shift 或 Win 之一"
            }
            .into(),
        );
        render_settings(hwnd, inner);
        return true;
    };
    record_combo(hwnd, inner, slot, combo);
    true
}

fn record_combo(hwnd: HWND, inner: &mut SettingsInner, slot: HotkeySlot, combo: HotkeyCombo) {
    if request_replacement(hwnd, inner, slot, combo) {
        return;
    }
    let binding = inner.settings.hotkeys.binding_mut(slot);
    binding.combo = combo;
    binding.enabled = true;
    inner.recording_slot = None;
    let feedback = format!("已更新「{}」为 {}", slot.label(), combo.format_label());
    #[cfg(feature = "panels-preview")]
    let feedback = match panels::shortcut_hint(&inner.settings, combo) {
        Some(hint) => format!("已设置 {}。{hint}", combo.format_label()),
        None => feedback,
    };
    inner.inline_feedback = Some(feedback);
    render_settings(hwnd, inner);
    notify_settings_changed(inner);
}

fn slider_value(inner: &SettingsInner, x: f32) -> Option<u8> {
    let track = inner
        .hit_map
        .bounds_for(HitTarget::SettingsTransparency)?
        .inset(8., 0.);
    Some((((x - track.x) / track.w.max(1.)).clamp(0., 1.) * MAX_TRANSPARENCY as f32).round() as u8)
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
        WM_ERASEBKGND => LRESULT(1),
        WM_NCLBUTTONDBLCLK => LRESULT(0),
        #[cfg(feature = "panels-preview")]
        windows::Win32::UI::WindowsAndMessaging::WM_DPICHANGED => {
            if cell.try_borrow().is_ok_and(|inner| inner.visible) && lparam.0 != 0 {
                let suggested = unsafe { *(lparam.0 as *const windows::Win32::Foundation::RECT) };
                let dpi = (wparam.0 as u32 & 0xffff).max(96);
                let rect = panels::fit_window(suggested, dpi);
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        rect.x,
                        rect.y,
                        rect.width,
                        rect.height,
                        windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER
                            | windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE,
                    );
                }
                if let Ok(mut inner) = cell.try_borrow_mut() {
                    inner.dpi = dpi;
                    ensure_settings_surface(
                        &mut inner,
                        hwnd,
                        rect.width as u32,
                        rect.height as u32,
                    );
                    render_settings(hwnd, &mut inner);
                }
            }
            LRESULT(0)
        }
        #[cfg(feature = "panels-preview")]
        windows::Win32::UI::WindowsAndMessaging::WM_KILLFOCUS => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.recording_slot.take().is_some()
            {
                inner.inline_feedback = None;
                render_settings(hwnd, &mut inner);
            }
            LRESULT(0)
        }
        #[cfg(feature = "panels-preview")]
        windows::Win32::UI::WindowsAndMessaging::WM_MOUSEWHEEL => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
                && inner.preview.is_none()
                && !inner.practice.dragging()
            {
                panels::scroll(hwnd, &mut inner, -((wparam.0 >> 16) as i16 as f32) * 0.45);
            }
            LRESULT(0)
        }
        WM_NCHITTEST => {
            let mut pt = POINT {
                x: (lparam.0 & 0xFFFF) as i16 as i32,
                y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
            };
            let _ = unsafe { ScreenToClient(hwnd, &mut pt) };
            let is_caption = if let Ok(inner) = cell.try_borrow()
                && inner.visible
                && inner.recording_slot.is_none()
            {
                let scale = DpiScale::from_dpi(inner.dpi);
                inner
                    .hit_map
                    .hit_test(scale.to_dip(pt.x as f32), scale.to_dip(pt.y as f32))
                    .is_none()
            } else {
                false
            };
            LRESULT(if is_caption { HTCAPTION } else { HTCLIENT } as isize)
        }
        #[cfg(feature = "panels-preview")]
        WM_MOUSELEAVE => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.hovered.take().is_some()
            {
                render_settings(hwnd, &mut inner);
            }
            LRESULT(0)
        }
        WM_NCMOUSEMOVE => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
                && inner.hovered.take().is_some()
            {
                render_settings(hwnd, &mut inner);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        windows::Win32::UI::WindowsAndMessaging::WM_TIMER if wparam.0 == crate::motion::TIMER => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                render_settings(hwnd, &mut inner);
            }
            LRESULT(0)
        }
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
                if inner.preview.is_some() {
                    if vk == VK_ESCAPE.0 as u32 {
                        inner.preview = None;
                        render_settings(hwnd, &mut inner);
                        drop(inner);
                        unsafe {
                            let _ = ReleaseCapture();
                        }
                    }
                    return LRESULT(0);
                }
                #[cfg(feature = "panels-preview")]
                if !inner.visible
                    || interaction::keydown(
                        hwnd,
                        &mut inner,
                        vk,
                        lparam.0 & (1 << 30) != 0,
                        modifiers(),
                    )
                {
                    return LRESULT(0);
                }
                #[cfg(not(feature = "panels-preview"))]
                if try_capture_key(hwnd, &mut inner, vk, modifiers()) {
                    return LRESULT(0);
                }
                #[cfg(feature = "panels-preview")]
                if msg == WM_KEYDOWN && matches!(vk, 0x21..=0x24) {
                    let delta = match vk {
                        0x21 => -156.,
                        0x22 => 156.,
                        0x23 => inner.limit,
                        _ => -inner.limit,
                    };
                    panels::scroll(hwnd, &mut inner, delta);
                    return LRESULT(0);
                }
                #[cfg(not(feature = "panels-preview"))]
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
                if inner.preview.is_some() {
                    let next = slider_value(&inner, scale.to_dip(x_px));
                    if next != inner.preview {
                        inner.preview = next;
                        render_settings(hwnd, &mut inner);
                    }
                    return LRESULT(0);
                }
                let hit = inner
                    .hit_map
                    .hit_test(scale.to_dip(x_px), scale.to_dip(y_px));
                #[cfg(feature = "panels-preview")]
                if hit.is_some() && inner.hovered.is_none() {
                    use windows::Win32::UI::Input::KeyboardAndMouse::{
                        TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
                    };
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        ..Default::default()
                    };
                    unsafe {
                        let _ = TrackMouseEvent(&mut track);
                    }
                }
                if hit != inner.hovered {
                    inner.hovered = hit;
                    render_settings(hwnd, &mut inner);
                }
            }
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_LBUTTONDOWN => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                let scale = DpiScale::from_dpi(inner.dpi);
                let x = scale.to_dip(lparam.0 as i16 as f32);
                let y = scale.to_dip((lparam.0 >> 16) as i16 as f32);
                #[cfg(feature = "panels-preview")]
                if matches!(inner.hit_map.hit_test(x, y), Some(SettingsAction::Zone(_))) {
                    inner.practice = Practice::Dragging;
                    inner.inline_feedback = None;
                    render_settings(hwnd, &mut inner);
                    drop(inner);
                    unsafe {
                        let _ = SetCapture(hwnd);
                    }
                    return LRESULT(0);
                }
                let slider = HitTarget::SettingsTransparency;
                #[cfg(feature = "panels-preview")]
                let slider = SettingsAction::Control(slider);
                if inner.hit_map.hit_test(x, y) == Some(slider) {
                    #[cfg(feature = "panels-preview")]
                    {
                        inner.focus = None;
                    }
                    inner.preview = slider_value(&inner, x);
                    inner.inline_feedback = None;
                    render_settings(hwnd, &mut inner);
                    drop(inner);
                    unsafe {
                        let _ = SetCapture(hwnd);
                    }
                } else {
                    render_settings(hwnd, &mut inner);
                }
            }
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_CAPTURECHANGED => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                #[cfg(feature = "panels-preview")]
                if inner.practice.dragging() {
                    inner.practice = Practice::Ready;
                    render_settings(hwnd, &mut inner);
                }
                if inner.preview.take().is_some() {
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
                if inner.preview.take().is_some() {
                    if let Some(value) = slider_value(&inner, scale.to_dip(x_px)) {
                        inner.settings.transparency = Some(value);
                        notify_settings_changed(&inner);
                    }
                    render_settings(hwnd, &mut inner);
                    drop(inner);
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    return LRESULT(0);
                }
                let hit = inner
                    .hit_map
                    .hit_test(scale.to_dip(x_px), scale.to_dip(y_px));
                #[cfg(feature = "panels-preview")]
                if inner.practice.dragging() {
                    interaction::drop_sample(hwnd, &mut inner, hit, modifiers());
                    drop(inner);
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    return LRESULT(0);
                }
                if let Some(target) = hit {
                    #[cfg(feature = "panels-preview")]
                    interaction::activate(hwnd, &mut inner, target, false);
                    #[cfg(not(feature = "panels-preview"))]
                    handle_settings_click(hwnd, &mut inner, target);
                }
                #[cfg(feature = "panels-preview")]
                if hit.is_none() && inner.recording_slot.take().is_some() {
                    inner.focus = None;
                    inner.inline_feedback = None;
                    render_settings(hwnd, &mut inner);
                }
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn handle_settings_click(hwnd: HWND, inner: &mut SettingsInner, target: HitTarget) {
    #[cfg(feature = "panels-preview")]
    if matches!(target, HitTarget::SettingsRecordHotkey(_)) {
        inner.practice = Practice::Off;
    } else {
        inner.recording_slot = None;
    }
    let mut changed = false;
    match target {
        HitTarget::SettingsTab(tab) => {
            inner.tab = tab;
            #[cfg(feature = "panels-preview")]
            {
                inner.practice = Practice::Off;
                inner.scroll = 0.;
                inner.hovered = None;
            }
            inner.recording_slot = None;
            inner.inline_feedback = None;
        }
        HitTarget::SettingsRecordHotkey(slot) => {
            inner.inline_feedback = None;
            inner.recording_slot = if inner.recording_slot == Some(slot) {
                None
            } else {
                Some(slot)
            };
        }
        HitTarget::SettingsToggleHotkey(slot) => {
            let binding = inner.settings.hotkeys.binding(slot);
            if !binding.enabled && request_replacement(hwnd, inner, slot, binding.combo) {
                return;
            }
            inner.recording_slot = None;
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
            if request_replacement(
                hwnd,
                inner,
                HotkeySlot::Undo,
                HotkeyCombo::ctrl_shift(b'Z' as u32),
            ) {
                return;
            }
            inner.recording_slot = None;
            inner.settings.hotkeys.apply_photoshop_undo_fix();
            inner.inline_feedback = Some("已将撤销快捷键改为 Ctrl+Shift+Z".into());
            changed = true;
        }
        HitTarget::SettingsToggleDragEnabled => {
            inner.settings.drag_enabled = !inner.settings.drag_enabled;
            #[cfg(feature = "panels-preview")]
            {
                inner.inline_feedback = Some(if inner.settings.drag_enabled {
                    format!(
                        "按住 {} 拖动标题栏，显示投放分区",
                        inner.settings.drag_modifier.label()
                    )
                } else {
                    "已关闭投放分区".into()
                });
            }
            #[cfg(not(feature = "panels-preview"))]
            {
                inner.inline_feedback = Some(if inner.settings.drag_enabled {
                    "已启用单窗拖动投放蓝图".into()
                } else {
                    "已关闭单窗拖动投放蓝图".into()
                });
            }
            changed = true;
        }
        HitTarget::SettingsDragModifier(modifier) => {
            if let Some(next) = inner.settings.drag_modifier.toggle(modifier) {
                inner.settings.drag_modifier = next;
                inner.inline_feedback = Some(if inner.settings.drag_enabled {
                    format!("按住 {} 拖动窗口标题栏", next.label())
                } else {
                    format!("已保存 {}，开启「显示投放分区」后生效", next.label())
                });
                changed = true;
            } else {
                inner.inline_feedback = Some("至少保留一个修饰键，可先选择其他键。".into());
            }
        }
        HitTarget::SettingsTransparencyStep(step) => {
            let value = inner.settings.transparency.unwrap_or_else(|| {
                Palette::for_mode(inner.theme).transparency_percent(inner.backdrop)
            });
            let next = value.saturating_add_signed(step).min(MAX_TRANSPARENCY);
            if value != next {
                inner.settings.transparency = Some(next);
                inner.inline_feedback = None;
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
        HitTarget::SettingsToggleDefaultLiveGroup => {
            inner.settings.default_live_group = !inner.settings.default_live_group;
            #[cfg(feature = "panels-preview")]
            {
                inner.inline_feedback = Some(if inner.settings.default_live_group {
                    "排布后自动创建活组".into()
                } else {
                    "已关闭自动创建活组".into()
                });
            }
            #[cfg(not(feature = "panels-preview"))]
            {
                inner.inline_feedback = Some(if inner.settings.default_live_group {
                    "已开启：排布后默认建立活组 (LiveGroup)".into()
                } else {
                    "已关闭：排布后不自动建立活组".into()
                });
            }
            changed = true;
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
            let defaults = AppSettings::default();
            match inner.tab {
                #[cfg(feature = "paper-preview")]
                SettingsTab::General => return,
                #[cfg(not(feature = "paper-preview"))]
                SettingsTab::General => {
                    inner.settings.launch_at_startup = defaults.launch_at_startup
                }
                SettingsTab::Shortcuts => {
                    inner.settings.hotkeys.reset_defaults();
                    #[cfg(feature = "panels-preview")]
                    {
                        inner.settings.drag_modifier = defaults.drag_modifier;
                        inner.settings.drag_enabled = defaults.drag_enabled;
                    }
                }
                SettingsTab::Layout => {
                    inner.settings.default_layout = defaults.default_layout;
                    inner.settings.gap_px = defaults.gap_px;
                    inner.settings.drag_modifier = defaults.drag_modifier;
                    inner.settings.drag_enabled = defaults.drag_enabled;
                }
                SettingsTab::LiveGroup => {
                    inner.settings.default_live_group = defaults.default_live_group
                }
                SettingsTab::Appearance => {
                    inner.settings.theme = defaults.theme;
                    #[cfg(feature = "panels-preview")]
                    {
                        inner.settings.paper_white = defaults.paper_white;
                    }
                    inner.settings.transparency = defaults.transparency
                }
                SettingsTab::Diagnostics => return,
            }
            inner.inline_feedback = Some("已恢复此页默认设置".into());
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

#[cfg(all(test, feature = "panels-preview"))]
mod panel_surfaces;
