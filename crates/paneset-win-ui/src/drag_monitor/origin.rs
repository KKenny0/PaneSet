use super::*;
use std::cell::Cell;
use windows::Win32::UI::WindowsAndMessaging::{EVENT_SYSTEM_CAPTUREEND, EVENT_SYSTEM_CAPTURESTART};

struct Press {
    hwnd: HWND,
    owner: (u32, u32),
    snapshot: PreDragSnapshot,
    transfer: Option<u32>,
}

thread_local! {
    static ENABLED: Cell<bool> = const {Cell::new(false)};
    static CAPTURE: RefCell<Option<Press>> = const {RefCell::new(None)};
    static ORIGIN: RefCell<Option<Press>> = const {RefCell::new(None)};
}

pub(super) fn enable(enabled: bool) {
    ENABLED.set(enabled);
    CAPTURE.set(None);
    ORIGIN.set(None);
}

pub(super) fn observe(event: u32, hwnd: HWND, time: u32) {
    if !ENABLED.get() {
        return;
    }
    match event {
        EVENT_SYSTEM_CAPTURESTART => {
            if unsafe { GetForegroundWindow() } != hwnd
                || !logical_primary_button_down()
                || unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32 & WS_THICKFRAME.0 == 0
            {
                CAPTURE.set(None);
                return;
            }
            CAPTURE.set(window_visible_bounds(hwnd).map(|bounds| Press {
                hwnd,
                owner: window_owner(hwnd),
                snapshot: super::snapshot_at(hwnd, bounds, unsafe { IsZoomed(hwnd).as_bool() }),
                transfer: None,
            }));
        }
        EVENT_SYSTEM_CAPTUREEND => {
            let mut press = CAPTURE.take();
            if let Some(p) = press.as_mut()
                && p.hwnd == hwnd
                && logical_primary_button_down()
            {
                p.transfer = Some(time);
                CAPTURE.set(press);
            }
        }
        EVENT_SYSTEM_MOVESIZESTART => {
            // 标题栏将捕获权交给移动循环时会再次发起捕获。此时窗口可能已经移动。
            ORIGIN.set(CAPTURE.take().filter(|p| {
                p.hwnd == hwnd && p.transfer.is_none_or(|end| time.wrapping_sub(end) <= 96)
            }));
        }
        EVENT_SYSTEM_MOVESIZEEND => {
            ORIGIN.set(None);
            CAPTURE.set(None);
        }
        _ => {}
    }
}

pub(super) fn take(hwnd: HWND, owner: (u32, u32)) -> Option<PreDragSnapshot> {
    ORIGIN
        .take()
        .filter(|entry| entry.hwnd == hwnd && entry.owner == owner)
        .map(|entry| entry.snapshot)
}
