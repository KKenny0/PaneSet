use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::size_of;
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::{Duration, Instant};

use paneset_core::drag::{
    DragPlacementCommit, DragPlacementStateMachine, DragZoneView, ZoneTemplateCatalog,
};
use paneset_core::layout::zones;
use paneset_protocol::{DisplayId, Point, PreDragSnapshot, Rect, WindowId, ZoneTemplate};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO,
    MonitorFromPoint, MonitorFromWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::Ime::{ImmGetDefaultIMEWnd, ImmIsIME};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyboardLayout, HKL, VK_1, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU,
    VK_NUMPAD1, VK_PROCESSKEY, VK_RMENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZESTART, GA_ROOT, GUI_INMOVESIZE,
    GUITHREADINFO, GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GetAncestor, GetCursorPos,
    GetForegroundWindow, GetGUIThreadInfo, GetWindow, GetWindowLongPtrW, GetWindowPlacement,
    GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, HHOOK, HTCAPTION, IsIconic, IsWindow,
    IsWindowVisible, IsZoomed, KBDLLHOOKSTRUCT, KillTimer, LLKHF_EXTENDED, LLKHF_INJECTED,
    LLMHF_INJECTED, MSLLHOOKSTRUCT, OBJID_WINDOW, PostMessageW, SMTO_ABORTIFHUNG, SMTO_BLOCK,
    SendMessageTimeoutW, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WHEEL_DELTA, WINDOWPLACEMENT, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
    WM_IME_CONTROL, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEHWHEEL,
    WM_MOUSEWHEEL, WM_NCHITTEST, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
    WM_TIMER, WS_EX_TOOLWINDOW, WS_THICKFRAME,
};

use crate::d2d::{GraphicsContext, rect_to_protocol};
use crate::drag_overlay::{DragOverlay, DragOverlayFrame, TemplateShortcuts};
use crate::hotkeys::logical_primary_button_down;
use crate::layout_box::{DpiScale, compute_drag_toolbar};
use crate::settings::DragModifier;
use crate::theme::ThemeMode;

#[cfg(feature = "panels-preview")]
mod origin;
#[cfg(feature = "panels-preview")]
mod release;
#[cfg(feature = "panels-preview")]
pub use release::DropBlock;
#[cfg(feature = "panels-preview")]
use release::{ReleaseWait, window_owner};
#[cfg(all(test, feature = "panels-preview"))]
mod preview_tests;

pub const WM_APP_DRAG_START: u32 = 0x8000 + 0x56;
pub const WM_APP_DRAG_END: u32 = 0x8000 + 0x57;
pub const TIMER_DRAG_TICK: usize = 72;

static DRAG_HOST_HWND: AtomicIsize = AtomicIsize::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateAction {
    Pass,
    Consume,
    Select(ZoneTemplate),
}

#[derive(Default)]
pub struct DragTemplateInput {
    captured: u16,
    passed: u16,
    wheel: i32,
}

impl DragTemplateInput {
    pub fn matches_modifier(
        expected: DragModifier,
        ctrl: bool,
        alt: bool,
        shift: bool,
        win: bool,
        right_alt: bool,
    ) -> bool {
        !(ctrl && right_alt) && expected.matches_exact(ctrl, alt, shift, win)
    }

    pub fn shortcuts(modifier: DragModifier, ime_active: bool) -> TemplateShortcuts {
        if ime_active {
            TemplateShortcuts::Hover
        } else if modifier.contains(DragModifier::Win) {
            TemplateShortcuts::Wheel
        } else {
            TemplateShortcuts::DigitsAndWheel
        }
    }

    pub fn key(
        &mut self,
        kb: &KBDLLHOOKSTRUCT,
        down: bool,
        was_down: bool,
        shortcuts: TemplateShortcuts,
    ) -> TemplateAction {
        if kb.flags.contains(LLKHF_INJECTED) {
            return TemplateAction::Pass;
        }
        let Some((index, bit)) = digit(kb.vkCode).or_else(|| {
            // 更改 Shift 或 NumLock 后，同一小键盘键的松开可能变为导航键。
            if kb.flags.contains(LLKHF_EXTENDED) {
                return None;
            }
            let offset = match kb.scanCode {
                0x4f..=0x51 => kb.scanCode - 0x4f,
                0x4b..=0x4d => kb.scanCode - 0x4b + 3,
                _ => return None,
            };
            digit(VK_NUMPAD1.0 as u32 + offset)
                .filter(|(_, bit)| (self.captured | self.passed) & bit != 0)
        }) else {
            return TemplateAction::Pass;
        };
        let owned = self.captured & bit != 0;
        if !down {
            self.passed &= !bit;
            self.captured &= !bit;
            return if owned {
                TemplateAction::Consume
            } else {
                TemplateAction::Pass
            };
        }
        if owned {
            return TemplateAction::Consume;
        }
        if was_down || self.passed & bit != 0 || shortcuts != TemplateShortcuts::DigitsAndWheel {
            self.passed |= bit;
            return TemplateAction::Pass;
        }
        self.captured |= bit;
        self.wheel = 0;
        TemplateAction::Select(ZoneTemplateCatalog::ORDER[index])
    }

