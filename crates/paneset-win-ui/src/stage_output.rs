use paneset_platform::windows::stage::bound;
use paneset_protocol::{StagePhase, StageSource, StageStatus};
#[cfg(feature = "panels-preview")]
use std::sync::{Arc, Weak};
use std::{
    sync::mpsc::{Receiver, SyncSender, sync_channel},
    time::{Duration, Instant},
};
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PW_CLIENTONLY, PrintWindow};
use windows::Win32::{
    Foundation::{E_FAIL, HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::{
        Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute, DwmIsCompositionEnabled},
        Gdi::*,
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};
use windows::core::{Error, Result, w};

#[cfg(all(test, feature = "panels-preview"))]
#[path = "stage/panels/tests.rs"]
mod tests;

pub const TIMER: usize = 0xD006;
const WIDTH: i32 = 960;
const HEIGHT: i32 = 540;

struct ClientDc(HWND, HDC);
impl ClientDc {
    fn get(hwnd: HWND) -> Option<Self> {
        if hwnd.0.is_null() {
            return None;
        }
        let dc = unsafe { GetDC(Some(hwnd)) };
        if dc.is_invalid() {
            return None;
        }
        let client = Self(hwnd, dc);
        (unsafe { WindowFromDC(dc) } == hwnd).then_some(client)
    }
}

impl Drop for ClientDc {
    fn drop(&mut self) {
        unsafe {
            ReleaseDC(Some(self.0), self.1);
        }
    }
}

fn drawable(source: &StageSource, hwnd: HWND) -> bool {
    if !bound(source) {
        return false;
    }
    let mut cloaked = 0u32;
    let mut affinity = 0;
    unsafe {
        GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP.0 == 0
            && IsWindowVisible(hwnd).as_bool()
            && !IsIconic(hwnd).as_bool()
            && DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                (&raw mut cloaked).cast(),
                size_of::<u32>() as u32,
            )
            .is_ok()
            && cloaked == 0
            && !(GetWindowDisplayAffinity(hwnd, &mut affinity).is_ok() && affinity != 0)
    }
}

struct Rendered {
    bitmap: usize,
    size: (i32, i32),
    requested: Instant,
}

impl Drop for Rendered {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(HGDIOBJ(self.bitmap as *mut _));
        }
    }
}

struct MemoryDc(HDC, HGDIOBJ);
impl MemoryDc {
    fn select(dc: HDC, bitmap: usize) -> Option<Self> {
        unsafe {
            let mem = CreateCompatibleDC(Some(dc));
            if mem.is_invalid() {
                return None;
            }
            let prev = SelectObject(mem, HGDIOBJ(bitmap as *mut _));
            if prev.is_invalid() {
                let _ = DeleteDC(mem);
                return None;
            }
            Some(Self(mem, prev))
        }
    }
}
impl Drop for MemoryDc {
    fn drop(&mut self) {
        unsafe {
            let _ = SelectObject(self.0, self.1);
            let _ = DeleteDC(self.0);
        }
    }
}

fn responds(hwnd: HWND) -> bool {
    unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_NULL,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT,
            80,
            None,
        )
        .0 != 0
    }
}

fn render_client(
    source: &StageSource,
    requested: Instant,
    #[cfg(feature = "panels-preview")] destination: &FrameDestination,
) -> Option<Rendered> {
    let hwnd = HWND(source.identity.id.0 as usize as *mut _);
    if !drawable(source, hwnd) {
        return None;
    }
    let client = ClientDc::get(hwnd)?;
    let mut rect = RECT::default();
    unsafe {
        GetClientRect(hwnd, &mut rect).ok()?;
        let (w, h) = (rect.right, rect.bottom);
        if w <= 0 || h <= 0 || w.checked_mul(h)? > 4096 * 2160 {
            return None;
        }
        let bitmap = CreateCompatibleBitmap(client.1, w, h);
        if bitmap.is_invalid() {
            return None;
        }
        let frame = Rendered {
            bitmap: bitmap.0 as usize,
            size: (w, h),
            requested,
        };
        let mem = MemoryDc::select(client.1, frame.bitmap)?;
        PatBlt(mem.0, 0, 0, w, h, BLACKNESS).ok().ok()?;
        if !drawable(source, hwnd) {
            return None;
        }
        #[cfg(feature = "panels-preview")]
        if destination.strong_count() == 0 {
            return None;
        }
        PrintWindow(
            hwnd,
            mem.0,
            PRINT_WINDOW_FLAGS(PW_CLIENTONLY.0 | PW_RENDERFULLCONTENT),
        )
        .ok()
        .ok()?;
        GdiFlush().ok().ok()?;
        drop(mem);
        drawable(source, hwnd).then_some(frame)
    }
}

