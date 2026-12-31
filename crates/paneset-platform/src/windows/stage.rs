use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use paneset_protocol::StageSource;
use paneset_protocol::{HiddenWindowRecord, HideMethod, WindowId, WindowIdentity, WindowInfo};
use windows_sys::Win32::Foundation::{GetLastError, HANDLE, HWND, SetLastError};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetPropW, GetWindowLongW, GetWindowThreadProcessId,
    IsWindow, IsWindowVisible, RemovePropW, SW_HIDE, SW_SHOWNA, SetPropW, ShowWindowAsync,
    WS_CAPTION, WS_CHILD, WS_EX_TOOLWINDOW, WS_MINIMIZE, WS_THICKFRAME, WS_VISIBLE,
};
use windows_sys::core::w;

use super::process_cache::stage_process;

const REVIEW: *const u16 = w!("PaneSet.Review.81c720da");
const MARKER: *const u16 = w!("PaneSet.Stage.8cf8798d-91e3-47a9-9096-9de9cf230121");
const READBACK_TIMEOUT: Duration = Duration::from_millis(250);

#[link(name = "bcrypt")]
unsafe extern "system" {
    fn BCryptGenRandom(algorithm: HANDLE, buffer: *mut u8, size: u32, flags: u32) -> i32;
}

fn random_token() -> Result<NonZeroUsize, String> {
    const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 2;
    let mut bytes = [0u8; size_of::<usize>()];
    loop {
        let status = unsafe {
            BCryptGenRandom(
                std::ptr::null_mut(),
                bytes.as_mut_ptr(),
                bytes.len() as u32,
                BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        };
        if status < 0 {
            return Err(format!("生成窗口标记失败（{status:#x}）。"));
        }
        if let Some(token) = NonZeroUsize::new(usize::from_ne_bytes(bytes)) {
            return Ok(token);
        }
    }
}

struct Target<'a> {
    hwnd: HWND,
    identity: &'a WindowIdentity,
    token: NonZeroUsize,
}

impl<'a> Target<'a> {
    fn new(identity: &'a WindowIdentity, token: NonZeroUsize) -> Result<Self, String> {
        let raw = usize::try_from(identity.id.0).map_err(|_| "窗口句柄超出范围。")?;
        if raw == 0
            || identity.generation == 0
            || identity.pid == 0
            || identity.thread_id == 0
            || identity.started_ticks <= 0
            || identity.class_name.is_empty()
            || identity.pid == std::process::id()
        {
            return Err("窗口身份无效。".into());
        }
        Ok(Self {
            hwnd: raw as HWND,
            identity,
            token,
        })
    }

    fn from_record(record: &'a HiddenWindowRecord) -> Result<Self, String> {
        let HideMethod::WinStage { identity, token } = &record.method else {
            return Err("隐藏方式与演示态不符。".into());
        };
        if record.window_id != identity.id || record.pid != identity.pid {
            return Err("恢复记录与窗口身份不符。".into());
        }
        let token = usize::try_from(*token)
            .ok()
            .and_then(NonZeroUsize::new)
            .ok_or("演示态令牌无效。")?;
        Self::new(identity, token)
    }

    fn matches(&self) -> Result<bool, String> {
        let mut pid = 0;
        let thread = unsafe { GetWindowThreadProcessId(self.hwnd, &mut pid) };
        if thread == 0 || pid == 0 {
            return Err("无法读取窗口所属线程或进程。".into());
        }
        if thread != self.identity.thread_id || pid != self.identity.pid {
            return Ok(false);
        }
        let mut class = [0u16; 512];
        let len = unsafe { GetClassNameW(self.hwnd, class.as_mut_ptr(), class.len() as i32) };
        if len <= 0 {
            return Err("无法读取窗口类名。".into());
        }
        if !class[..len as usize]
            .iter()
            .copied()
            .eq(self.identity.class_name.encode_utf16())
        {
            return Ok(false);
        }
        let process = stage_process(pid).ok_or("无法读取进程身份。")?;
        if process.started_ticks != self.identity.started_ticks {
            return Ok(false);
        }
        if process.elevated {
            return Err("目标窗口所属进程已提权。".into());
        }
        Ok(true)
    }

    fn property(&self, name: *const u16) -> Result<Option<NonZeroUsize>, String> {
        unsafe { SetLastError(0) };
        let value = unsafe { GetPropW(self.hwnd, name) };
        let error = unsafe { GetLastError() };
        if value.is_null()
            && error != 0
            && error != windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND
        {
            return Err(format!("读取窗口标记失败（{error}）。"));
        }
        Ok(NonZeroUsize::new(value as usize))
    }

