use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use paneset_protocol::WindowId;

use super::{ffi, instances};
use crate::{EventStreamGuard, PlatformError, PlatformEvent};

const AX_NOTIFICATIONS: [&str; 8] = [
    "AXFocusedWindowChanged",
    "AXWindowCreated",
    "AXUIElementDestroyed",
    "AXTitleChanged",
    "AXMoved",
    "AXResized",
    "AXWindowMiniaturized",
    "AXWindowDeminiaturized",
];

const WORKSPACE_NOTIFICATIONS: [&str; 4] = [
    "NSWorkspaceDidActivateApplicationNotification",
    "NSWorkspaceDidTerminateApplicationNotification",
    "NSWorkspaceDidLaunchApplicationNotification",
    "NSWorkspaceActiveSpaceDidChangeNotification",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkspaceSignal {
    Activated(i32),
    Launched(i32),
    Terminated(i32),
    SpaceChanged,
    DisplaysChanged,
}

struct SharedWake {
    queue: Mutex<VecDeque<WorkspaceSignal>>,
    rl_addr: usize,
    source_addr: AtomicUsize,
}

impl SharedWake {
    fn push_and_wake(&self, signal: WorkspaceSignal) {
        if let Ok(mut q) = self.queue.lock() {
            q.push_back(signal);
        }
        let src = self.source_addr.load(Ordering::Acquire) as ffi::CFRunLoopSourceRef;
        let rl = self.rl_addr as ffi::CFRunLoopRef;
        unsafe {
            if !src.is_null() {
                ffi::CFRunLoopSourceSignal(src);
            }
            if !rl.is_null() {
                ffi::CFRunLoopWakeUp(rl);
            }
        }
    }
}

struct ObserverClassInfo {
    cls: usize,
    wake_ivar_offset: isize,
}

static OBSERVER_CLASS: OnceLock<Option<ObserverClassInfo>> = OnceLock::new();

struct AxAppObserver {
    observer: ffi::AXObserverRef,
    app_elem: ffi::CfOwned,
}

struct RunLoopContext {
    tx: Sender<PlatformEvent>,
    rl: ffi::CFRunLoopRef,
    wake: Arc<SharedWake>,
    observers: HashMap<i32, AxAppObserver>,
}

impl RunLoopContext {
    fn maybe_reattach_after_trust(&mut self) {
        if self.observers.is_empty() && ffi::is_accessibility_trusted() {
            self.attach_running_apps();
        }
    }

    fn drain_workspace_signals(&mut self) {
        let signals: Vec<WorkspaceSignal> = {
            let Ok(mut guard) = self.wake.queue.lock() else {
                return;
            };
            guard.drain(..).collect()
        };
        for sig in signals {
            match sig {
                WorkspaceSignal::Activated(pid) => {
                    self.maybe_reattach_after_trust();
                    if pid > 0 {
                        self.attach_ax_observer(pid);
                        if let Some(win_id) = focused_window_for_pid(pid) {
                            let _ = self.tx.send(PlatformEvent::FocusChanged(win_id));
                        } else {
                            let _ = self.tx.send(PlatformEvent::WindowChanged(WindowId(0)));
                        }
                    }
                }
                WorkspaceSignal::Launched(pid) => {
                    self.maybe_reattach_after_trust();
                    if pid > 0 {
                        self.attach_ax_observer(pid);
                    }
                    let _ = self.tx.send(PlatformEvent::WindowChanged(WindowId(0)));
                }
                WorkspaceSignal::Terminated(pid) => {
                    self.detach_ax_observer(pid);
                    if pid > 0 {
                        instances::revoke_pid(pid as u32);
                    }
                    let _ = self.tx.send(PlatformEvent::WindowChanged(WindowId(0)));
                }
                WorkspaceSignal::SpaceChanged => {
                    self.maybe_reattach_after_trust();
                    let _ = self.tx.send(PlatformEvent::WindowChanged(WindowId(0)));
                }
                WorkspaceSignal::DisplaysChanged => {
                    let _ = self.tx.send(PlatformEvent::DisplaysChanged);
                }
            }
        }
    }

    fn attach_running_apps(&mut self) {
        if !ffi::is_accessibility_trusted() {
            return;
        }
        let options =
            ffi::kCGWindowListOptionOnScreenOnly | ffi::kCGWindowListExcludeDesktopElements;
        let raw = unsafe { ffi::CGWindowListCopyWindowInfo(options, 0) };
        let Some(array) = (unsafe { ffi::CfOwned::from_raw(raw) }) else {
            return;
        };
        let own_pid = std::process::id() as i32;
        let count = unsafe { ffi::CFArrayGetCount(array.as_ptr()) };
        let mut pids = HashSet::new();
        for idx in 0..count {
            let dict =
                unsafe { ffi::CFArrayGetValueAtIndex(array.as_ptr(), idx) as ffi::CFDictionaryRef };
            if dict.is_null() {
                continue;
            }
            let pid = unsafe { ffi::dict_get_i64(dict, "kCGWindowOwnerPID") }.unwrap_or(0) as i32;
            if pid > 0 && pid != own_pid {
                pids.insert(pid);
            }
        }
        for pid in pids {
            self.attach_ax_observer(pid);
        }
    }

    fn attach_ax_observer(&mut self, pid: i32) {
        if pid <= 0
            || pid == std::process::id() as i32
            || self.observers.contains_key(&pid)
            || !ffi::is_accessibility_trusted()
        {
            return;
        }
        let mut observer: ffi::AXObserverRef = ptr::null_mut();
        let err = unsafe { ffi::AXObserverCreate(pid, ax_observer_callback, &mut observer) };
        if err != ffi::kAXErrorSuccess || observer.is_null() {
            return;
        }
        let Some(app_elem) = ffi::ax_create_application(pid) else {
            unsafe {
                ffi::CFRelease(observer as ffi::CFTypeRef);
            }
            return;
        };

        let refcon = (self as *mut RunLoopContext).cast::<c_void>();
        for name in AX_NOTIFICATIONS {
            if let Some(cf_name) = ffi::cf_string(name) {
                let _ = unsafe {
                    ffi::AXObserverAddNotification(
                        observer,
                        app_elem.as_mut_ptr(),
                        cf_name.as_ptr(),
                        refcon,
                    )
                };
            }
        }

        let obs_source = unsafe { ffi::AXObserverGetRunLoopSource(observer) };
        if !obs_source.is_null() {
            unsafe {
                ffi::CFRunLoopAddSource(self.rl, obs_source, ffi::kCFRunLoopDefaultMode);
            }
        }
        self.observers
            .insert(pid, AxAppObserver { observer, app_elem });
    }

    fn detach_ax_observer(&mut self, pid: i32) {
        if let Some(entry) = self.observers.remove(&pid) {
            self.release_ax_observer(entry);
        }
    }

    fn detach_all(&mut self) {
        let entries: Vec<AxAppObserver> = self.observers.drain().map(|(_, v)| v).collect();
        for entry in entries {
            self.release_ax_observer(entry);
        }
    }

    fn release_ax_observer(&self, entry: AxAppObserver) {
        for name in AX_NOTIFICATIONS {
            if let Some(cf_name) = ffi::cf_string(name) {
                let _ = unsafe {
                    ffi::AXObserverRemoveNotification(
                        entry.observer,
                        entry.app_elem.as_mut_ptr(),
                        cf_name.as_ptr(),
                    )
                };
            }
        }
        let obs_source = unsafe { ffi::AXObserverGetRunLoopSource(entry.observer) };
        if !obs_source.is_null() {
            unsafe {
                ffi::CFRunLoopRemoveSource(self.rl, obs_source, ffi::kCFRunLoopDefaultMode);
            }
        }
        unsafe {
            ffi::CFRelease(entry.observer as ffi::CFTypeRef);
        }
    }
}

fn focused_window_for_pid(pid: i32) -> Option<WindowId> {
    if !ffi::is_accessibility_trusted() {
        return None;
    }
    let app = ffi::ax_create_application(pid)?;
    let win = ffi::ax_copy_attr(app.as_mut_ptr(), "AXFocusedWindow")?;
    ffi::ax_get_window_id(win.as_mut_ptr()).map(|id| WindowId(u64::from(id)))
}

pub(crate) fn map_ax_notification(
    name: &str,
    window_id: Option<WindowId>,
) -> Option<PlatformEvent> {
    match name {
        "AXFocusedWindowChanged" => Some(match window_id {
            Some(id) => PlatformEvent::FocusChanged(id),
            None => PlatformEvent::WindowChanged(WindowId(0)),
        }),
        "AXWindowCreated" => Some(PlatformEvent::WindowCreated(
            window_id.unwrap_or(WindowId(0)),
        )),
        "AXUIElementDestroyed" => Some(match window_id {
            Some(id) => PlatformEvent::WindowDestroyed(id),
            None => PlatformEvent::WindowChanged(WindowId(0)),
        }),
        "AXTitleChanged"
        | "AXMoved"
        | "AXResized"
        | "AXWindowMiniaturized"
        | "AXWindowDeminiaturized" => Some(PlatformEvent::WindowChanged(
            window_id.unwrap_or(WindowId(0)),
        )),
        _ => None,
    }
}

unsafe extern "C" fn ax_observer_callback(
    _observer: ffi::AXObserverRef,
    element: ffi::AXUIElementRef,
    notification: ffi::CFStringRef,
    refcon: *mut c_void,
) {
    if refcon.is_null() || notification.is_null() {
        return;
    }
    let ctx = unsafe { &*(refcon as *const RunLoopContext) };
    let Some(name) = (unsafe { ffi::cf_string_to_rust(notification) }) else {
        return;
    };
    let win_id = if element.is_null() {
        None
    } else {
        ffi::ax_get_window_id(element).map(|id| WindowId(u64::from(id)))
    };
    if name == "AXUIElementDestroyed"
        && let Some(id) = win_id
    {
        instances::revoke(id);
    }
    if let Some(evt) = map_ax_notification(&name, win_id) {
        let _ = ctx.tx.send(evt);
    }
}

extern "C" fn runloop_source_perform(info: *mut c_void) {
    if info.is_null() {
        return;
    }
    let ctx = unsafe { &mut *(info as *mut RunLoopContext) };
    ctx.drain_workspace_signals();
}

unsafe extern "C" fn display_reconfiguration_callback(
    _display: ffi::CGDirectDisplayID,
    flags: ffi::CGDisplayChangeSummaryFlags,
    user_info: *mut c_void,
) {
    if user_info.is_null() || (flags & ffi::kCGDisplayBeginConfigurationFlag) != 0 {
        return;
    }
    let wake = unsafe { &*(user_info as *const SharedWake) };
    wake.push_and_wake(WorkspaceSignal::DisplaysChanged);
}

unsafe fn observer_wake_slot(obj: *mut c_void) -> Option<*mut *const SharedWake> {
    let info = OBSERVER_CLASS.get()?.as_ref()?;
    let slot = unsafe { (obj as *mut u8).offset(info.wake_ivar_offset) as *mut *const SharedWake };
    Some(slot)
}

unsafe extern "C" fn on_workspace_notification(
    self_obj: *mut c_void,
    _cmd: *mut c_void,
    note: *mut c_void,
) {
    if self_obj.is_null() || note.is_null() {
        return;
    }
    let Some(slot) = (unsafe { observer_wake_slot(self_obj) }) else {
        return;
    };
    let wake_ptr = unsafe { *slot };
    if wake_ptr.is_null() {
        return;
    }
    let wake = unsafe { &*wake_ptr };

    let pool = unsafe { ffi::objc_autoreleasePoolPush() };
    unsafe {
        let send_id: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
            std::mem::transmute(ffi::objc_msgSend as *const c_void);
        let send_obj_key: unsafe extern "C" fn(
            *mut c_void,
            *mut c_void,
            *const c_void,
        ) -> *mut c_void = std::mem::transmute(ffi::objc_msgSend as *const c_void);
        let send_i32: unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32 =
            std::mem::transmute(ffi::objc_msgSend as *const c_void);

        let name_obj = send_id(note, ffi::sel_registerName(c"name".as_ptr()));
        let name = ffi::cf_string_to_rust(name_obj as ffi::CFStringRef).unwrap_or_default();
        let user_info = send_id(note, ffi::sel_registerName(c"userInfo".as_ptr()));
        let pid = if !user_info.is_null()
            && let Some(app_key) = ffi::cf_string("NSWorkspaceApplicationKey")
        {
            let running_app = send_obj_key(
                user_info,
                ffi::sel_registerName(c"objectForKey:".as_ptr()),
                app_key.as_ptr(),
            );
            if !running_app.is_null() {
                send_i32(
                    running_app,
                    ffi::sel_registerName(c"processIdentifier".as_ptr()),
                )
            } else {
                0
            }
        } else {
            0
        };

        let signal = match name.as_str() {
            "NSWorkspaceDidTerminateApplicationNotification" => WorkspaceSignal::Terminated(pid),
            "NSWorkspaceDidLaunchApplicationNotification" => WorkspaceSignal::Launched(pid),
            "NSWorkspaceActiveSpaceDidChangeNotification" => WorkspaceSignal::SpaceChanged,
            _ => WorkspaceSignal::Activated(pid),
        };
        wake.push_and_wake(signal);
    }
    unsafe {
        ffi::objc_autoreleasePoolPop(pool);
    }
}

unsafe extern "C" fn observer_dealloc(self_obj: *mut c_void, _cmd: *mut c_void) {
    if !self_obj.is_null()
        && let Some(slot) = (unsafe { observer_wake_slot(self_obj) })
    {
        let ptr = unsafe { ptr::replace(slot, ptr::null()) };
        if !ptr.is_null() {
            unsafe {
                drop(Arc::from_raw(ptr));
            }
        }
    }
    unsafe {
        let mut sup = ffi::ObjcSuper {
            receiver: self_obj,
            super_class: ffi::objc_getClass(c"NSObject".as_ptr()),
        };
        let send_super: unsafe extern "C" fn(*mut ffi::ObjcSuper, *mut c_void) =
            std::mem::transmute(ffi::objc_msgSendSuper as *const c_void);
        send_super(&mut sup, ffi::sel_registerName(c"dealloc".as_ptr()));
    }
}

fn ensure_workspace_observer_class() -> Option<&'static ObserverClassInfo> {
    OBSERVER_CLASS
        .get_or_init(|| unsafe {
            let existing = ffi::objc_getClass(c"PaneSetWorkspaceObserver".as_ptr());
            let cls = if !existing.is_null() {
                existing
            } else {
                let ns_object = ffi::objc_getClass(c"NSObject".as_ptr());
                if ns_object.is_null() {
                    return None;
                }
                let cls =
                    ffi::objc_allocateClassPair(ns_object, c"PaneSetWorkspaceObserver".as_ptr(), 0);
                if cls.is_null() {
                    return None;
                }
                let added_ivar = ffi::class_addIvar(
                    cls,
                    c"_wake".as_ptr(),
                    std::mem::size_of::<*const SharedWake>(),
                    std::mem::align_of::<*const SharedWake>().trailing_zeros() as u8,
                    c"^v".as_ptr(),
                );
                if added_ivar == 0 {
                    return None;
                }
                let sel = ffi::sel_registerName(c"onWorkspaceNotification:".as_ptr());
                let imp = on_workspace_notification as *const () as *const c_void;
                let _ = ffi::class_addMethod(cls, sel, imp, c"v@:@".as_ptr());

                let dealloc_sel = ffi::sel_registerName(c"dealloc".as_ptr());
                let dealloc_imp = observer_dealloc as *const () as *const c_void;
                let _ = ffi::class_addMethod(cls, dealloc_sel, dealloc_imp, c"v@:".as_ptr());

                ffi::objc_registerClassPair(cls);
                cls
            };
            let ivar = ffi::class_getInstanceVariable(cls, c"_wake".as_ptr());
            if ivar.is_null() {
                return None;
            }
            let wake_ivar_offset = ffi::ivar_getOffset(ivar);
            Some(ObserverClassInfo {
                cls: cls as usize,
                wake_ivar_offset,
            })
        })
        .as_ref()
}

