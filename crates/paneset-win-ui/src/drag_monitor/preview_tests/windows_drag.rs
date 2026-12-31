use super::*;
use std::sync::atomic::AtomicUsize;

static QA_TAG: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn observe_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let msg = wparam.0 as u32;
    if code >= 0
        && matches!(
            msg,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP | WM_MOUSEWHEEL
        )
    {
        let mouse = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        if mouse.flags & LLMHF_INJECTED != 0
            && mouse.dwExtraInfo == QA_TAG.load(Ordering::Relaxed)
            && HOOKS.with_borrow(|h| {
                h.target
                    .is_some_and(|t| unsafe { GetForegroundWindow() } == t.hwnd)
            })
        {
            let consumed = route_mouse(msg, mouse);
            let (accepted, cancelled) = HOOKS.with_borrow(|h| (h.release.is_some(), h.cancelled));
            eprintln!(
                "mouse {msg:#x} swapped={} alt={} release={accepted} cancelled={cancelled}",
                crate::hotkeys::mouse_buttons_swapped(),
                key_down(VK_MENU.0 as i32)
            );
            if consumed {
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

#[test]
#[ignore = "仅供独立桌面下的投放集成测试"]
fn windows_drag_host() {
    let desk = std::env::var("PANESET_QA_DESKTOP").unwrap();
    assert!(desk.starts_with("PaneSetVerify") && desk.len() > 20);
    assert!(
        std::env::var("PANESET_IPC_SOCKET")
            .unwrap()
            .ends_with(&desk)
    );
    assert!(
        std::env::var("PANESET_SINGLE_INSTANCE_MUTEX")
            .unwrap()
            .ends_with(&desk)
    );
    let tag = std::env::var("PANESET_QA_MOUSE_TAG")
        .unwrap()
        .parse::<usize>()
        .unwrap();
    assert!(tag > 0);
    QA_TAG.store(tag, Ordering::Relaxed);
    let hook = unsafe {
        SetWindowsHookExW(
            WH_MOUSE_LL,
            Some(observe_mouse),
            Some(GetModuleHandleW(None).unwrap().into()),
            0,
        )
        .unwrap()
    };
    let result = crate::tray::run_app(crate::tray::AppOptions::default());
    unsafe {
        UnhookWindowsHookEx(hook).unwrap();
    }
    result.unwrap();
}