    pub fn scroll(
        &mut self,
        delta: i32,
        current: ZoneTemplate,
        shortcuts: TemplateShortcuts,
    ) -> TemplateAction {
        if shortcuts == TemplateShortcuts::Hover || delta == 0 {
            self.wheel = 0;
            return TemplateAction::Pass;
        }
        if self.wheel.signum() != delta.signum() {
            self.wheel = 0;
        }
        self.wheel = self.wheel.saturating_add(delta);
        let steps = self.wheel / WHEEL_DELTA as i32;
        self.wheel %= WHEEL_DELTA as i32;
        if steps == 0 {
            return TemplateAction::Consume;
        }
        TemplateAction::Select(ZoneTemplateCatalog::step(current, steps))
    }
}

fn digit(vk: u32) -> Option<(usize, u16)> {
    let count = ZoneTemplateCatalog::ORDER.len();
    for (offset, first) in [(0, VK_1), (count, VK_NUMPAD1)] {
        let index = vk.wrapping_sub(first.0 as u32) as usize;
        if index < count {
            return Some((index, 1 << (index + offset)));
        }
    }
    None
}

#[derive(Clone, Copy)]
struct HookTarget {
    hwnd: HWND,
    overlay: HWND,
    work_area: Rect,
    modifier: DragModifier,
    template: ZoneTemplate,
    shortcuts: TemplateShortcuts,
    focus: HWND,
    layout: HKL,
}

impl HookTarget {
    fn accepts(self, pt: POINT) -> bool {
        self.work_area.contains(Point::new(pt.x, pt.y))
            && unsafe {
                IsWindowVisible(self.overlay).as_bool() && GetForegroundWindow() == self.hwnd
            }
            && is_modifier_held(self.modifier)
    }

    fn shortcuts_at(self, pt: POINT) -> TemplateShortcuts {
        if self.accepts(pt)
            && logical_primary_button_down()
            && moving_focus(self.hwnd) == Some(self.focus)
            && keyboard_layout(self.hwnd) == self.layout
        {
            self.shortcuts
        } else {
            TemplateShortcuts::Hover
        }
    }
}

#[derive(Default)]
struct HookState {
    target: Option<HookTarget>,
    pending: Option<ZoneTemplate>,
    #[cfg(feature = "panels-preview")]
    shown: Option<DragDestination>,
    release: Option<(Point, Instant)>,
    cancelled: bool,
    input: DragTemplateInput,
}

impl HookState {
    fn suspend(&mut self) {
        self.target = None;
        self.pending = None;
        #[cfg(feature = "panels-preview")]
        {
            self.shown = None;
        }
        self.input.wheel = 0;
    }

    fn cancel(&mut self) {
        self.cancelled = true;
        self.suspend();
        wake_drag();
    }

    fn route(&mut self, action: TemplateAction) -> bool {
        if let TemplateAction::Select(template) = action {
            self.pending = Some(template);
            #[cfg(feature = "panels-preview")]
            {
                self.shown = None;
            }
            wake_drag();
        }
        action != TemplateAction::Pass
    }
}

// WH_KEYBOARD_LL 和 WH_MOUSE_LL 在安装钩子的消息线程回调。
thread_local! {
    static HOOKS: RefCell<HookState> = RefCell::default();
}