struct WorkspaceRegistration {
    center: *mut c_void,
    observer: *mut c_void,
}

fn register_workspace_notifications(wake: Arc<SharedWake>) -> Option<WorkspaceRegistration> {
    let pool = unsafe { ffi::objc_autoreleasePoolPush() };
    let reg = unsafe {
        let info = ensure_workspace_observer_class()?;
        let cls = info.cls as *mut c_void;
        let ws_cls = ffi::objc_getClass(c"NSWorkspace".as_ptr());
        if cls.is_null() || ws_cls.is_null() {
            None
        } else {
            let send_id: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
                std::mem::transmute(ffi::objc_msgSend as *const c_void);
            let send_add: unsafe extern "C" fn(
                *mut c_void,
                *mut c_void,
                *mut c_void,
                *mut c_void,
                *const c_void,
                *mut c_void,
            ) = std::mem::transmute(ffi::objc_msgSend as *const c_void);

            let ws = send_id(ws_cls, ffi::sel_registerName(c"sharedWorkspace".as_ptr()));
            let center = if ws.is_null() {
                ptr::null_mut()
            } else {
                send_id(ws, ffi::sel_registerName(c"notificationCenter".as_ptr()))
            };
            let allocated = send_id(cls, ffi::sel_registerName(c"alloc".as_ptr()));
            let observer = if allocated.is_null() {
                ptr::null_mut()
            } else {
                send_id(allocated, ffi::sel_registerName(c"init".as_ptr()))
            };
            if center.is_null() || observer.is_null() {
                if !observer.is_null() {
                    let send_void: unsafe extern "C" fn(*mut c_void, *mut c_void) =
                        std::mem::transmute(ffi::objc_msgSend as *const c_void);
                    send_void(observer, ffi::sel_registerName(c"release".as_ptr()));
                }
                None
            } else {
                // 每个 observer 实例持有独立的 SharedWake 引用，在 dealloc 时释放
                let slot =
                    (observer as *mut u8).offset(info.wake_ivar_offset) as *mut *const SharedWake;
                *slot = Arc::into_raw(wake);

                let add_sel = ffi::sel_registerName(c"addObserver:selector:name:object:".as_ptr());
                let cb_sel = ffi::sel_registerName(c"onWorkspaceNotification:".as_ptr());
                for notif in WORKSPACE_NOTIFICATIONS {
                    if let Some(cf_name) = ffi::cf_string(notif) {
                        send_add(
                            center,
                            add_sel,
                            observer,
                            cb_sel,
                            cf_name.as_ptr(),
                            ptr::null_mut(),
                        );
                    }
                }
                Some(WorkspaceRegistration { center, observer })
            }
        }
    };
    unsafe {
        ffi::objc_autoreleasePoolPop(pool);
    }
    reg
}