#[cfg(feature = "panels-preview")]
type FrameDestination = Weak<SyncSender<Option<Rendered>>>;
#[cfg(feature = "panels-preview")]
type CaptureRequest = (Instant, FrameDestination);
#[cfg(not(feature = "panels-preview"))]
type CaptureRequest = Instant;

// PrintWindow 同步等待目标进程。限制并发和帧龄，目标失去响应时控制栏仍可退出。
struct Capture {
    request: SyncSender<CaptureRequest>,
    #[cfg(feature = "panels-preview")]
    destination: Arc<SyncSender<Option<Rendered>>>,
    response: Receiver<Option<Rendered>>,
    last: Option<Rendered>,
}
impl Capture {
    fn start(source: StageSource) -> Result<Self> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static ACTIVE: AtomicUsize = AtomicUsize::new(0);
        if ACTIVE
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                (n < 4).then_some(n + 1)
            })
            .is_err()
        {
            return Err(Error::from_hresult(E_FAIL));
        }
        struct Lease;
        impl Drop for Lease {
            fn drop(&mut self) {
                ACTIVE.fetch_sub(1, Ordering::Relaxed);
            }
        }
        let lease = Lease;
        let (request, rx) = sync_channel::<CaptureRequest>(0);
        let (tx, response) = sync_channel(1);
        std::thread::Builder::new()
            .name("stage-client".into())
            .spawn(move || {
                let _lease = lease;
                let hwnd = HWND(source.identity.id.0 as usize as *mut _);
                while let Ok(t) = rx.recv() {
                    if drawable(&source, hwnd) && !responds(hwnd) {
                        continue;
                    }
                    #[cfg(feature = "panels-preview")]
                    {
                        let (requested, destination) = t;
                        if destination.strong_count() == 0 {
                            continue;
                        }
                        let frame = render_client(&source, requested, &destination);
                        if let Some(sender) = destination.upgrade() {
                            let _ = sender.try_send(frame);
                        }
                    }
                    #[cfg(not(feature = "panels-preview"))]
                    if tx.send(render_client(&source, t)).is_err() {
                        break;
                    }
                }
            })
            .map_err(|_| Error::from_hresult(E_FAIL))?;
        Ok(Self {
            request,
            #[cfg(feature = "panels-preview")]
            destination: Arc::new(tx),
            response,
            last: None,
        })
    }
    #[cfg(feature = "panels-preview")]
    fn discard(&mut self) {
        let (tx, rx) = sync_channel(1);
        self.destination = Arc::new(tx);
        self.response = rx;
        self.last = None;
    }

    fn frame(&mut self, dc: HDC, size: (i32, i32)) -> Option<MemoryDc> {
        while let Ok(frame) = self.response.try_recv() {
            self.last = frame
        }
        #[cfg(feature = "panels-preview")]
        let _ = self
            .request
            .try_send((Instant::now(), Arc::downgrade(&self.destination)));
        #[cfg(not(feature = "panels-preview"))]
        let _ = self.request.try_send(Instant::now());
        let frame = self.last.as_ref()?;
        if frame.size != size || frame.requested.elapsed() > Duration::from_millis(400) {
            self.last = None;
            return None;
        }
        MemoryDc::select(dc, frame.bitmap)
    }
}