fn wake_drag() {
    let host = DRAG_HOST_HWND.load(Ordering::Acquire);
    if host != 0 {
        unsafe {
            let _ = PostMessageW(
                Some(HWND(host as *mut c_void)),
                WM_TIMER,
                WPARAM(TIMER_DRAG_TICK),
                LPARAM(0),
            );
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DragDestination {
    Zone(DragPlacementCommit),
    #[cfg(feature = "panels-preview")]
    Replace(crate::replacement::Target),
}

#[cfg(feature = "panels-preview")]
impl DragDestination {
    fn preview(
        frame: &DragOverlayFrame,
        replacement: Option<crate::replacement::Target>,
    ) -> Option<Self> {
        if let Some(target) = replacement {
            return Some(Self::Replace(target));
        }
        let zone_index = frame.hit_zone?;
        Some(Self::Zone(DragPlacementCommit {
            template: frame.active_template,
            zone_index,
            zone: *frame.view.zones.get(zone_index)?,
            work_area: frame.work_area,
        }))
    }
}

#[derive(Debug, Clone)]
pub enum DragOutcome {
    Submit(DragDropRequest),
    #[cfg(feature = "panels-preview")]
    Blocked {
        reason: DropBlock,
        work_area: Rect,
        dpi: u32,
    },
}

#[derive(Debug, Clone)]
pub struct DragDropRequest {
    pub window_id: WindowId,
    pub display_id: DisplayId,
    pub destination: DragDestination,
    pub pre_drag: Option<PreDragSnapshot>,
    pub gap_px: i32,
    pub work_area: Rect,
    pub dpi: u32,
    pub window_title: String,
}

/// Wires `paneset_core::DragPlacementStateMachine` to Win32 `EVENT_SYSTEM_MOVESIZESTART/END`
/// and low-level hooks active strictly during a drag loop (0 idle timer wakeups).
pub struct DragMonitor {
    host_hwnd: HWND,
    event_hook: HWINEVENTHOOK,
    keyboard_hook: Option<HHOOK>,
    mouse_hook: Option<HHOOK>,
    machine: DragPlacementStateMachine,
    overlay: DragOverlay,
    enabled: bool,
    modifier: DragModifier,
    gap_px: i32,
    session_hwnd: Option<HWND>,
    session_pre_drag: Option<PreDragSnapshot>,
    session_title: String,
    #[cfg(feature = "panels-preview")]
    wait: ReleaseWait,
    #[cfg(feature = "panels-preview")]
    owner: (u32, u32),
    #[cfg(feature = "panels-preview")]
    replacements: Option<crate::replacement::Choices>,
    view: DragZoneView,
    current_dpi: u32,
    monitor: HMONITOR,
    source_dpi: u32,
}

impl DragMonitor {
    pub fn create(
        host_hwnd: HWND,
        graphics: Rc<GraphicsContext>,
        theme: ThemeMode,
        enabled: bool,
        modifier: DragModifier,
        gap_px: i32,
    ) -> windows::core::Result<Self> {
        let overlay = DragOverlay::create(host_hwnd, graphics, theme)?;
        DRAG_HOST_HWND.store(host_hwnd.0 as isize, Ordering::Release);
        #[cfg(feature = "panels-preview")]
        origin::enable(enabled);
        let event_hook = unsafe {
            SetWinEventHook(
                #[cfg(feature = "panels-preview")]
                windows::Win32::UI::WindowsAndMessaging::EVENT_SYSTEM_CAPTURESTART,
                #[cfg(not(feature = "panels-preview"))]
                EVENT_SYSTEM_MOVESIZESTART,
                EVENT_SYSTEM_MOVESIZEEND,
                None,
                Some(drag_win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        if event_hook.0.is_null() {
            tracing::warn!("SetWinEventHook(MOVESIZE) failed; drag placement blueprint inactive");
        }
        Ok(Self {
            host_hwnd,
            event_hook,
            keyboard_hook: None,
            mouse_hook: None,
            machine: DragPlacementStateMachine::new(),
            overlay,
            enabled,
            modifier,
            gap_px,
            session_hwnd: None,
            session_pre_drag: None,
            session_title: String::new(),
            #[cfg(feature = "panels-preview")]
            wait: ReleaseWait::default(),
            #[cfg(feature = "panels-preview")]
            owner: (0, 0),
            #[cfg(feature = "panels-preview")]
            replacements: None,
            view: DragZoneView {
                work_area: Rect::default(),
                zones: Vec::new(),
                toolbar: Default::default(),
            },
            current_dpi: 96,
            monitor: HMONITOR::default(),
            source_dpi: 0,
        })
    }

    pub fn overlay(&self) -> &DragOverlay {
        &self.overlay
    }

    pub fn set_theme(&mut self, theme: ThemeMode) {
        self.overlay.set_theme(theme);
    }

    pub fn update_config(&mut self, enabled: bool, modifier: DragModifier, gap_px: i32) {
        if (self.enabled, self.modifier, self.gap_px) != (enabled, modifier, gap_px) {
            self.finish();
        }
        #[cfg(feature = "panels-preview")]
        if self.enabled != enabled {
            origin::enable(enabled);
        }
        self.enabled = enabled;
        self.modifier = modifier;
        self.gap_px = gap_px;
    }

    pub fn has_session(&self) -> bool {
        self.session_hwnd.is_some()
    }

    pub fn on_move_size_start(&mut self, hwnd: HWND) {
        if !self.enabled
            || hwnd.0.is_null()
            || !logical_primary_button_down()
            || !is_eligible_drag_window(hwnd)
            || moving_focus(hwnd).is_none()
            || !on_caption(hwnd)
        {
            return;
        }
        if self.session_hwnd == Some(hwnd) {
            return;
        }
        if self.session_hwnd.is_some() {
            self.finish();
        }
        let Some(bounds) = window_visible_bounds(hwnd) else {
            return;
        };
        let title = read_window_title(hwnd);
        if title.trim().is_empty() {
            return;
        }
        let maximized = unsafe { IsZoomed(hwnd).as_bool() };
        #[cfg(feature = "panels-preview")]
        {
            self.owner = window_owner(hwnd);
            if self.owner.0 == 0 || self.owner.1 == 0 {
                return;
            }
        }
        self.session_hwnd = Some(hwnd);
        self.source_dpi = unsafe { GetDpiForWindow(hwnd) };
        #[cfg(feature = "panels-preview")]
        let origin =
            origin::take(hwnd, self.owner).unwrap_or_else(|| snapshot_at(hwnd, bounds, maximized));
        #[cfg(not(feature = "panels-preview"))]
        let origin = snapshot_at(hwnd, bounds, maximized);
        self.session_pre_drag = Some(origin);
        self.session_title = title;
        HOOKS.with_borrow_mut(|h| {
            h.cancelled = false;
            h.input.passed = 0;
        });
        self.machine.start(true, maximized, bounds);
        self.install_ll_hooks();
        if self.keyboard_hook.is_none()
            || self.mouse_hook.is_none()
            || unsafe { SetTimer(Some(self.host_hwnd), TIMER_DRAG_TICK, 16, None) } == 0
        {
            self.finish();
        }
    }

    #[cfg(feature = "panels-preview")]
    pub(crate) fn set_group(
        &mut self,
        group: paneset_protocol::LiveGroupInfo,
        client: &crate::ipc_client::IpcClient,
    ) {
        let Some(hwnd) = self.session_hwnd else {
            return;
        };
        let source = WindowId(hwnd.0 as usize as u64);
        if group.member_ids.contains(&source) {
            return;
        }
        let Some(choices) = client
            .list_windows(None, false)
            .ok()
            .and_then(|windows| crate::replacement::Choices::bind(group, source, windows.iter()))
        else {
            self.cancel_session();
            return;
        };
        self.replacements = Some(choices);
    }

    #[cfg(feature = "panels-preview")]
    pub(crate) fn cancel_session(&mut self) {
        if self.has_session() {
            self.finish();
        }
    }

    pub fn on_tick(&mut self) -> Option<DragOutcome> {
        let Some(hwnd) = self.session_hwnd else {
            self.release_idle_hooks(false);
            return None;
        };
        if HOOKS.with_borrow(|h| h.cancelled || (h.target.is_some() && !self.overlay.is_visible()))
        {
            self.finish();
            return None;
        }
        let primary_down = logical_primary_button_down();
        let focus = moving_focus(hwnd);
        let release = HOOKS.with_borrow(|h| h.release);
        #[cfg(feature = "panels-preview")]
        if self.overlay.is_visible()
            && (self.wait.started.is_some()
                || release.is_some()
                || !primary_down
                || focus.is_none())
        {
            return self.settle(hwnd, false);
        }
        if !is_eligible_drag_window(hwnd) {
            #[cfg(feature = "panels-preview")]
            if self.overlay.is_visible() {
                return Some(self.blocked(DropBlock::Window));
            }
            self.finish();
            return None;
        }
        if let Some((_, time)) = release {
            if time.elapsed() > Duration::from_secs(1) {
                self.finish();
            }
            return None;
        }
        let (Some(bounds), Some(focus), true) = (window_visible_bounds(hwnd), focus, primary_down)
        else {
            self.finish();
            return None;
        };
        self.update_overlay(hwnd, bounds, focus);
        None
    }

    fn update_overlay(&mut self, hwnd: HWND, bounds: Rect, focus: HWND) {
        let source_dpi = unsafe { GetDpiForWindow(hwnd) };
        if source_dpi != 0 && source_dpi != self.source_dpi {
            self.machine
                .rebase_for_dpi_change(bounds, self.source_dpi, source_dpi);
            self.source_dpi = source_dpi;
        }
        let mut pt = POINT::default();
        if unsafe { GetCursorPos(&mut pt) }.is_err() {
            self.hide();
            return;
        }
        let pointer = Point::new(pt.x, pt.y);
        let Some((monitor, work_area, dpi)) = monitor_work_and_dpi(pt) else {
            self.hide();
            return;
        };
        let requested = HOOKS.with_borrow_mut(|h| h.pending.take());
        if self.monitor != monitor || self.current_dpi != dpi || work_area != self.view.work_area {
            self.hide();
            self.monitor = monitor;
            self.current_dpi = dpi;
            self.view = DragZoneView {
                work_area,
                zones: zones(work_area, self.machine.active_template(), self.gap_px)
                    .unwrap_or_default(),
                toolbar: compute_drag_toolbar(work_area, DpiScale::from_dpi(dpi)),
            };
        }

        self.machine.sample(
            is_modifier_held(self.modifier),
            true,
            pointer,
            bounds,
            &self.view,
        );
        if !self.machine.session_engaged() {
            self.hide();
            return;
        }

        let layout = keyboard_layout(hwnd);
        let shortcuts = if cfg!(feature = "paper-ui") {
            DragTemplateInput::shortcuts(self.modifier, ime_active(focus, layout))
        } else {
            TemplateShortcuts::Hover
        };
        #[cfg(feature = "panels-preview")]
        if !HOOKS.with_borrow(HookState::can_present) {
            return;
        }
        self.machine
            .update_template(requested, pointer, &mut self.view, self.gap_px);
        let template = self.machine.active_template();
        #[cfg(feature = "panels-preview")]
        let replacement = {
            if requested.is_some()
                || self
                    .view
                    .toolbar
                    .slots
                    .iter()
                    .any(|s| s.rect.contains(pointer))
            {
                self.replacements = None;
            }
            self.replacement_at(pointer)
        };
        let frame = DragOverlayFrame {
            work_area,
            dpi,
            view: self.view.clone(),
            active_template: template,
            hit_zone: self.machine.hit_zone_index(),
            source_title: self.session_title.clone(),
            modifier_label: self.modifier.label().into(),
        };
        #[cfg(feature = "panels-preview")]
        let preview = DragDestination::preview(&frame, replacement);
        self.overlay.show_drag(
            frame,
            shortcuts,
            #[cfg(feature = "panels-preview")]
            replacement
                .zip(self.replacements.as_ref())
                .map(
                    |(target, choices)| crate::drag_overlay::ReplacementPreview {
                        members: choices.group.member_bounds.clone(),
                        index: target.index,
                    },
                ),
        );
        if !self.overlay.is_visible() {
            self.hide();
            return;
        }
        HOOKS.with_borrow_mut(|h| {
            #[cfg(feature = "panels-preview")]
            if !h.publish_preview(preview) {
                return;
            }
            #[cfg(not(feature = "panels-preview"))]
            if h.cancelled || h.release.is_some() {
                return;
            }
            if h.target.is_none_or(|t| {
                t.shortcuts != shortcuts || t.template != template && requested.is_none()
            }) {
                h.input.wheel = 0;
            }
            h.target = Some(HookTarget {
                hwnd,
                overlay: self.overlay.hwnd(),
                work_area,
                modifier: self.modifier,
                template,
                shortcuts,
                focus,
                layout,
            });
        });
    }

    pub fn on_move_size_end(&mut self, hwnd: HWND) -> Option<DragOutcome> {
        let session_hwnd = self.session_hwnd?;
        if !hwnd.0.is_null() && hwnd != session_hwnd {
            return None;
        }
        if hwnd.0.is_null() {
            self.finish();
            return None;
        }
        #[cfg(feature = "panels-preview")]
        {
            self.settle(hwnd, true)
        }
        #[cfg(not(feature = "panels-preview"))]
        {
            let request = self.drop_request(hwnd).map(DragOutcome::Submit);
            self.finish();
            request
        }
    }

    #[cfg(feature = "panels-preview")]
    fn replacement_at(&self, pointer: Point) -> Option<crate::replacement::Target> {
        if self.view.toolbar.bounds.contains(pointer) {
            return None;
        }
        self.replacements.as_ref()?.at(
            DisplayId(self.monitor.0 as usize as u64),
            self.view.work_area,
            pointer,
        )
    }

    #[cfg(not(feature = "panels-preview"))]
    fn drop_request(&mut self, hwnd: HWND) -> Option<DragDropRequest> {
        let (release, cancelled) = HOOKS.with_borrow(|h| (h.release, h.cancelled));
        let (pointer, _) = release?;
        if cancelled
            || hwnd.0.is_null()
            || !self.overlay.is_visible()
            || !is_eligible_drag_window(hwnd)
        {
            return None;
        }
        let (monitor, work_area, dpi) = monitor_work_and_dpi(POINT {
            x: pointer.x,
            y: pointer.y,
        })?;
        if monitor != self.monitor || work_area != self.view.work_area || dpi != self.current_dpi {
            return None;
        }
        let display = DisplayId(monitor.0 as usize as u64);
        let primary_down = logical_primary_button_down();
        let destination = {
            let pending = HOOKS.with_borrow(|h| h.pending);
            self.machine
                .update_template(pending, pointer, &mut self.view, self.gap_px);
            DragDestination::Zone(self.machine.should_commit(&self.view, true, primary_down)?)
        };
        Some(self.request(hwnd, display, destination))
    }

    #[cfg(feature = "panels-preview")]
    fn drop_request(&mut self, hwnd: HWND) -> Result<DragDropRequest, DropBlock> {
        let (pointer, _) = HOOKS
            .with_borrow(|h| h.release)
            .ok_or(DropBlock::Unconfirmed)?;
        let (monitor, work_area, dpi) = monitor_work_and_dpi(POINT {
            x: pointer.x,
            y: pointer.y,
        })
        .ok_or(DropBlock::Display)?;
        if monitor != self.monitor || work_area != self.view.work_area || dpi != self.current_dpi {
            return Err(DropBlock::Display);
        }
        let destination = HOOKS.with_borrow(|h| {
            h.confirmed_drop(
                &self.machine,
                &self.view,
                self.replacement_at(pointer),
                logical_primary_button_down(),
            )
        })?;
        Ok(self.request(hwnd, DisplayId(monitor.0 as usize as u64), destination))
    }

    fn request(
        &mut self,
        hwnd: HWND,
        display: DisplayId,
        destination: DragDestination,
    ) -> DragDropRequest {
        DragDropRequest {
            window_id: WindowId(hwnd.0 as usize as u64),
            display_id: display,
            destination,
            pre_drag: self.session_pre_drag.take(),
            gap_px: self.gap_px,
            work_area: self.view.work_area,
            dpi: self.current_dpi,
            window_title: std::mem::take(&mut self.session_title),
        }
    }

    fn hide(&mut self) {
        self.machine.suspend();
        HOOKS.with_borrow_mut(HookState::suspend);
        self.overlay.hide();
    }

    fn finish(&mut self) {
        self.stop_timer();
        self.hide();
        HOOKS.with_borrow_mut(|h| {
            h.release = None;
            h.cancelled = false;
            h.input.passed = 0;
        });
        self.release_idle_hooks(false);
        self.machine.end();
        self.session_hwnd = None;
        self.session_title.clear();
        #[cfg(feature = "panels-preview")]
        {
            self.replacements = None;
            self.wait = ReleaseWait::default();
        }
        self.session_pre_drag = None;
        self.monitor = HMONITOR::default();
    }

    fn install_ll_hooks(&mut self) {
        let hmod = unsafe { GetModuleHandleW(None).ok() }.map(Into::into);
        if self.keyboard_hook.is_none() {
            match unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), hmod, 0) } {
                Ok(h) => self.keyboard_hook = Some(h),
                Err(err) => tracing::warn!("WH_KEYBOARD_LL hook failed: {err}"),
            }
        }
        match unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(ll_mouse_proc), hmod, 0) } {
            Ok(h) => self.mouse_hook = Some(h),
            Err(err) => tracing::warn!("WH_MOUSE_LL hook failed: {err}"),
        }
    }

    fn release_idle_hooks(&mut self, shutdown: bool) {
        if (shutdown || HOOKS.with_borrow(|h| h.input.captured == 0))
            && let Some(h) = self.keyboard_hook.take()
        {
            unsafe {
                let _ = UnhookWindowsHookEx(h);
            }
        }
        if let Some(h) = self.mouse_hook.take() {
            unsafe {
                let _ = UnhookWindowsHookEx(h);
            }
        }
    }

    fn stop_timer(&self) {
        unsafe {
            let _ = KillTimer(Some(self.host_hwnd), TIMER_DRAG_TICK);
        }
    }
}

impl Drop for DragMonitor {
    fn drop(&mut self) {
        self.stop_timer();
        self.release_idle_hooks(true);
        HOOKS.set(HookState::default());
        #[cfg(feature = "panels-preview")]
        origin::enable(false);
        self.overlay.hide();
        DRAG_HOST_HWND.store(0, Ordering::Release);
        if !self.event_hook.0.is_null() {
            unsafe {
                let _ = UnhookWinEvent(self.event_hook);
            }
        }
    }
}

fn key_down(vk: i32) -> bool {
    unsafe { GetAsyncKeyState(vk) < 0 }
}

fn is_modifier_held(expected: DragModifier) -> bool {
    let ctrl = key_down(VK_CONTROL.0 as i32);
    let alt = key_down(VK_MENU.0 as i32);
    let shift = key_down(VK_SHIFT.0 as i32);
    let win = key_down(VK_LWIN.0 as i32) || key_down(VK_RWIN.0 as i32);
    DragTemplateInput::matches_modifier(
        expected,
        ctrl,
        alt,
        shift,
        win,
        key_down(VK_RMENU.0 as i32),
    )
}

fn moving_focus(hwnd: HWND) -> Option<HWND> {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetGUIThreadInfo(0, &mut info).ok()? };
    (info.flags.contains(GUI_INMOVESIZE) && info.hwndMoveSize == hwnd && info.hwndActive == hwnd)
        .then_some(info.hwndFocus)
}