    fn candidate(&self) -> Result<(), String> {
        if !self.matches()? {
            return Err("窗口身份已变化。".into());
        }
        let style = unsafe { GetWindowLongW(self.hwnd, GWL_STYLE) } as u32;
        unsafe { SetLastError(0) };
        let ex_style = unsafe { GetWindowLongW(self.hwnd, GWL_EXSTYLE) } as u32;
        if ex_style == 0 && unsafe { GetLastError() } != 0 {
            return Err("无法读取窗口扩展样式。".into());
        }
        if style & (WS_CHILD | WS_MINIMIZE) != 0
            || (style & WS_THICKFRAME == 0 && style & WS_CAPTION != WS_CAPTION)
            || ex_style & WS_EX_TOOLWINDOW != 0
            || unsafe { IsWindowVisible(self.hwnd) } == 0
        {
            return Err("窗口已不符合演示态候选条件。".into());
        }
        let mut cloaked = 0u32;
        let hr = unsafe {
            DwmGetWindowAttribute(
                self.hwnd,
                DWMWA_CLOAKED as u32,
                std::ptr::from_mut(&mut cloaked).cast(),
                size_of::<u32>() as u32,
            )
        };
        if hr != 0 || cloaked != 0 {
            return Err("窗口已被系统隐藏或无法读取显示状态。".into());
        }
        if self.property(MARKER)?.is_some() {
            return Err("窗口已有演示态标记。".into());
        }
        Ok(())
    }

    fn owns_window(&self) -> Result<bool, String> {
        Ok(self.matches()? && self.property(MARKER)? == Some(self.token))
    }