fn paint_source(
    source: &StageSource,
    dest: HDC,
    tile: RECT,
    capture: Option<&mut Capture>,
) -> Result<()> {
    let hwnd = HWND(source.identity.id.0 as usize as *mut _);
    if !drawable(source, hwnd) {
        if let Some(capture) = capture {
            capture.last = None;
            while capture.response.try_recv().is_ok() {}
        }
        return Ok(());
    }
    let client;
    let mut rect = RECT::default();
    if unsafe { GetClientRect(hwnd, &mut rect) }.is_err() || rect.right <= 0 || rect.bottom <= 0 {
        return Ok(());
    }
    let rendered;
    let input = if let Some(capture) = capture {
        let Some(frame) = capture.frame(dest, (rect.right, rect.bottom)) else {
            return Ok(());
        };
        rendered = frame;
        rendered.0
    } else {
        let Some(dc) = ClientDc::get(hwnd) else {
            return Ok(());
        };
        client = dc;
        client.1
    };
    let (tw, th) = (tile.right - tile.left, tile.bottom - tile.top);
    let scale = (tw as f64 / rect.right as f64).min(th as f64 / rect.bottom as f64);
    let (dw, dh) = (
        (rect.right as f64 * scale).round() as i32,
        (rect.bottom as f64 * scale).round() as i32,
    );
    // 仅读取已绑定的客户区，不叠加其他窗口。发布前复核窗口实例。
    let copied = unsafe {
        StretchBlt(
            dest,
            tile.left + (tw - dw) / 2,
            tile.top + (th - dh) / 2,
            dw,
            dh,
            Some(input),
            0,
            0,
            rect.right,
            rect.bottom,
            SRCCOPY,
        )
    };
    if !copied.as_bool() || !drawable(source, hwnd) {
        unsafe {
            PatBlt(dest, tile.left, tile.top, tw, th, BLACKNESS).ok()?;
        }
    }
    Ok(())
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTCAPTION as isize),
        WM_CLOSE => {
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

#[cfg(feature = "panels-preview")]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Playback {
    Playing,
    Paused,
    AwaitingAuthorization,
}

pub struct Output {
    #[cfg(feature = "panels-preview")]
    playback: Playback,
    host: HWND,
    hwnd: HWND,
    sources: Vec<StageSource>,
    captures: std::collections::HashMap<u64, Capture>,
    dc: HDC,
    bitmap: HBITMAP,
    prev: HGDIOBJ,
    pub checked: std::time::Instant,
}