fn query_window(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<usize> {
    let mut result = 0;
    let sent = unsafe {
        SendMessageTimeoutW(
            hwnd,
            message,
            wparam,
            lparam,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            10,
            Some(&mut result),
        )
    };
    (sent.0 != 0).then_some(result)
}

fn on_caption(hwnd: HWND) -> bool {
    let mut pt = POINT::default();
    if unsafe { GetCursorPos(&mut pt) }.is_err() {
        return false;
    }
    let coords = ((pt.y as u16 as u32) << 16) | pt.x as u16 as u32;
    query_window(hwnd, WM_NCHITTEST, WPARAM(0), LPARAM(coords as isize)) == Some(HTCAPTION as usize)
}

fn keyboard_layout(hwnd: HWND) -> HKL {
    unsafe { GetKeyboardLayout(GetWindowThreadProcessId(hwnd, None)) }
}

fn ime_active(focus: HWND, layout: HKL) -> bool {
    if layout.0.is_null() || key_down(VK_PROCESSKEY.0 as i32) {
        return true;
    }
    // TSF 输入法的键盘布局也可能是普通的中、日、韩语言标识。
    let language = layout.0 as usize & 0x3ff;
    if !matches!(language, 0x04 | 0x11 | 0x12) && !unsafe { ImmIsIME(layout).as_bool() } {
        return false;
    }
    if focus.0.is_null() {
        return true;
    }
    let ime = unsafe { ImmGetDefaultIMEWnd(focus) };
    const IMC_GETOPENSTATUS: usize = 5;
    ime.0.is_null()
        || query_window(ime, WM_IME_CONTROL, WPARAM(IMC_GETOPENSTATUS), LPARAM(0)) != Some(0)
}

fn is_eligible_drag_window(hwnd: HWND) -> bool {
    if !unsafe {
        IsWindow(Some(hwnd)).as_bool()
            && IsWindowVisible(hwnd).as_bool()
            && !IsIconic(hwnd).as_bool()
            && GetAncestor(hwnd, GA_ROOT) == hwnd
    } {
        return false;
    }
    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 || pid == std::process::id() {
        return false;
    }
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32;
    let ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    if (style & WS_THICKFRAME.0) == 0
        || (ex_style & WS_EX_TOOLWINDOW.0) != 0
        || unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok()
    {
        return false;
    }
    let mut cloaked = 0u32;
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast(),
            size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked == 0
    }
}

