use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};

use paneset_core::{SyncScrollStrategy, sync_scroll_strategy_for};
use paneset_protocol::{LiveGroupInfo, WindowId, WindowInfo};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_MENU};
use windows::Win32::UI::WindowsAndMessaging::{
    CWP_SKIPDISABLED, CWP_SKIPINVISIBLE, CWP_SKIPTRANSPARENT, CallNextHookEx,
    ChildWindowFromPointEx, GA_ROOT, GetAncestor, GetClientRect, HHOOK, IsIconic, IsWindow,
    IsWindowVisible, KillTimer, LLMHF_INJECTED, MSLLHOOKSTRUCT, PostMessageW, SetTimer,
    SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL, WM_MOUSEHWHEEL, WM_MOUSEWHEEL,
    WindowFromPoint,
};

pub const WM_APP_SYNC_SCROLL: u32 = 0x8000 + 0x5A;
pub const TIMER_SYNC_SCROLL_FLUSH: usize = 75;

const MAX_SYNC_MEMBERS: usize = 8;

static SYNC_HOST_HWND: AtomicIsize = AtomicIsize::new(0);
static SYNC_MEMBER_COUNT: AtomicUsize = AtomicUsize::new(0);
static SYNC_MEMBERS: [AtomicIsize; MAX_SYNC_MEMBERS] = [
    AtomicIsize::new(0),
    AtomicIsize::new(0),
    AtomicIsize::new(0),
    AtomicIsize::new(0),
    AtomicIsize::new(0),
    AtomicIsize::new(0),
    AtomicIsize::new(0),
    AtomicIsize::new(0),
];

#[derive(Debug, Clone)]
pub struct SyncTarget {
    pub window_id: WindowId,
    pub hwnd: HWND,
    pub strategy: SyncScrollStrategy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WheelEvent {
    pub source_idx: usize,
    pub horizontal: bool,
    pub delta: i16,
}

pub fn pack_wheel_event(ev: WheelEvent) -> (WPARAM, LPARAM) {
    let wp = ((ev.source_idx & 0xFF) << 1) | usize::from(ev.horizontal);
    let lp = ev.delta as isize;
    (WPARAM(wp), LPARAM(lp))
}

pub fn unpack_wheel_event(wparam: WPARAM, lparam: LPARAM) -> WheelEvent {
    let horizontal = (wparam.0 & 1) != 0;
    let source_idx = (wparam.0 >> 1) & 0xFF;
    let delta = lparam.0 as i16;
    WheelEvent {
        source_idx,
        horizontal,
        delta,
    }
}

/// Active-only `WH_MOUSE_LL` wheel observer with 16 ms delta coalescing.
/// Strictly zero hooks and zero timers when sync-scroll is off or no LiveGroup is active.
pub struct SyncScrollHook {
    host_hwnd: HWND,
    hook: Option<HHOOK>,
    targets: Vec<SyncTarget>,
    pending_source: Option<usize>,
    pending_v_delta: i32,
    pending_h_delta: i32,
    flush_armed: bool,
}

impl SyncScrollHook {
    pub fn new(host_hwnd: HWND) -> Self {
        SYNC_HOST_HWND.store(host_hwnd.0 as isize, Ordering::Release);
        Self {
            host_hwnd,
            hook: None,
            targets: Vec::new(),
            pending_source: None,
            pending_v_delta: 0,
            pending_h_delta: 0,
            flush_armed: false,
        }
    }

    pub fn is_hook_active(&self) -> bool {
        self.hook.is_some()
    }