impl Output {
    pub fn new(host: HWND, status: &StageStatus) -> Result<Self> {
        let name = w!("PaneSetStageOutput");
        unsafe {
            if !DwmIsCompositionEnabled()?.as_bool() {
                return Err(Error::from_hresult(E_FAIL));
            }
            let instance = GetModuleHandleW(None)?;
            let _ = RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance.into(),
                lpszClassName: name,
                hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                ..Default::default()
            });
            let hwnd = CreateWindowExW(
                WS_EX_APPWINDOW,
                name,
                w!("PaneSet 演示输出"),
                WS_POPUP,
                48,
                160,
                WIDTH,
                HEIGHT,
                None,
                None,
                Some(instance.into()),
                None,
            )?;
            let mut out = Self {
                #[cfg(feature = "panels-preview")]
                playback: Playback::Playing,
                host,
                hwnd,
                sources: vec![],
                captures: Default::default(),
                dc: HDC::default(),
                bitmap: HBITMAP::default(),
                prev: HGDIOBJ::default(),
                checked: std::time::Instant::now(),
            };
            out.sync(status)?;
            let front = ClientDc::get(hwnd).ok_or_else(|| Error::from_hresult(E_FAIL))?;
            out.dc = CreateCompatibleDC(Some(front.1));
            out.bitmap = CreateCompatibleBitmap(front.1, WIDTH, HEIGHT);
            out.prev = SelectObject(out.dc, out.bitmap.into());
            if out.dc.is_invalid()
                || out.bitmap.is_invalid()
                || out.prev.is_invalid()
                || SetTimer(Some(host), TIMER, 33, None) == 0
            {
                return Err(Error::from_hresult(E_FAIL));
            }
            SetStretchBltMode(out.dc, HALFTONE);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            out.draw()?;
            Ok(out)
        }
    }
    pub fn sync(&mut self, status: &StageStatus) -> Result<()> {
        if status.phase != StagePhase::Active
            || status.allowed.is_empty()
            || (!self.sources.is_empty()
                && !self.sources.iter().any(|old| status.sources.contains(old)))
            || status.sources.len() != status.allowed.len()
            || status
                .sources
                .iter()
                .zip(&status.allowed)
                .any(|(s, id)| s.identity.id != *id || s.identity.pid == std::process::id())
        {
            return Err(Error::from_hresult(E_FAIL));
        }
        #[cfg(feature = "panels-preview")]
        {
            if self.playback != Playback::Playing && !status.sources.iter().all(bound) {
                return Err(Error::from_hresult(E_FAIL));
            }
            self.captures.retain(|token, _| {
                self.sources
                    .iter()
                    .any(|source| source.token == *token && status.sources.contains(source))
            });
            if self.paused() {
                self.sources.clone_from(&status.sources);
                self.checked = Instant::now();
                return Ok(());
            }
        }
        #[cfg(not(feature = "panels-preview"))]
        self.captures
            .retain(|token, _| status.sources.iter().any(|s| s.token == *token));
        for s in &status.sources {
            if s.identity.class_name == "Chrome_WidgetWin_1"
                && !self.captures.contains_key(&s.token)
            {
                self.captures.insert(s.token, Capture::start(s.clone())?);
            }
        }
        self.sources.clone_from(&status.sources);
        self.checked = std::time::Instant::now();
        #[cfg(feature = "panels-preview")]
        {
            self.playback = Playback::Playing;
        }
        Ok(())
    }

    #[cfg(feature = "panels-preview")]
    pub fn paused(&self) -> bool {
        self.playback == Playback::Paused
    }

    #[cfg(feature = "panels-preview")]
    pub fn set_paused(&mut self, value: bool) -> Result<()> {
        if value == self.paused() {
            return Ok(());
        }
        if !value {
            self.playback = Playback::AwaitingAuthorization;
            self.checked = Instant::now() - Duration::from_millis(250);
            return Ok(());
        }
        self.playback = Playback::Paused;
        let result = ClientDc::get(self.hwnd)
            .ok_or_else(|| Error::from_hresult(E_FAIL))
            .and_then(|front| Self::blackout(front.1, self.dc));
        if result.is_err() {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
        for capture in self.captures.values_mut() {
            capture.discard();
        }
        result
    }

    #[cfg(feature = "panels-preview")]
    fn blackout(front: HDC, back: HDC) -> Result<()> {
        unsafe {
            PatBlt(front, 0, 0, WIDTH, HEIGHT, BLACKNESS).ok()?;
            PatBlt(back, 0, 0, WIDTH, HEIGHT, BLACKNESS).ok()?;
            GdiFlush().ok()
        }
    }

    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }
    pub fn draw(&mut self) -> Result<()> {
        #[cfg(feature = "panels-preview")]
        if self.playback != Playback::Playing {
            return Ok(());
        }
        let cols = (self.sources.len() as f64).sqrt().ceil() as i32;
        let rows = (self.sources.len() as i32 + cols - 1) / cols;
        unsafe {
            PatBlt(self.dc, 0, 0, WIDTH, HEIGHT, BLACKNESS).ok()?;
        }
        for (i, source) in self.sources.iter().enumerate() {
            let col = i as i32 % cols;
            let row = i as i32 / cols;
            paint_source(
                source,
                self.dc,
                RECT {
                    left: col * WIDTH / cols,
                    right: (col + 1) * WIDTH / cols,
                    top: row * HEIGHT / rows,
                    bottom: (row + 1) * HEIGHT / rows,
                },
                self.captures.get_mut(&source.token),
            )?;
        }
        let front = ClientDc::get(self.hwnd).ok_or_else(|| Error::from_hresult(E_FAIL))?;
        unsafe { BitBlt(front.1, 0, 0, WIDTH, HEIGHT, Some(self.dc), 0, 0, SRCCOPY) }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.host), TIMER);
            let _ = DestroyWindow(self.hwnd);
            let _ = SelectObject(self.dc, self.prev);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}