fn window_visible_bounds(hwnd: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut rect as *mut RECT).cast::<c_void>(),
            size_of::<RECT>() as u32,
        )
    };
    if hr.is_ok() {
        return Some(rect_to_protocol(rect));
    }
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok() {
        Some(rect_to_protocol(rect))
    } else {
        None
    }
}

fn snapshot_at(hwnd: HWND, bounds: Rect, maximized: bool) -> PreDragSnapshot {
    let start_mon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    PreDragSnapshot {
        bounds,
        normal_bounds: window_normal_bounds(hwnd),
        display_id: DisplayId(start_mon.0 as usize as u64),
        maximized,
    }
}

fn window_normal_bounds(hwnd: HWND) -> Option<Rect> {
    let mut wp = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    if unsafe { GetWindowPlacement(hwnd, &mut wp) }.is_ok() {
        Some(rect_to_protocol(wp.rcNormalPosition))
    } else {
        None
    }
}

fn read_window_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if len > 0 {
        String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())])
    } else {
        String::new()
    }
}

fn monitor_work_and_dpi(pt: POINT) -> Option<(HMONITOR, Rect, u32)> {
    let hmon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONULL) };
    if hmon.0.is_null() {
        return None;
    }
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !unsafe { GetMonitorInfoW(hmon, &mut mi).as_bool() } {
        return None;
    }
    let work = rect_to_protocol(mi.rcWork);
    if !work.contains(Point::new(pt.x, pt.y)) {
        return None;
    }
    let mut dpi_x: u32 = 96;
    let mut dpi_y: u32 = 96;
    let dpi = if unsafe { GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }
        .is_ok()
        && dpi_x > 0
    {
        dpi_x
    } else {
        96
    };
    Some((hmon, work, dpi))
}