    fn change_visibility(&self, visible: bool) -> Result<(), String> {
        let command = if visible { SW_SHOWNA } else { SW_HIDE };
        if !self.owns_window()? {
            return Err("窗口身份或演示态标记已变化。".into());
        }
        if !visible && unsafe { IsWindowVisible(self.hwnd) == 0 } {
            return Err("提交隐藏请求前窗口已不可见。".into());
        }
        if unsafe { ShowWindowAsync(self.hwnd, command) } == 0 {
            return Err("提交窗口显示状态变更失败。".into());
        }
        let deadline = Instant::now() + READBACK_TIMEOUT;
        loop {
            let style = unsafe { GetWindowLongW(self.hwnd, GWL_STYLE) } as u32;
            if style == 0 {
                return Err("无法读取窗口样式。".into());
            }
            if (style & WS_VISIBLE != 0) == visible
                && (unsafe { IsWindowVisible(self.hwnd) } != 0) == visible
            {
                if !self.owns_window()? {
                    return Err("读回时窗口身份或演示态标记已变化。".into());
                }
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err("等待窗口显示状态变更超时。".into());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn restore(&self) -> Result<bool, String> {
        if unsafe { IsWindow(self.hwnd) } == 0 {
            return Ok(true);
        }
        let marker = self.property(MARKER)?;
        if marker != Some(self.token) {
            return Ok(!self.matches()? || unsafe { IsWindowVisible(self.hwnd) } != 0);
        }
        if !self.matches()? {
            return Ok(false);
        }
        // 隐藏请求可能仍在目标线程的队列中，即使窗口当前可见也要排入回显请求。
        self.change_visibility(true)?;
        let removed = unsafe { RemovePropW(self.hwnd, MARKER) };
        Ok(removed as usize == self.token.get())
    }
}

const SOURCE: *const u16 = w!("PaneSet.Stage.Source.7b82e1ec");

pub fn bind_review(identity: &WindowIdentity) -> Result<u64, String> {
    let target = Target::new(identity, random_token()?)?;
    if !target.matches()? {
        return Err("审阅窗口已变化".into());
    }
    let instance = match target.property(REVIEW)? {
        Some(existing) => existing,
        None => {
            if unsafe { SetPropW(target.hwnd, REVIEW, target.token.get() as HANDLE) } == 0 {
                return Err("无法绑定审阅窗口".into());
            }
            target.token
        }
    };
    if !target.matches()? || target.property(REVIEW)? != Some(instance) {
        return Err("审阅窗口已变化".into());
    }
    Ok(instance.get() as u64)
}

pub fn review_matches(identity: &WindowIdentity, instance: u64) -> bool {
    let Some(token) = usize::try_from(instance).ok().and_then(NonZeroUsize::new) else {
        return false;
    };
    Target::new(identity, token).is_ok_and(|target| {
        target.matches() == Ok(true) && target.property(REVIEW) == Ok(Some(token))
    })
}

pub fn bind_source(identity: WindowIdentity) -> Result<StageSource, String> {
    let token = random_token()?;
    let target = Target::new(&identity, token)?;
    if !target.matches()? || unsafe { SetPropW(target.hwnd, SOURCE, token.get() as HANDLE) } == 0 {
        return Err("无法绑定演示输出窗口".into());
    }
    Ok(StageSource {
        identity,
        token: token.get() as u64,
    })
}

pub fn bound(source: &StageSource) -> bool {
    let hwnd = source.identity.id.0 as usize as HWND;
    let mut pid = 0;
    let thread = unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    source.token != 0
        && thread != 0
        && thread == source.identity.thread_id
        && pid == source.identity.pid
        && unsafe { GetPropW(hwnd, SOURCE) } as usize as u64 == source.token
}

pub fn unbind_source(source: &StageSource) {
    if bound(source) {
        unsafe { RemovePropW(source.identity.id.0 as usize as HWND, SOURCE) };
    }
}

pub fn prepare(window: &WindowInfo) -> Result<HiddenWindowRecord, String> {
    if window.minimized || window.elevated || window.hidden_by_paneset {
        return Err("窗口已最小化、已提权或已隐藏。".into());
    }
    let target = Target::new(&window.identity, random_token()?)?;
    target.candidate()?;
    Ok(HiddenWindowRecord {
        window_id: window.identity.id,
        pid: window.identity.pid,
        restore_bounds: None,
        method: HideMethod::WinStage {
            identity: window.identity.clone(),
            token: target.token.get() as u64,
        },
    })
}

pub fn hide(record: &HiddenWindowRecord) -> Result<(), String> {
    let target = Target::from_record(record)?;
    target.candidate()?;
    if unsafe { SetPropW(target.hwnd, MARKER, target.token.get() as HANDLE) } == 0 {
        return Err(format!("设置演示态标记失败（{}）。", unsafe {
            GetLastError()
        }));
    }
    target.change_visibility(false)?;
    REHIDE
        .lock()
        .unwrap()
        .insert(record.window_id, record.clone());
    Ok(())
}

pub fn exists(id: paneset_protocol::WindowId) -> bool {
    unsafe { IsWindow(id.0 as usize as HWND) != 0 }
}

// 与放行和退出串行化，避免回显后再收到旧的隐藏请求。
static REHIDE: Mutex<BTreeMap<WindowId, HiddenWindowRecord>> = Mutex::new(BTreeMap::new());

pub fn stop_rehiding() {
    REHIDE.lock().unwrap().clear();
}

pub(super) fn forget(id: WindowId) {
    if let Ok(mut records) = REHIDE.lock() {
        records.remove(&id);
    }
}

pub(super) fn on_show(id: WindowId) {
    let Ok(records) = REHIDE.lock() else { return };
    let Some(record) = records.get(&id) else {
        return;
    };
    let Ok(target) = Target::from_record(record) else {
        return;
    };
    if unsafe { IsWindowVisible(target.hwnd) } != 0
        && unsafe { GetWindowLongW(target.hwnd, GWL_STYLE) } as u32 & WS_MINIMIZE == 0
        && target.owns_window().unwrap_or(false)
    {
        // 不阻塞 WinEvent 线程。常规事件处理仍会读回状态并重试。
        unsafe { ShowWindowAsync(target.hwnd, SW_HIDE) };
    }
}

pub fn rehide(record: &HiddenWindowRecord) -> Result<(), String> {
    let target = Target::from_record(record)?;
    target.change_visibility(false).or_else(|error| {
        // 枚举结束后，WinEvent 线程先前提交的隐藏操作可能已生效。
        if unsafe { IsWindowVisible(target.hwnd) } == 0 && target.owns_window()? {
            Ok(())
        } else {
            Err(error)
        }
    })
}

pub fn release(record: &HiddenWindowRecord) -> bool {
    let Ok(target) = Target::from_record(record) else {
        return false;
    };
    if !target.owns_window().unwrap_or(false) {
        return false;
    }
    forget(record.window_id);
    target.restore().unwrap_or(false)
        && target.matches().unwrap_or(false)
        && unsafe { IsWindowVisible(target.hwnd) != 0 }
}

pub fn restore(record: &HiddenWindowRecord) -> bool {
    let Ok(target) = Target::from_record(record) else {
        return false;
    };
    target.restore().unwrap_or(false) || (unsafe { IsWindow(target.hwnd) == 0 })
}