    pub fn sync(&mut self, group: Option<&LiveGroupInfo>, live_windows: &[WindowInfo]) {
        let Some(g) = group.filter(|g| g.sync_scroll && g.sync_scroll_eligible) else {
            self.deactivate();
            return;
        };

        let mut next_targets = Vec::with_capacity(g.member_ids.len());
        for &id in &g.member_ids {
            let Some(win) = live_windows.iter().find(|w| w.identity.id == id) else {
                continue;
            };
            if win.elevated {
                continue;
            }
            if let Some(strategy) =
                sync_scroll_strategy_for(&win.app_name, &win.identity.class_name)
            {
                next_targets.push(SyncTarget {
                    window_id: id,
                    hwnd: HWND(id.0 as usize as *mut _),
                    strategy,
                });
            }
        }

        if next_targets.len() < 2 || next_targets.len() != g.member_ids.len() {
            self.deactivate();
            return;
        }

        // 合并中的滚轮增量按成员下标寻址，成员变更后不能沿用旧下标。
        if self
            .targets
            .iter()
            .map(|target| target.window_id)
            .ne(g.member_ids.iter().copied())
        {
            self.deactivate();
        }
        let count = next_targets.len().min(MAX_SYNC_MEMBERS);
        for (i, slot) in SYNC_MEMBERS.iter().enumerate() {
            let raw = next_targets.get(i).map(|t| t.hwnd.0 as isize).unwrap_or(0);
            slot.store(raw, Ordering::Release);
        }
        SYNC_MEMBER_COUNT.store(count, Ordering::Release);
        self.targets = next_targets;

        if self.hook.is_none() {
            let h = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(sync_scroll_ll_proc), None, 0) };
            match h {
                Ok(hook) if !hook.0.is_null() => {
                    self.hook = Some(hook);
                }
                Ok(_) | Err(_) => {
                    tracing::warn!("SetWindowsHookExW(WH_MOUSE_LL) failed for sync-scroll");
                    self.deactivate();
                }
            }
        }
    }

    pub fn deactivate(&mut self) {
        SYNC_MEMBER_COUNT.store(0, Ordering::Release);
        for slot in &SYNC_MEMBERS {
            slot.store(0, Ordering::Release);
        }
        if let Some(h) = self.hook.take() {
            unsafe {
                let _ = UnhookWindowsHookEx(h);
            }
        }
        if self.flush_armed {
            unsafe {
                let _ = KillTimer(Some(self.host_hwnd), TIMER_SYNC_SCROLL_FLUSH);
            }
            self.flush_armed = false;
        }
        self.targets.clear();
        self.pending_source = None;
        self.pending_v_delta = 0;
        self.pending_h_delta = 0;
    }

    pub fn enqueue(&mut self, ev: WheelEvent) {
        if self.hook.is_none() || ev.source_idx >= self.targets.len() {
            return;
        }
        if self.pending_source != Some(ev.source_idx) {
            self.flush();
            self.pending_source = Some(ev.source_idx);
        }
        if ev.horizontal {
            self.pending_h_delta = self.pending_h_delta.saturating_add(ev.delta as i32);
        } else {
            self.pending_v_delta = self.pending_v_delta.saturating_add(ev.delta as i32);
        }
        if !self.flush_armed {
            self.flush_armed = true;
            unsafe {
                let _ = SetTimer(Some(self.host_hwnd), TIMER_SYNC_SCROLL_FLUSH, 16, None);
            }
        }
    }

    /// Flushes coalesced wheel deltas to partner windows. Returns `true` if at least one partner
    /// message was posted.
    pub fn flush(&mut self) -> bool {
        if self.flush_armed {
            unsafe {
                let _ = KillTimer(Some(self.host_hwnd), TIMER_SYNC_SCROLL_FLUSH);
            }
            self.flush_armed = false;
        }
        let Some(src_idx) = self.pending_source.take() else {
            return false;
        };
        let v_delta = self.pending_v_delta.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        let h_delta = self.pending_h_delta.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        self.pending_v_delta = 0;
        self.pending_h_delta = 0;

        if v_delta == 0 && h_delta == 0 {
            return false;
        }

        let mut sent_any = false;
        for (idx, target) in self.targets.iter().enumerate() {
            if idx == src_idx {
                continue;
            }
            if v_delta != 0 && post_unfocused_wheel(target.hwnd, v_delta, false, target.strategy) {
                sent_any = true;
            }
            if h_delta != 0 && post_unfocused_wheel(target.hwnd, h_delta, true, target.strategy) {
                sent_any = true;
            }
        }
        sent_any
    }
}

impl Drop for SyncScrollHook {
    fn drop(&mut self) {
        self.deactivate();
        SYNC_HOST_HWND.store(0, Ordering::Release);
    }
}

