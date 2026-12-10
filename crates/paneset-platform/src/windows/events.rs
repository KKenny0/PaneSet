use std::ptr;
use std::sync::Mutex;
use std::sync::mpsc::{self, Sender};
use std::thread;

use paneset_protocol::WindowId;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE,
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_SHOW,
    EVENT_SYSTEM_FOREGROUND, GWL_EXSTYLE, GetMessageW, GetWindowLongPtrW, MSG, OBJID_WINDOW,
    PM_NOREMOVE, PeekMessageW, PostThreadMessageW, TranslateMessage, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_QUIT, WM_USER, WS_EX_TOOLWINDOW,
};

use crate::{EventStreamGuard, PlatformError, PlatformEvent};

static EVENT_TX: Mutex<Option<Sender<PlatformEvent>>> = Mutex::new(None);

/// Runs a dedicated Win32 message-pump thread subscribing to WinEventHooks (zero polling).
pub fn start_event_stream(tx: Sender<PlatformEvent>) -> Result<EventStreamGuard, PlatformError> {
    *EVENT_TX.lock().unwrap() = Some(tx);
    let (tid_tx, tid_rx) = mpsc::channel::<Result<u32, String>>();

    let handle = thread::Builder::new()
        .name("paneset-win-events".into())
        .spawn(move || {
            let tid = unsafe { GetCurrentThreadId() };
            let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            let hook_fg = unsafe {
                SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    ptr::null_mut(),
                    Some(win_event_proc),
                    0,
                    0,
                    flags,
                )
            };
            let hook_obj = unsafe {
                SetWinEventHook(
                    EVENT_OBJECT_CREATE,
                    EVENT_OBJECT_NAMECHANGE,
                    ptr::null_mut(),
                    Some(win_event_proc),
                    0,
                    0,
                    flags,
                )
            };
            if hook_fg.is_null() || hook_obj.is_null() {
                if !hook_fg.is_null() {
                    unsafe { UnhookWinEvent(hook_fg) };
                }
                if !hook_obj.is_null() {
                    unsafe { UnhookWinEvent(hook_obj) };
                }
                let _ = tid_tx.send(Err("SetWinEventHook 注册失败".into()));
                return;
            }
            let mut msg: MSG = unsafe { std::mem::zeroed() };
            // Force Win32 message queue creation BEFORE publishing tid so PostThreadMessageW(WM_QUIT)
            // on an immediate EventStreamGuard::drop() never hits ERROR_INVALID_THREAD_ID.
            unsafe {
                PeekMessageW(&mut msg, ptr::null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
            }
            let _ = tid_tx.send(Ok(tid));

            while unsafe { GetMessageW(&mut msg, ptr::null_mut(), 0, 0) } > 0 {
                unsafe {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }

            unsafe {
                UnhookWinEvent(hook_fg);
                UnhookWinEvent(hook_obj);
            }
        })
        .map_err(|e| PlatformError::OsError(format!("无法启动 Windows 事件线程: {e}")))?;

    let tid = tid_rx
        .recv()
        .map_err(|_| PlatformError::OsError("Windows 事件线程初始化中断".into()))?
        .map_err(PlatformError::OsError)?;

    Ok(EventStreamGuard::new(move || {
        *EVENT_TX.lock().unwrap() = None;
        unsafe {
            PostThreadMessageW(tid, WM_QUIT, 0, 0);
        }
        let _ = handle.join();
    }))
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if hwnd.is_null() || id_object != OBJID_WINDOW || id_child != 0 {
        return;
    }
    if event != EVENT_OBJECT_DESTROY {
        let ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
        if (ex_style & WS_EX_TOOLWINDOW) != 0 {
            return;
        }
    }
    let id = WindowId(hwnd as usize as u64);
    let mapped = match event {
        EVENT_SYSTEM_FOREGROUND => PlatformEvent::FocusChanged(id),
        EVENT_OBJECT_CREATE | EVENT_OBJECT_SHOW => PlatformEvent::WindowCreated(id),
        EVENT_OBJECT_DESTROY => PlatformEvent::WindowDestroyed(id),
        EVENT_OBJECT_HIDE | EVENT_OBJECT_LOCATIONCHANGE | EVENT_OBJECT_NAMECHANGE => {
            PlatformEvent::WindowChanged(id)
        }
        _ => return,
    };
    if let Ok(guard) = EVENT_TX.lock()
        && let Some(tx) = guard.as_ref()
    {
        let _ = tx.send(mapped);
    }
}
