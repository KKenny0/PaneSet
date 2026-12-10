use std::cell::RefCell;
use std::rc::Rc;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
    GetCursorPos, GetWindowLongPtrW, HCURSOR, HWND_TOPMOST, IDC_ARROW, LoadCursorW, PostMessageW,
    RegisterClassW, SW_HIDE, SW_SHOW, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, WA_INACTIVE, WM_ACTIVATE, WM_CLOSE, WM_KEYDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};
use windows::core::w;

use crate::d2d::{
    DCompSurface, FramePainter, GraphicsContext, TextAlign, TextStyle, apply_window_backdrop,
    rect_to_protocol, resolve_backdrop,
};
use crate::layout_box::{DipRect, DpiScale, anchor_popover};
use crate::state::{HitMap, HitTarget, NoticeSeverity, TrayPopoverState};
use crate::theme::{BackdropKind, Palette, ThemeMode};

const POPOVER_CLASS: windows::core::PCWSTR = w!("PaneSetTrayPopoverWindow");
const POPOVER_WIDTH_DIP: f32 = 336.0;
const POPOVER_RADIUS_DIP: f32 = 10.0;

pub const WM_APP_POPOVER_ACTION: u32 = 0x8000 + 0x31;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum PopoverCommand {
    SummonHud = 1,
    Mru2 = 2,
    ArrangeScreen = 3,
    UndoLatest = 4,
    Refresh = 5,
    Quit = 6,
    OpenSettings = 7,
    RestoreSnapshotBase = 100,
}

struct PopoverInner {
    host_hwnd: HWND,
    graphics: Rc<GraphicsContext>,
    surface: Option<DCompSurface>,
    theme: ThemeMode,
    backdrop: BackdropKind,
    state: TrayPopoverState,
    hit_map: HitMap,
    dpi: u32,
    visible: bool,
    showing: bool,
}

pub struct TrayPopover {
    hwnd: HWND,
    inner: Box<RefCell<PopoverInner>>,
}

impl TrayPopover {
    pub fn create(
        host_hwnd: HWND,
        graphics: Rc<GraphicsContext>,
        theme: ThemeMode,
    ) -> windows::core::Result<Self> {
        let hinstance = unsafe { GetModuleHandleW(None)? };
        let cursor = unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or(HCURSOR::default()) };
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(popover_wnd_proc),
            hInstance: hinstance.into(),
            hCursor: cursor,
            lpszClassName: POPOVER_CLASS,
            ..Default::default()
        };
        unsafe {
            let _ = RegisterClassW(&wc);
        }

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                POPOVER_CLASS,
                w!("PaneSet Tray"),
                WS_POPUP,
                0,
                0,
                336,
                420,
                Some(host_hwnd),
                None,
                Some(hinstance.into()),
                None,
            )?
        };

        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let backdrop = apply_window_backdrop(hwnd, theme, resolve_backdrop());

        let inner = Box::new(RefCell::new(PopoverInner {
            host_hwnd,
            graphics,
            surface: None,
            theme,
            backdrop,
            state: TrayPopoverState::default(),
            hit_map: HitMap::default(),
            dpi,
            visible: false,
            showing: false,
        }));
        let ptr = (&*inner as *const RefCell<PopoverInner>) as isize;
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

    pub fn set_theme(&self, theme: ThemeMode) {
        let mut inner = self.inner.borrow_mut();
        inner.theme = theme;
        inner.backdrop = apply_window_backdrop(self.hwnd, theme, resolve_backdrop());
        if inner.visible {
            render_popover(self.hwnd, &mut inner);
        }
    }

    pub fn show(&self, state: TrayPopoverState, anchor_override: Option<POINT>) {
        let anchor = anchor_override.unwrap_or_else(|| {
            let mut pt = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut pt);
            }
            pt
        });

        let work_area = work_area_at_point(anchor);
        let hmon_dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);
        let scale = DpiScale::from_dpi(hmon_dpi);
        let desired_h_dip = compute_popover_height(&state);
        let width_px = scale.to_px_i32(POPOVER_WIDTH_DIP);
        let height_px = scale.to_px_i32(desired_h_dip);
        let rect = anchor_popover(
            anchor.x,
            anchor.y,
            work_area,
            width_px,
            height_px,
            scale.to_px_i32(8.0),
        );

        {
            let mut inner = self.inner.borrow_mut();
            inner.showing = true;
            inner.state = state;
            inner.dpi = hmon_dpi;
            ensure_surface(&mut inner, self.hwnd, rect.width as u32, rect.height as u32);
            render_popover(self.hwnd, &mut inner);
        }

        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
            let _ = ShowWindow(self.hwnd, SW_SHOW);
            let _ = SetForegroundWindow(self.hwnd);
        }

        let mut inner = self.inner.borrow_mut();
        inner.visible = true;
        inner.showing = false;
        let updated_dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);
        if updated_dpi != inner.dpi {
            inner.dpi = updated_dpi;
            ensure_surface(&mut inner, self.hwnd, rect.width as u32, rect.height as u32);
            render_popover(self.hwnd, &mut inner);
        }
    }

    pub fn hide(&self) {
        let mut inner = self.inner.borrow_mut();
        if !inner.visible {
            return;
        }
        inner.visible = false;
        inner.state.hovered = None;
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
        inner.surface = None;
        inner.graphics.trim();
    }
}

