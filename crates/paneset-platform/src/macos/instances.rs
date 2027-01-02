use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use paneset_protocol::{WindowId, WindowIdentity};

use super::ffi;
use crate::deterministic_instance_token;

struct BoundWindow {
    identity: WindowIdentity,
    token: u64,
}

struct InstanceTable {
    bound: BTreeMap<WindowId, BoundWindow>,
    revoked: BTreeSet<(WindowId, u64)>,
}

static INSTANCES: Mutex<InstanceTable> = Mutex::new(InstanceTable {
    bound: BTreeMap::new(),
    revoked: BTreeSet::new(),
});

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
    let token = deterministic_instance_token(identity);
    if !probe_window_alive(identity, wid) {
        revoke_token(identity.id, token);
        return Err("审阅窗口已变化".into());
    }

    {
        let mut table = INSTANCES.lock().map_err(|_| "实例核验状态异常。")?;
        table.revoked.remove(&(identity.id, token));
        table.bound.insert(
            identity.id,
            BoundWindow {
                identity: identity.clone(),
                token,
            },
        );
    }

    // Why: re-check liveness after recording in case the window closed mid-bind.
    if !probe_window_alive(identity, wid) {
        revoke_token(identity.id, token);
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
    if instance != deterministic_instance_token(identity) {
        return false;
    }
    let is_revoked = INSTANCES.lock().ok().is_none_or(|table| {
        if table.revoked.contains(&(identity.id, instance)) {
            return true;
        }
        if let Some(existing) = table.bound.get(&identity.id)
            && (!same_identity(&existing.identity, identity) || existing.token != instance)
        {
            return true;
        }
        false
    });
    if is_revoked {
        return false;
    }
    if !probe_window_alive(identity, wid) {
        revoke_token(identity.id, instance);
        return false;
    }
    true
}

fn revoke_token(id: WindowId, token: u64) {
    if let Ok(mut table) = INSTANCES.lock() {
        table.bound.remove(&id);
        table.revoked.insert((id, token));
    }
}

pub(crate) fn revoke(id: WindowId) {
    if let Ok(mut table) = INSTANCES.lock()
        && let Some(entry) = table.bound.remove(&id)
    {
        table.revoked.insert((id, entry.token));
    }
}

pub(crate) fn revoke_pid(pid: u32) {
    if let Ok(mut table) = INSTANCES.lock() {
        let doomed: Vec<(WindowId, u64)> = table
            .bound
            .iter()
            .filter(|(_, entry)| entry.identity.pid == pid)
            .map(|(id, entry)| (*id, entry.token))
            .collect();
        for (id, token) in doomed {
            table.bound.remove(&id);
            table.revoked.insert((id, token));
        }
    }
}
