use std::collections::BTreeMap;
use std::sync::Mutex;

use paneset_protocol::{WindowId, WindowIdentity};

use super::ffi;

struct BoundWindow {
    identity: WindowIdentity,
    token: u64,
}

static BOUND: Mutex<BTreeMap<WindowId, BoundWindow>> = Mutex::new(BTreeMap::new());

fn random_token() -> u64 {
    let mut bytes = [0u8; std::mem::size_of::<u64>()];
    loop {
        unsafe {
            libc::arc4random_buf(bytes.as_mut_ptr().cast(), bytes.len());
        }
        let token = u64::from_ne_bytes(bytes);
        if token != 0 {
            return token;
        }
    }
}

fn validate_identity(identity: &WindowIdentity) -> Result<u32, String> {
    let wid = u32::try_from(identity.id.0).map_err(|_| "窗口编号超出范围。")?;
    if wid == 0
        || identity.generation == 0
        || identity.pid == 0
        || identity.started_ticks <= 0
        || identity.class_name.is_empty()
        || identity.pid == std::process::id()
    {
        return Err("窗口身份无效。".into());
    }
    Ok(wid)
}

fn same_identity(a: &WindowIdentity, b: &WindowIdentity) -> bool {
    a.id == b.id
        && a.pid == b.pid
        && a.thread_id == b.thread_id
        && a.started_ticks == b.started_ticks
        && a.class_name == b.class_name
        && a.generation == b.generation
}

fn probe_window_alive(identity: &WindowIdentity, wid: u32) -> bool {
    if ffi::pid_start_ticks(identity.pid) != identity.started_ticks {
        return false;
    }
    let raw =
        unsafe { ffi::CGWindowListCopyWindowInfo(ffi::kCGWindowListOptionIncludingWindow, wid) };
    let Some(array) = (unsafe { ffi::CfOwned::from_raw(raw) }) else {
        return false;
    };
    let count = unsafe { ffi::CFArrayGetCount(array.as_ptr()) };
    for idx in 0..count {
        let dict =
            unsafe { ffi::CFArrayGetValueAtIndex(array.as_ptr(), idx) as ffi::CFDictionaryRef };
        if dict.is_null() {
            continue;
        }
        let number = unsafe { ffi::dict_get_i64(dict, "kCGWindowNumber") }.unwrap_or(0);
        let owner_pid = unsafe { ffi::dict_get_i64(dict, "kCGWindowOwnerPID") }.unwrap_or(0);
        if number == i64::from(wid) && owner_pid == i64::from(identity.pid) {
            if let Some(owner_name) = unsafe { ffi::dict_get_string(dict, "kCGWindowOwnerName") }
                && !owner_name.is_empty()
                && owner_name != identity.class_name
            {
                return false;
            }
            return true;
        }
    }
    false
}

pub fn bind_review(identity: &WindowIdentity) -> Result<u64, String> {
    let wid = validate_identity(identity)?;
    if !probe_window_alive(identity, wid) {
        revoke(identity.id);
        return Err("审阅窗口已变化".into());
    }

    let token = {
        let mut table = BOUND.lock().map_err(|_| "实例核验状态异常。")?;
        if let Some(existing) = table.get(&identity.id)
            && same_identity(&existing.identity, identity)
        {
            existing.token
        } else {
            let next = random_token();
            table.insert(
                identity.id,
                BoundWindow {
                    identity: identity.clone(),
                    token: next,
                },
            );
            next
        }
    };

    // 绑定后复核一次窗口存活状态，避免绑定期间窗口关闭或重建
    if !probe_window_alive(identity, wid) {
        revoke(identity.id);
        return Err("审阅窗口已变化".into());
    }
    Ok(token)
}

pub fn review_matches(identity: &WindowIdentity, instance: u64) -> bool {
    if instance == 0 {
        return false;
    }
    let Ok(wid) = validate_identity(identity) else {
        return false;
    };
    let matched = BOUND.lock().ok().is_some_and(|table| {
        table
            .get(&identity.id)
            .is_some_and(|b| b.token == instance && same_identity(&b.identity, identity))
    });
    if !matched {
        return false;
    }
    if !probe_window_alive(identity, wid) {
        revoke(identity.id);
        return false;
    }
    true
}

pub(crate) fn revoke(id: WindowId) {
    if let Ok(mut table) = BOUND.lock() {
        table.remove(&id);
    }
}

pub(crate) fn revoke_pid(pid: u32) {
    if let Ok(mut table) = BOUND.lock() {
        table.retain(|_, entry| entry.identity.pid != pid);
    }
}
