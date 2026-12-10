use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread;

use super::ffi;
use crate::{EventStreamGuard, PlatformError, PlatformEvent};

/// Zero-polling macOS event loop backed by `CFRunLoopRunInMode()`.
/// Parks in kernel `mach_msg` with 0 idle wakeups and exits immediately via `CFRunLoopSourceSignal`
/// + `CFRunLoopStop` + `CFRunLoopWakeUp` when `EventStreamGuard` drops (immune to startup race).
pub fn start_event_stream(tx: Sender<PlatformEvent>) -> Result<EventStreamGuard, PlatformError> {
    let (ready_tx, ready_rx) = mpsc::channel::<(usize, usize)>();
    let stopped = Arc::new(AtomicBool::new(false));
    let thread_stopped = Arc::clone(&stopped);

    let handle = thread::Builder::new()
        .name("paneset-macos-runloop".into())
        .spawn(move || {
            let _keep_tx_alive = tx;
            let rl = unsafe { ffi::CFRunLoopGetCurrent() };
            unsafe {
                ffi::CFRetain(rl as ffi::CFTypeRef);
            }

            let mut ctx = ffi::CFRunLoopSourceContext {
                version: 0,
                info: ptr::null_mut(),
                retain: None,
                release: None,
                copy_description: None,
                equal: None,
                hash: None,
                schedule: None,
                cancel: None,
                perform: None,
            };
            let source = unsafe { ffi::CFRunLoopSourceCreate(ptr::null(), 0, &mut ctx) };
            if !source.is_null() {
                unsafe {
                    ffi::CFRunLoopAddSource(rl, source, ffi::kCFRunLoopDefaultMode);
                }
            }

            let _ = ready_tx.send((rl as usize, source as usize));
            while !thread_stopped.load(Ordering::Acquire) {
                unsafe {
                    ffi::CFRunLoopRunInMode(ffi::kCFRunLoopDefaultMode, 3600.0, 1);
                }
            }

            unsafe {
                if !source.is_null() {
                    ffi::CFRelease(source as ffi::CFTypeRef);
                }
                ffi::CFRelease(rl as ffi::CFTypeRef);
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
