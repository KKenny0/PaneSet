use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, FILETIME, GetLastError, HANDLE,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, GetProcessTimes, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};

/// Offset from Win32 FILETIME epoch (1601-01-01) to .NET ticks epoch (0001-01-01), matching
/// the legacy C# WindowTarget.Started representation.
const FILETIME_EPOCH_OFFSET: i64 = 504_911_232_000_000_000;
const STILL_ACTIVE: u32 = 259;

#[derive(Debug, Clone)]
pub struct CachedProcess {
    pub started_ticks: i64,
    pub app_name: String,
    pub elevated: bool,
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

pub(super) fn stage_process(pid: u32) -> Option<CachedProcess> {
    let entry = query_process(pid)?;
    let elevated = query_token_elevated(entry.handle as HANDLE).ok()?;
    Some(CachedProcess {
        elevated,
        ..entry.info.clone()
    })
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

    let elevated = detect_process_elevated(handle);

    Some(LiveProcessEntry {
        handle: handle as usize,
        info: CachedProcess {
            started_ticks,
            app_name,
            elevated,
        },
    })
}

fn current_process_is_elevated() -> bool {
    static SELF_ELEVATED: OnceLock<bool> = OnceLock::new();
    *SELF_ELEVATED
        .get_or_init(|| query_token_elevated(unsafe { GetCurrentProcess() }).unwrap_or(false))
}

fn query_token_elevated(process_handle: HANDLE) -> Result<bool, u32> {
    let mut token: HANDLE = ptr::null_mut();
    if unsafe { OpenProcessToken(process_handle, TOKEN_QUERY, &mut token) } == 0 {
        return Err(unsafe { GetLastError() });
    }
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut returned: u32 = 0;
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast::<c_void>(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        )
    };
    let err = if ok == 0 {
        unsafe { GetLastError() }
    } else {
        0
    };
    unsafe {
        CloseHandle(token);
    }
    if ok == 0 {
        Err(err)
    } else {
        Ok(elevation.TokenIsElevated != 0)
    }
}

fn detect_process_elevated(process_handle: HANDLE) -> bool {
    match query_token_elevated(process_handle) {
        Ok(elevated) => elevated,
        Err(ERROR_ACCESS_DENIED) => !current_process_is_elevated(),
        Err(_) => false,
    }
}
