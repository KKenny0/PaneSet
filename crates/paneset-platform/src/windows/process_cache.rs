use std::collections::HashMap;
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};

/// Offset from Win32 FILETIME epoch (1601-01-01) to .NET ticks epoch (0001-01-01), matching
/// the legacy C# WindowTarget.Started representation.
const FILETIME_EPOCH_OFFSET: i64 = 504_911_232_000_000_000;
const STILL_ACTIVE: u32 = 259;

#[derive(Debug, Clone)]
pub struct CachedProcess {
    pub started_ticks: i64,
    pub app_name: String,
}

struct LiveProcessEntry {
    handle: usize,
    info: CachedProcess,
}

impl LiveProcessEntry {
    fn is_alive(&self) -> bool {
        let mut code: u32 = 0;
        unsafe { GetExitCodeProcess(self.handle as HANDLE, &mut code) != 0 && code == STILL_ACTIVE }
    }
}

impl Drop for LiveProcessEntry {
    fn drop(&mut self) {
        if self.handle != 0 {
            unsafe {
                CloseHandle(self.handle as HANDLE);
            }
        }
    }
}

/// PID identity cache backed by lightweight `PROCESS_QUERY_LIMITED_INFORMATION` handles.
/// Holding the handle lets us validate `GetExitCodeProcess == STILL_ACTIVE` in O(1) and evict
/// exited processes immediately so recycled PIDs never serve stale timestamps or app names.
#[derive(Default)]
pub struct ProcessCache {
    by_pid: Mutex<HashMap<u32, LiveProcessEntry>>,
}

impl ProcessCache {
    pub fn identity(&self, pid: u32) -> Option<CachedProcess> {
        {
            let mut guard = self.by_pid.lock().unwrap();
            if let Some(entry) = guard.get(&pid) {
                if entry.is_alive() {
                    return Some(entry.info.clone());
                }
                guard.remove(&pid);
            }
        }
        let entry = query_process(pid)?;
        let info = entry.info.clone();
        self.by_pid.lock().unwrap().insert(pid, entry);
        Some(info)
    }
}

fn query_process(pid: u32) -> Option<LiveProcessEntry> {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let mut creation = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut exit = creation;
    let mut kernel = creation;
    let mut user = creation;
    if unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) } == 0 {
        unsafe {
            CloseHandle(handle);
        }
        return None;
    }
    let raw = ((creation.dwHighDateTime as u64) << 32) | (creation.dwLowDateTime as u64);
    let started_ticks = (raw as i64).saturating_add(FILETIME_EPOCH_OFFSET);

    let mut buf = vec![0u16; 1024];
    let mut size = buf.len() as u32;
    let app_name =
        if unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size) } != 0 {
            let full = String::from_utf16_lossy(&buf[..size as usize]);
            let base = full.rsplit(['\\', '/']).next().unwrap_or(full.as_str());
            base.strip_suffix(".exe")
                .or_else(|| base.strip_suffix(".EXE"))
                .unwrap_or(base)
                .to_string()
        } else {
            format!("PID {pid}")
        };

    Some(LiveProcessEntry {
        handle: handle as usize,
        info: CachedProcess {
            started_ticks,
            app_name,
        },
    })
}