fn unregister_workspace_notifications(reg: WorkspaceRegistration) {
    let pool = unsafe { ffi::objc_autoreleasePoolPush() };
    unsafe {
        let send_remove: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) =
            std::mem::transmute(ffi::objc_msgSend as *const c_void);
        let send_void: unsafe extern "C" fn(*mut c_void, *mut c_void) =
            std::mem::transmute(ffi::objc_msgSend as *const c_void);
        send_remove(
            reg.center,
            ffi::sel_registerName(c"removeObserver:".as_ptr()),
            reg.observer,
        );
        send_void(reg.observer, ffi::sel_registerName(c"release".as_ptr()));
        ffi::objc_autoreleasePoolPop(pool);
    }
}

/// Zero-polling macOS event loop backed by `CFRunLoopRunInMode()`, `NSWorkspace`
/// application/space notifications, `CGDisplay` reconfiguration callbacks, and per-PID `AXObserver`.
pub fn start_event_stream(tx: Sender<PlatformEvent>) -> Result<EventStreamGuard, PlatformError> {
    let (ready_tx, ready_rx) = mpsc::channel::<(usize, usize)>();
    let stopped = Arc::new(AtomicBool::new(false));
    let thread_stopped = Arc::clone(&stopped);

    let handle = thread::Builder::new()
        .name("paneset-macos-runloop".into())
        .spawn(move || {
            let rl = unsafe { ffi::CFRunLoopGetCurrent() };
            unsafe {
                ffi::CFRetain(rl as ffi::CFTypeRef);
            }

            let wake = Arc::new(SharedWake {
                queue: Mutex::new(VecDeque::new()),
                rl_addr: rl as usize,
                source_addr: AtomicUsize::new(0),
            });

            let loop_ctx_ptr = Box::into_raw(Box::new(RunLoopContext {
                tx,
                rl,
                wake: Arc::clone(&wake),
                observers: HashMap::new(),
            }));

            let mut ctx = ffi::CFRunLoopSourceContext {
                version: 0,
                info: loop_ctx_ptr.cast::<c_void>(),
                retain: None,
                release: None,
                copy_description: None,
                equal: None,
                hash: None,
                schedule: None,
                cancel: None,
                perform: Some(runloop_source_perform),
            };
            let source = unsafe { ffi::CFRunLoopSourceCreate(ptr::null(), 0, &mut ctx) };
            wake.source_addr.store(source as usize, Ordering::Release);

            if !source.is_null() {
                unsafe {
                    ffi::CFRunLoopAddSource(rl, source, ffi::kCFRunLoopDefaultMode);
                }
            }

            let workspace_reg = register_workspace_notifications(Arc::clone(&wake));
            let display_cb_info = Arc::as_ptr(&wake) as *mut c_void;
            let display_cb_registered = unsafe {
                ffi::CGDisplayRegisterReconfigurationCallback(
                    display_reconfiguration_callback,
                    display_cb_info,
                ) == 0
            };

            unsafe {
                (*loop_ctx_ptr).attach_running_apps();
            }

            let _ = ready_tx.send((rl as usize, source as usize));
            while !thread_stopped.load(Ordering::Acquire) {
                unsafe {
                    ffi::CFRunLoopRunInMode(ffi::kCFRunLoopDefaultMode, 3600.0, 1);
                }
            }

            if display_cb_registered {
                unsafe {
                    let _ = ffi::CGDisplayRemoveReconfigurationCallback(
                        display_reconfiguration_callback,
                        display_cb_info,
                    );
                }
            }
            if let Some(reg) = workspace_reg {
                unregister_workspace_notifications(reg);
            }
            unsafe {
                (*loop_ctx_ptr).detach_all();
                if !source.is_null() {
                    ffi::CFRunLoopRemoveSource(rl, source, ffi::kCFRunLoopDefaultMode);
                    ffi::CFRelease(source as ffi::CFTypeRef);
                }
                ffi::CFRelease(rl as ffi::CFTypeRef);
                drop(Box::from_raw(loop_ctx_ptr));
            }
        })
        .map_err(|e| PlatformError::OsError(format!("无法启动 macOS RunLoop 线程: {e}")))?;

    let (rl_addr, source_addr) = ready_rx
        .recv()
        .map_err(|_| PlatformError::OsError("macOS RunLoop 初始化失败".into()))?;

    Ok(EventStreamGuard::new(move || {
        stopped.store(true, Ordering::Release);
        let rl = rl_addr as ffi::CFRunLoopRef;
        let source = source_addr as ffi::CFRunLoopSourceRef;
        unsafe {
            if !source.is_null() {
                ffi::CFRunLoopSourceSignal(source);
            }
            ffi::CFRunLoopStop(rl);
            ffi::CFRunLoopWakeUp(rl);
        }
        let _ = handle.join();
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_ax_notifications_to_platform_events() {
        assert_eq!(
            map_ax_notification("AXFocusedWindowChanged", Some(WindowId(7))),
            Some(PlatformEvent::FocusChanged(WindowId(7)))
        );
        assert_eq!(
            map_ax_notification("AXFocusedWindowChanged", None),
            Some(PlatformEvent::WindowChanged(WindowId(0)))
        );
        assert_eq!(
            map_ax_notification("AXWindowCreated", Some(WindowId(9))),
            Some(PlatformEvent::WindowCreated(WindowId(9)))
        );
        assert_eq!(
            map_ax_notification("AXUIElementDestroyed", Some(WindowId(9))),
            Some(PlatformEvent::WindowDestroyed(WindowId(9)))
        );
        assert_eq!(
            map_ax_notification("AXTitleChanged", Some(WindowId(3))),
            Some(PlatformEvent::WindowChanged(WindowId(3)))
        );
        assert_eq!(map_ax_notification("AXUnknown", Some(WindowId(1))), None);
    }
}