unsafe extern "system" fn drag_win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if id_child != 0 || hwnd.0.is_null() {
        return;
    }
    #[cfg(feature = "panels-preview")]
    if event < EVENT_SYSTEM_MOVESIZESTART {
        origin::observe(event, hwnd, _time);
        return;
    }
    if id_object != OBJID_WINDOW.0 {
        return;
    }
    #[cfg(feature = "panels-preview")]
    origin::observe(event, hwnd, _time);
    let host_raw = DRAG_HOST_HWND.load(Ordering::Acquire);
    if host_raw == 0 {
        return;
    }
    let host = HWND(host_raw as *mut c_void);
    let msg = match event {
        EVENT_SYSTEM_MOVESIZESTART => WM_APP_DRAG_START,
        EVENT_SYSTEM_MOVESIZEEND => WM_APP_DRAG_END,
        _ => return,
    };
    unsafe {
        let _ = PostMessageW(Some(host), msg, WPARAM(hwnd.0 as usize), LPARAM(0));
    }
}

unsafe extern "system" fn ll_keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let msg = wparam.0 as u32;
    let down = matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN);
    if code >= 0 && (down || matches!(msg, WM_KEYUP | WM_SYSKEYUP)) {
        let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if !kb.flags.contains(LLKHF_INJECTED) && route_keyboard(kb, down) {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn route_keyboard(kb: &KBDLLHOOKSTRUCT, down: bool) -> bool {
    let vk = kb.vkCode;
    if down && vk == VK_ESCAPE.0 as u32 {
        HOOKS.with_borrow_mut(HookState::cancel);
        return false;
    }
    if down && vk == VK_PROCESSKEY.0 as u32 {
        HOOKS.with_borrow_mut(HookState::suspend);
        return false;
    }
    if digit(vk).is_none() && !matches!(kb.scanCode, 0x4b..=0x4d | 0x4f..=0x51) {
        return false;
    }
    let mut pt = POINT::default();
    let shortcuts = HOOKS
        .with_borrow(|h| h.target)
        .filter(|_| down && unsafe { GetCursorPos(&mut pt) }.is_ok())
        .map_or(TemplateShortcuts::Hover, |t| t.shortcuts_at(pt));
    let was_down = down && key_down(vk as i32);
    HOOKS.with_borrow_mut(|h| {
        let action = h.input.key(kb, down, was_down, shortcuts);
        if !down && action == TemplateAction::Consume && h.input.captured == 0 {
            wake_drag();
        }
        h.route(action)
    })
}

unsafe extern "system" fn ll_mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let msg = wparam.0 as u32;
    if code >= 0
        && matches!(
            msg,
            WM_LBUTTONDOWN
                | WM_LBUTTONUP
                | WM_RBUTTONDOWN
                | WM_RBUTTONUP
                | WM_MOUSEWHEEL
                | WM_MOUSEHWHEEL
        )
    {
        let mouse = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        if mouse.flags & LLMHF_INJECTED == 0 && route_mouse(msg, mouse) {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn route_mouse(msg: u32, mouse: &MSLLHOOKSTRUCT) -> bool {
    let target = HOOKS.with_borrow(|h| h.target);
    if matches!(msg, WM_MOUSEWHEEL | WM_MOUSEHWHEEL) {
        let Some(target) = target else { return false };
        let shortcuts = target.shortcuts_at(mouse.pt);
        let delta = (mouse.mouseData >> 16) as i16 as i32;
        let delta = if msg == WM_MOUSEWHEEL { -delta } else { delta };
        return HOOKS.with_borrow_mut(|h| {
            let current = h.pending.unwrap_or(target.template);
            let action = h.input.scroll(delta, current, shortcuts);
            h.route(action)
        });
    }
    // 此处的消息已经按主次键映射，只有 GetAsyncKeyState 需要查物理键。
    let release = msg == WM_LBUTTONUP
        && target.is_some_and(|t| {
            #[cfg(feature = "panels-preview")]
            {
                is_modifier_held(t.modifier) && unsafe { IsWindowVisible(t.overlay).as_bool() }
            }
            #[cfg(not(feature = "panels-preview"))]
            t.accepts(mouse.pt)
        });
    HOOKS.with_borrow_mut(|h| {
        if release {
            h.release = Some((Point::new(mouse.pt.x, mouse.pt.y), Instant::now()));
            h.target = None;
        } else {
            h.cancel();
        }
    });
    false
}