unsafe extern "system" fn sync_scroll_ll_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 {
        let msg = wparam.0 as u32;
        if msg == WM_MOUSEWHEEL || msg == WM_MOUSEHWHEEL {
            let count = SYNC_MEMBER_COUNT.load(Ordering::Acquire);
            if count >= 2 {
                let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
                let injected = (info.flags & LLMHF_INJECTED) != 0;
                let ctrl_or_alt =
                    ((unsafe { GetAsyncKeyState(VK_CONTROL.0 as i32) } as u16) & 0x8000) != 0
                        || ((unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } as u16) & 0x8000) != 0;
                if !injected && !ctrl_or_alt {
                    let delta = ((info.mouseData >> 16) & 0xFFFF) as i16;
                    if delta != 0 {
                        let under = unsafe { WindowFromPoint(info.pt) };
                        if !under.0.is_null() {
                            let root = unsafe { GetAncestor(under, GA_ROOT) };
                            let raw = root.0 as isize;
                            if let Some(src_idx) = (0..count)
                                .position(|i| SYNC_MEMBERS[i].load(Ordering::Relaxed) == raw)
                            {
                                let host = SYNC_HOST_HWND.load(Ordering::Acquire);
                                if host != 0 {
                                    let (wp, lp) = pack_wheel_event(WheelEvent {
                                        source_idx: src_idx,
                                        horizontal: msg == WM_MOUSEHWHEEL,
                                        delta,
                                    });
                                    unsafe {
                                        let _ = PostMessageW(
                                            Some(HWND(host as *mut _)),
                                            WM_APP_SYNC_SCROLL,
                                            wp,
                                            lp,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn post_unfocused_wheel(
    hwnd: HWND,
    delta: i16,
    horizontal: bool,
    strategy: SyncScrollStrategy,
) -> bool {
    if !unsafe { IsWindow(Some(hwnd)).as_bool() }
        || !unsafe { IsWindowVisible(hwnd).as_bool() }
        || unsafe { IsIconic(hwnd).as_bool() }
    {
        return false;
    }
    let mut client = RECT::default();
    if unsafe { GetClientRect(hwnd, &mut client) }.is_err() {
        return false;
    }
    let mut center = POINT {
        x: (client.left + client.right) / 2,
        y: (client.top + client.bottom) / 2,
    };
    if !unsafe { ClientToScreen(hwnd, &mut center) }.as_bool() {
        return false;
    }
    let dest = match strategy {
        SyncScrollStrategy::TopLevel => hwnd,
        SyncScrollStrategy::ChildAtCenter => deepest_child_at_point(hwnd, center),
    };
    let msg = if horizontal {
        WM_MOUSEHWHEEL
    } else {
        WM_MOUSEWHEEL
    };
    let wparam = WPARAM(((delta as u16) as usize) << 16);
    let lparam =
        LPARAM((((center.y as i16 as u16) as isize) << 16) | ((center.x as i16 as u16) as isize));
    unsafe { PostMessageW(Some(dest), msg, wparam, lparam) }.is_ok()
}

fn deepest_child_at_point(root: HWND, screen_pt: POINT) -> HWND {
    let mut cur = root;
    let flags = CWP_SKIPINVISIBLE | CWP_SKIPDISABLED | CWP_SKIPTRANSPARENT;
    for _ in 0..8 {
        let mut local = screen_pt;
        if !unsafe { ScreenToClient(cur, &mut local) }.as_bool() {
            break;
        }
        let child = unsafe { ChildWindowFromPointEx(cur, local, flags) };
        if child.0.is_null() || child == cur {
            break;
        }
        cur = child;
    }
    cur
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_event_pack_unpack_roundtrips_signed_deltas() {
        for (src, horiz, delta) in [(0, false, -120i16), (1, true, 240i16), (7, false, -360i16)] {
            let ev = WheelEvent {
                source_idx: src,
                horizontal: horiz,
                delta,
            };
            let (wp, lp) = pack_wheel_event(ev);
            assert_eq!(unpack_wheel_event(wp, lp), ev);
        }
    }

    #[test]
    fn sync_scroll_hook_stays_inactive_when_disabled() {
        let mut hook = SyncScrollHook::new(HWND::default());
        assert!(!hook.is_hook_active());
        hook.sync(None, &[]);
        assert!(!hook.is_hook_active());
    }
}