impl Drop for TrayPopover {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn work_area_at_point(pt: POINT) -> paneset_protocol::Rect {
    let hmon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(hmon, &mut mi).as_bool() } {
        rect_to_protocol(mi.rcWork)
    } else {
        paneset_protocol::Rect::new(0, 0, 1920, 1040)
    }
}

fn compute_popover_height(state: &TrayPopoverState) -> f32 {
    let mut h = 14.0 + 46.0 + 10.0; // header
    if !state.hotkey_conflicts.is_empty() {
        h += 24.0 + (state.hotkey_conflicts.len().min(4) as f32) * 18.0 + 10.0;
    }
    if state.last_notice.is_some() {
        h += 32.0 + 8.0;
    }
    h += 1.0 + 8.0 + 4.0 * 32.0 + 8.0; // 4 quick actions
    let snap_rows = state.snapshots.len().clamp(1, 4) as f32;
    h += 1.0 + 26.0 + snap_rows * 40.0 + 8.0; // snapshot stack
    h += 1.0 + 42.0 + 10.0; // footer
    h
}

fn ensure_surface(inner: &mut PopoverInner, hwnd: HWND, width_px: u32, height_px: u32) {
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

fn render_popover(_hwnd: HWND, inner: &mut PopoverInner) {
    let palette = Palette::for_mode(inner.theme);
    let backdrop = inner.backdrop;
    let graphics = Rc::clone(&inner.graphics);
    let state = &inner.state;
    let hit_map = &mut inner.hit_map;
    hit_map.clear();

    let Some(surface) = &mut inner.surface else {
        return;
    };

    let _ = surface.render(&graphics, |p| {
        paint_popover(p, &palette, backdrop, state, hit_map);
    });
}

fn paint_popover(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    backdrop: BackdropKind,
    state: &TrayPopoverState,
    hit_map: &mut HitMap,
) {
    p.draw_window_shell(pal, backdrop, POPOVER_RADIUS_DIP);
    let content = p.bounds_dip.inset(14.0, 12.0);
    let (header, mut rest) = content.split_top(44.0, 8.0);

    p.draw_paneset_mark(header.x, header.y + 4.0, 20.0, pal.jade);
    let title_area = DipRect::new(header.x + 28.0, header.y, header.w - 118.0, 20.0);
    p.draw_text(
        "PaneSet",
        title_area,
        TextStyle::Brand,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );

    let sub_text = match &state.status {
        Some(st) => format!(
            "panesetd · PID {} · {} 屏 · {} 窗",
            st.pid, st.display_count, st.window_count
        ),
        None => "panesetd 未连接".into(),
    };
    let sub_area = DipRect::new(header.x + 28.0, header.y + 20.0, header.w - 28.0, 18.0);
    p.draw_text_tabular(
        &sub_text,
        sub_area,
        TextStyle::Caption,
        pal.ink_tertiary,
        TextAlign::Left,
        true,
    );

    let pill_w = 84.0;
    let pill = DipRect::new(header.right() - pill_w, header.y + 3.0, pill_w, 20.0);
    let connected = state.status.is_some();
    p.fill_rounded_rect(
        pill,
        10.0,
        if connected {
            pal.jade_soft
        } else {
            pal.crimson_soft
        },
    );
    p.stroke_rounded_rect(
        pill,
        10.0,
        p.one_px(),
        if connected {
            pal.jade_ring
        } else {
            pal.crimson_ring
        },
    );
    p.draw_text(
        if connected { "Watchdog ✓" } else { "离线" },
        pill,
        TextStyle::Caption,
        if connected { pal.jade } else { pal.crimson },
        TextAlign::Center,
        true,
    );

    if !state.hotkey_conflicts.is_empty() {
        let box_h = 22.0 + (state.hotkey_conflicts.len().min(4) as f32) * 18.0;
        let (conflict_box, next) = rest.split_top(box_h, 8.0);
        rest = next;
        p.fill_rounded_rect(conflict_box, 7.0, pal.amber_soft);
        p.stroke_rounded_rect(conflict_box, 7.0, p.one_px(), pal.amber_ring);
        let inner_box = conflict_box.inset(8.0, 5.0);
        let (c_hdr, mut c_rows) = inner_box.split_top(15.0, 2.0);
        p.draw_text(
            "部分全局快捷键冲突（可点击菜单触发）",
            c_hdr,
            TextStyle::Caption,
            pal.amber,
            TextAlign::Left,
            true,
        );
        for conflict in state.hotkey_conflicts.iter().take(4) {
            let (row, next_r) = c_rows.split_top(16.0, 2.0);
            c_rows = next_r;
            let line = format!("{} · {}", conflict.shortcut, conflict.action_label);
            p.draw_text_tabular(
                &line,
                row,
                TextStyle::Caption,
                pal.ink_primary,
                TextAlign::Left,
                true,
            );
        }
    }

    if let Some(notice) = &state.last_notice {
        let (n_box, next) = rest.split_top(30.0, 8.0);
        rest = next;
        let (bg, border, fg) = match notice.severity {
            NoticeSeverity::Info => (pal.jade_softer, pal.jade_ring, pal.jade),
            NoticeSeverity::Warning => (pal.amber_soft, pal.amber_ring, pal.amber),
            NoticeSeverity::Error => (pal.crimson_soft, pal.crimson_ring, pal.crimson),
        };
        p.fill_rounded_rect(n_box, 6.0, bg);
        p.stroke_rounded_rect(n_box, 6.0, p.one_px(), border);
        p.draw_text(
            &notice.text,
            n_box.inset(8.0, 0.0),
            TextStyle::Small,
            fg,
            TextAlign::Left,
            true,
        );
    }

    let (div1, next) = rest.split_top(1.0, 7.0);
    rest = next;
    p.fill_rect(div1, pal.divider);

    let actions = [
        (
            "唤起窗口总览 HUD",
            state.hotkeys.summon.display_label(),
            HitTarget::TraySummonHud,
        ),
        (
            "MRU 一键并排最近 2 窗",
            state.hotkeys.mru2.display_label(),
            HitTarget::TrayMru2,
        ),
        (
            "本屏全部窗口排布",
            state.hotkeys.screen_all.display_label(),
            HitTarget::TrayArrangeScreen,
        ),
        (
            "撤销最近一步",
            state.hotkeys.undo.display_label(),
            HitTarget::TrayUndoLatest,
        ),
    ];
    for (label, kbd, target) in actions {
        let (row, next) = rest.split_top(30.0, 2.0);
        rest = next;
        let hovered = state.hovered == Some(target);
        if hovered {
            p.fill_rounded_rect(row, 6.0, pal.elevated_hover);
        }
        p.draw_text(
            label,
            DipRect::new(row.x + 8.0, row.y, row.w - 118.0, row.h),
            TextStyle::BodyMedium,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );
        let kbd_w = p.measure_text_width(&kbd, TextStyle::MonoSmall, 110.0) + 12.0;
        let kbd_rect = DipRect::new(row.right() - kbd_w - 6.0, row.y + 5.0, kbd_w, 20.0);
        p.fill_rounded_rect(kbd_rect, 4.0, pal.kbd_bg);
        p.stroke_rounded_rect(kbd_rect, 4.0, p.one_px(), pal.kbd_border);
        p.draw_text_tabular(
            &kbd,
            kbd_rect,
            TextStyle::MonoSmall,
            pal.kbd_ink,
            TextAlign::Center,
            true,
        );
        hit_map.push(row, target);
    }

    let (div2, next) = rest.split_top(1.0, 7.0);
    rest = next;
    p.fill_rect(div2, pal.divider);

    let (snap_hdr, next) = rest.split_top(20.0, 6.0);
    rest = next;
    p.draw_text(
        "持久化快照栈 (SnapshotStack)",
        snap_hdr,
        TextStyle::SmallMedium,
        pal.ink_secondary,
        TextAlign::Left,
        true,
    );
    let depth_text = format!("{} 步", state.snapshots.len());
    p.draw_text_tabular(
        &depth_text,
        snap_hdr,
        TextStyle::Caption,
        pal.ink_tertiary,
        TextAlign::Right,
        true,
    );

    if state.snapshots.is_empty() {
        let (empty_row, next) = rest.split_top(34.0, 6.0);
        rest = next;
        p.fill_rounded_rect(empty_row, 6.0, pal.inset);
        p.draw_text(
            "尚无排布快照，排布后可一键回退",
            empty_row,
            TextStyle::Small,
            pal.ink_tertiary,
            TextAlign::Center,
            true,
        );
    } else {
        for (idx, snap) in state.snapshots.iter().take(4).enumerate() {
            let (row, next) = rest.split_top(36.0, 4.0);
            rest = next;
            let target = HitTarget::TrayRestoreSnapshot(idx);
            let hovered = state.hovered == Some(target);
            p.fill_rounded_rect(
                row,
                6.0,
                if hovered {
                    pal.elevated_hover
                } else {
                    pal.elevated
                },
            );
            p.stroke_rounded_rect(
                row,
                6.0,
                p.one_px(),
                if hovered { pal.jade_ring } else { pal.border },
            );
            let text_w = row.w - 58.0;
            p.draw_text(
                &snap.label,
                DipRect::new(row.x + 8.0, row.y + 3.0, text_w, 16.0),
                TextStyle::SmallMedium,
                pal.ink_primary,
                TextAlign::Left,
                true,
            );
            let meta = if idx == 0 {
                format!("#{} · {} 窗 · 最近", snap.id, snap.window_count)
            } else {
                format!(
                    "#{} · {} 窗 · 回退 {} 步",
                    snap.id,
                    snap.window_count,
                    idx + 1
                )
            };
            p.draw_text_tabular(
                &meta,
                DipRect::new(row.x + 8.0, row.y + 19.0, text_w, 14.0),
                TextStyle::Caption,
                pal.ink_tertiary,
                TextAlign::Left,
                true,
            );
            p.draw_text(
                "恢复",
                DipRect::new(row.right() - 44.0, row.y, 38.0, row.h),
                TextStyle::SmallMedium,
                pal.jade,
                TextAlign::Right,
                true,
            );
            hit_map.push(row, target);
        }
    }

    let (_spacer, footer) = rest.split_bottom(32.0, 0.0);
    let div3 = DipRect::new(footer.x, footer.y - 6.0, footer.w, 1.0);
    p.fill_rect(div3, pal.divider);

    let settings_btn = DipRect::new(footer.x, footer.y + 2.0, 156.0, 28.0);
    let settings_hovered = state.hovered == Some(HitTarget::TrayOpenSettings);
    p.fill_rounded_rect(
        settings_btn,
        6.0,
        if settings_hovered {
            pal.elevated_hover
        } else {
            pal.elevated
        },
    );
    p.stroke_rounded_rect(settings_btn, 6.0, p.one_px(), pal.border);
    p.draw_text(
        "偏好设置…  Ctrl+,",
        settings_btn,
        TextStyle::SmallMedium,
        pal.ink_primary,
        TextAlign::Center,
        true,
    );
    hit_map.push(settings_btn, HitTarget::TrayOpenSettings);

    let refresh_btn = DipRect::new(settings_btn.right() + 6.0, footer.y + 2.0, 52.0, 28.0);
    let refresh_hovered = state.hovered == Some(HitTarget::TrayRefresh);
    p.fill_rounded_rect(
        refresh_btn,
        6.0,
        if refresh_hovered {
            pal.elevated_hover
        } else {
            pal.elevated
        },
    );
    p.stroke_rounded_rect(refresh_btn, 6.0, p.one_px(), pal.border);
    p.draw_text(
        "刷新",
        refresh_btn,
        TextStyle::SmallMedium,
        pal.ink_secondary,
        TextAlign::Center,
        true,
    );
    hit_map.push(refresh_btn, HitTarget::TrayRefresh);

    let quit_btn = DipRect::new(footer.right() - 88.0, footer.y + 2.0, 88.0, 28.0);
    let quit_hovered = state.hovered == Some(HitTarget::TrayQuit);
    p.fill_rounded_rect(
        quit_btn,
        6.0,
        if quit_hovered {
            pal.crimson_soft
        } else {
            pal.elevated
        },
    );
    p.stroke_rounded_rect(
        quit_btn,
        6.0,
        p.one_px(),
        if quit_hovered {
            pal.crimson_ring
        } else {
            pal.border
        },
    );
    p.draw_text(
        "退出 PaneSet",
        quit_btn,
        TextStyle::SmallMedium,
        if quit_hovered {
            pal.crimson
        } else {
            pal.ink_primary
        },
        TextAlign::Center,
        true,
    );
    hit_map.push(quit_btn, HitTarget::TrayQuit);
}

unsafe extern "system" fn popover_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<PopoverInner>;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let cell = unsafe { &*ptr };

    match msg {
        WM_PAINT => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                render_popover(hwnd, &mut inner);
            }
            let _ = unsafe { windows::Win32::Graphics::Gdi::ValidateRect(Some(hwnd), None) };
            LRESULT(0)
        }
        WM_CLOSE => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                inner.visible = false;
                inner.state.hovered = None;
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                inner.surface = None;
                inner.graphics.trim();
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            let active = (wparam.0 & 0xFFFF) as u32;
            if active == WA_INACTIVE
                && let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
                && !inner.showing
            {
                inner.visible = false;
                inner.state.hovered = None;
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                inner.surface = None;
                inner.graphics.trim();
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            let ctrl_down = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
            if ctrl_down && vk == crate::settings::VK_OEM_COMMA_CODE as u16 {
                let host = if let Ok(mut inner) = cell.try_borrow_mut() {
                    inner.visible = false;
                    inner.state.hovered = None;
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    }
                    inner.surface = None;
                    inner.graphics.trim();
                    Some(inner.host_hwnd)
                } else {
                    None
                };
                if let Some(h) = host {
                    unsafe {
                        let _ = PostMessageW(
                            Some(h),
                            WM_APP_POPOVER_ACTION,
                            WPARAM(PopoverCommand::OpenSettings as usize),
                            LPARAM(0),
                        );
                    }
                }
                return LRESULT(0);
            }
            if vk == VK_ESCAPE.0
                && let Ok(mut inner) = cell.try_borrow_mut()
            {
                inner.visible = false;
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                inner.surface = None;
                inner.graphics.trim();
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x_px = (lparam.0 & 0xFFFF) as i16 as f32;
            let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            if let Ok(mut inner) = cell.try_borrow_mut() {
                let scale = DpiScale::from_dpi(inner.dpi);
                let target = inner
                    .hit_map
                    .hit_test(scale.to_dip(x_px), scale.to_dip(y_px));
                if target != inner.state.hovered {
                    inner.state.hovered = target;
                    render_popover(hwnd, &mut inner);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x_px = (lparam.0 & 0xFFFF) as i16 as f32;
            let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let action = if let Ok(mut inner) = cell.try_borrow_mut() {
                let scale = DpiScale::from_dpi(inner.dpi);
                let hit = inner
                    .hit_map
                    .hit_test(scale.to_dip(x_px), scale.to_dip(y_px));
                let host = inner.host_hwnd;
                match hit {
                    Some(HitTarget::TrayRefresh) => Some((host, PopoverCommand::Refresh as usize)),
                    Some(other) => {
                        inner.visible = false;
                        inner.state.hovered = None;
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_HIDE);
                        }
                        let cmd = match other {
                            HitTarget::TraySummonHud => PopoverCommand::SummonHud as usize,
                            HitTarget::TrayMru2 => PopoverCommand::Mru2 as usize,
                            HitTarget::TrayArrangeScreen => PopoverCommand::ArrangeScreen as usize,
                            HitTarget::TrayUndoLatest => PopoverCommand::UndoLatest as usize,
                            HitTarget::TrayOpenSettings => PopoverCommand::OpenSettings as usize,
                            HitTarget::TrayQuit => PopoverCommand::Quit as usize,
                            HitTarget::TrayRestoreSnapshot(idx) => {
                                PopoverCommand::RestoreSnapshotBase as usize + idx
                            }
                            _ => 0,
                        };
                        (cmd != 0).then_some((host, cmd))
                    }
                    None => None,
                }
            } else {
                None
            };
            if let Some((host, cmd)) = action {
                unsafe {
                    let _ = PostMessageW(Some(host), WM_APP_POPOVER_ACTION, WPARAM(cmd), LPARAM(0));
                }
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                inner.visible = false;
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn rect_center(r: RECT) -> POINT {
    POINT {
        x: (r.left + r.right) / 2,
        y: (r.top + r.bottom) / 2,
    }
}
