use std::collections::{HashMap, HashSet};
use std::{
    sync::mpsc::{Receiver, Sender, channel},
    time::Instant,
};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::WindowsAndMessaging::PostMessageW,
};

use paneset_protocol::WindowId;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_RECTSOURCE,
    DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE, DwmQueryThumbnailSourceSize,
    DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};
use windows::core::BOOL;

use crate::layout_box::PxRect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThumbnailSlot {
    pub window_id: WindowId,
    pub slot_px: PxRect,
    pub viewport_px: PxRect,
}

pub const WM_SCROLL_READY: u32 = 0x8000 + 0x7e;

#[cfg(feature = "dwm-profile")]
#[derive(Clone, Copy, Default, Debug)]
pub struct CallTime {
    pub count: u32,
    pub total_us: f64,
    pub max_us: f64,
    pub slowest_cycles: Option<u64>,
}

#[cfg(feature = "dwm-profile")]
#[derive(Clone, Copy, Default, Debug)]
pub struct ThumbnailTiming {
    pub queue_us: f64,
    pub delivery_us: f64,
    pub end_draw_us: u128,
    pub present_us: u128,
    pub register: CallTime,
    pub query: CallTime,
    pub update: CallTime,
    pub hide: CallTime,
    pub unregister: CallTime,
    pub previous_cleanup: CallTime,
    pub deferred: usize,
    pub previous_cleanup_failed: bool,
}

#[cfg(feature = "dwm-profile")]
fn thread_cycles() -> Option<u64> {
    use windows::Win32::System::{
        Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime,
    };
    let mut cycles = 0;
    unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut cycles) }.ok()?;
    Some(cycles)
}

macro_rules! timed {
    ($metric:expr, $call:expr) => {{
        #[cfg(feature = "dwm-profile")]
        let before = thread_cycles();
        #[cfg(feature = "dwm-profile")]
        let start = Instant::now();
        let result = $call;
        #[cfg(feature = "dwm-profile")]
        {
            let us = start.elapsed().as_secs_f64() * 1e6;
            let metric = &mut $metric;
            metric.count += 1;
            metric.total_us += us;
            if us >= metric.max_us {
                metric.max_us = us;
                metric.slowest_cycles = before.and_then(|c| thread_cycles()?.checked_sub(c));
            }
        }
        result
    }};
}

enum Request {
    Shutdown,
    Sync {
        slots: Vec<ThumbnailSlot>,
        offset: Option<f32>,
        generation: u64,
        #[cfg(feature = "dwm-profile")]
        submitted: Instant,
    },
    Refresh,
    Clear,
}
pub struct Ready {
    generation: u64,
    pub offset: Option<f32>,
    pub available: HashSet<WindowId>,
    pub elapsed_ms: f64,
    #[cfg(feature = "dwm-profile")]
    timing: (Instant, ThumbnailTiming),
}
pub struct ThumbnailRenderer {
    worker: Option<std::thread::JoinHandle<()>>,
    send: Sender<Request>,
    receive: Receiver<Ready>,
    scrolling: Option<f32>,
    count: usize,
    #[cfg(feature = "dwm-profile")]
    pub last_timing: ThumbnailTiming,
    generation: u64,
}
impl ThumbnailRenderer {
    fn submit(&self, mut slots: Vec<ThumbnailSlot>, offset: Option<f32>) -> bool {
        // Keep one preview height on either side for quick scroll reversals.
        slots.retain(|slot| {
            let margin = slot.slot_px.height();
            slot.slot_px.bottom > slot.viewport_px.top - margin
                && slot.slot_px.top < slot.viewport_px.bottom + margin
        });
        self.send
            .send(Request::Sync {
                slots,
                offset,
                generation: self.generation,
                #[cfg(feature = "dwm-profile")]
                submitted: Instant::now(),
            })
            .is_ok()
    }

    pub fn new(hwnd: HWND) -> windows::core::Result<Self> {
        let (send, requests) = channel();
        let (results, receive) = channel();
        let raw = hwnd.0 as usize;
        let worker = std::thread::Builder::new()
            .name("paneset-dwm".into())
            .spawn(move || {
                let hwnd = HWND(raw as *mut _);
                let mut pool = ThumbnailPool::new(hwnd);
                #[cfg(feature = "dwm-profile")]
                let mut previous_cleanup = CallTime::default();
                #[cfg(feature = "dwm-profile")]
                let mut previous_cleanup_failed = false;
                for request in requests {
                    match request {
                        Request::Shutdown => break,
                        Request::Clear => pool.clear(),
                        Request::Refresh => pool.invalidate_sizes(),
                        Request::Sync {
                            slots,
                            offset,
                            generation,
                            #[cfg(feature = "dwm-profile")]
                            submitted,
                        } => {
                            #[cfg(feature = "dwm-profile")]
                            {
                                pool.timing = ThumbnailTiming::default();
                            }
                            let start = Instant::now();
                            let (available, deferred) = pool.prepare(&slots, offset.is_some());
                            let elapsed_ms = start.elapsed().as_secs_f64() * 1000.;
                            #[cfg(feature = "dwm-profile")]
                            let active = available.len();
                            if results
                                .send(Ready {
                                    generation,
                                    offset,
                                    available,
                                    elapsed_ms,
                                    #[cfg(feature = "dwm-profile")]
                                    timing: (
                                        Instant::now(),
                                        ThumbnailTiming {
                                            queue_us: start.duration_since(submitted).as_secs_f64()
                                                * 1e6,
                                            previous_cleanup,
                                            previous_cleanup_failed,
                                            deferred: deferred.len(),
                                            ..pool.timing
                                        },
                                    ),
                                })
                                .is_err()
                            {
                                break;
                            }
                            if offset.is_some() {
                                unsafe {
                                    let _ = PostMessageW(
                                        Some(hwnd),
                                        WM_SCROLL_READY,
                                        WPARAM(0),
                                        LPARAM(0),
                                    );
                                }
                            }
                            #[cfg(feature = "dwm-profile")]
                            {
                                pool.timing.unregister = CallTime::default();
                                previous_cleanup_failed = false;
                            }
                            for id in deferred {
                                let _released = pool.unregister_one(id);
                                #[cfg(feature = "dwm-profile")]
                                {
                                    previous_cleanup_failed |= !_released;
                                }
                            }
                            #[cfg(feature = "dwm-profile")]
                            {
                                previous_cleanup = pool.timing.unregister;
                                assert_eq!(pool.active_count(), active);
                            }
                        }
                    }
                }
            })
            .map_err(|e| {
                windows::core::Error::new(
                    windows::core::HRESULT(0x80004005u32 as i32),
                    e.to_string(),
                )
            })?;
        Ok(Self {
            worker: Some(worker),
            send,
            receive,
            scrolling: None,
            count: 0,
            #[cfg(feature = "dwm-profile")]
            last_timing: ThumbnailTiming::default(),
            generation: 0,
        })
    }
    pub fn shutdown(&mut self) {
        if let Some(worker) = self.worker.take() {
            let _ = self.send.send(Request::Shutdown);
            let _ = worker.join();
        }
    }
    pub fn active_count(&self) -> usize {
        self.count
    }
    pub fn scrolling(&self) -> Option<f32> {
        self.scrolling
    }
    pub fn scroll(&mut self, slots: Vec<ThumbnailSlot>, offset: f32) -> bool {
        debug_assert!(self.scrolling.is_none());
        if !self.submit(slots, Some(offset)) {
            return false;
        }
        self.scrolling = Some(offset);
        true
    }
    pub fn ready(&mut self) -> Option<Ready> {
        self.scrolling?;
        let result = self
            .receive
            .try_iter()
            .find(|frame| frame.generation == self.generation)?;
        self.scrolling = None;
        self.count = result.available.len();
        #[cfg(feature = "dwm-profile")]
        {
            self.last_timing = ThumbnailTiming {
                delivery_us: result.timing.0.elapsed().as_secs_f64() * 1e6,
                ..result.timing.1
            };
        }
        Some(result)
    }
    pub(crate) fn sync(&mut self, slots: Vec<ThumbnailSlot>) -> Option<Ready> {
        self.scrolling = None;
        self.count = 0;
        if !self.submit(slots, None) {
            return None;
        }
        while let Ok(result) = self.receive.recv() {
            if result.offset.is_none() {
                self.count = result.available.len();
                return Some(result);
            }
        }
        None
    }

    pub fn invalidate_sizes(&self) {
        let _ = self.send.send(Request::Refresh);
    }
    pub fn clear(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.scrolling = None;
        self.count = 0;
        let _ = self.send.send(Request::Clear);
    }
}

/// Manages `HTHUMBNAIL` handles attached to one destination HWND, clipping scrolled slots
/// against the viewport and unregistering every handle on removal, hide, or drop.
pub struct ThumbnailPool {
    #[cfg(feature = "dwm-profile")]
    timing: ThumbnailTiming,
    dest_hwnd: HWND,
    entries: HashMap<WindowId, isize>,
    sizes: HashMap<WindowId, (i32, i32)>,
    positions: HashMap<WindowId, (RECT, RECT)>,
}

impl ThumbnailPool {
    pub fn new(dest_hwnd: HWND) -> Self {
        Self {
            #[cfg(feature = "dwm-profile")]
            timing: ThumbnailTiming::default(),
            dest_hwnd,
            entries: HashMap::new(),
            sizes: HashMap::new(),
            positions: HashMap::new(),
        }
    }

    pub fn active_count(&self) -> usize {
        self.entries.len()
    }

    /// Synchronizes live DWM thumbnails against the currently laid-out slots and returns the
    /// set of windows that have a valid registered thumbnail (visible or scrolled off-screen).
    pub fn sync(&mut self, slots: &[ThumbnailSlot]) -> HashSet<WindowId> {
        self.prepare(slots, false).0
    }

    fn prepare(
        &mut self,
        slots: &[ThumbnailSlot],
        defer_hidden: bool,
    ) -> (HashSet<WindowId>, Vec<WindowId>) {
        let wanted: HashSet<WindowId> = slots.iter().map(|s| s.window_id).collect();
        let mut stale: Vec<WindowId> = self
            .entries
            .keys()
            .copied()
            .filter(|id| !wanted.contains(id))
            .collect();
        // Visible thumbnails must disappear before the HUD paints the new layout.
        stale.retain(|&id| {
            if defer_hidden && !self.positions.contains_key(&id) {
                return true;
            }
            self.unregister_one(id);
            false
        });

        let mut available = HashSet::with_capacity(slots.len());
        for slot in slots {
            if self.update_slot(*slot) {
                available.insert(slot.window_id);
            }
        }
        (available, stale)
    }

    pub fn invalidate_sizes(&mut self) {
        self.sizes.clear();
    }
    pub fn clear(&mut self) {
        self.sizes.clear();
        self.positions.clear();
        let handles: Vec<isize> = self.entries.drain().map(|(_, h)| h).collect();
        for handle in handles {
            unsafe {
                let _ = timed!(self.timing.unregister, DwmUnregisterThumbnail(handle));
            }
        }
    }

    fn unregister_one(&mut self, id: WindowId) -> bool {
        self.sizes.remove(&id);
        self.positions.remove(&id);
        let Some(handle) = self.entries.remove(&id) else {
            return false;
        };
        unsafe { timed!(self.timing.unregister, DwmUnregisterThumbnail(handle)).is_ok() }
    }

    fn hide(&mut self, id: WindowId) -> bool {
        let Some(&handle) = self.entries.get(&id) else {
            return false;
        };
        if self.positions.remove(&id).is_none() {
            return true;
        }
        if unsafe {
            timed!(
                self.timing.hide,
                DwmUpdateThumbnailProperties(handle, &hidden_props())
            )
        }
        .is_err()
        {
            self.unregister_one(id);
            return false;
        }
        true
    }

    fn update_slot(&mut self, slot: ThumbnailSlot) -> bool {
        let src_hwnd = HWND(slot.window_id.0 as usize as *mut core::ffi::c_void);
        if src_hwnd.0.is_null() || src_hwnd == self.dest_hwnd {
            return false;
        }

        if slot.slot_px.intersect(slot.viewport_px).is_none() {
            self.sizes.remove(&slot.window_id);
            return self.hide(slot.window_id);
        }
        let handle = match self.entries.get(&slot.window_id).copied() {
            Some(existing) => existing,
            None => match unsafe {
                timed!(
                    self.timing.register,
                    DwmRegisterThumbnail(self.dest_hwnd, src_hwnd)
                )
            } {
                Ok(h) if h != 0 => {
                    self.entries.insert(slot.window_id, h);
                    h
                }
                _ => return false,
            },
        };

        let (w, h) = if let Some(&size) = self.sizes.get(&slot.window_id) {
            size
        } else {
            let Ok(size) =
                (unsafe { timed!(self.timing.query, DwmQueryThumbnailSourceSize(handle)) })
            else {
                self.unregister_one(slot.window_id);
                return false;
            };
            if size.cx <= 0 || size.cy <= 0 {
                self.unregister_one(slot.window_id);
                return false;
            }
            self.sizes.insert(slot.window_id, (size.cx, size.cy));
            (size.cx, size.cy)
        };
        let mut props = build_thumbnail_props(slot, w, h);
        if !props.fVisible.as_bool() {
            return self.hide(slot.window_id);
        }
        let rects = (props.rcDestination, props.rcSource);
        if let Some(previous) = self.positions.insert(slot.window_id, rects) {
            props.dwFlags = changed_rects(previous, rects);
            if props.dwFlags == 0 {
                return true;
            }
        }
        if unsafe {
            timed!(
                self.timing.update,
                DwmUpdateThumbnailProperties(handle, &props)
            )
        }
        .is_err()
        {
            self.unregister_one(slot.window_id);
            return false;
        }
        true
    }
}

impl Drop for ThumbnailPool {
    fn drop(&mut self) {
        self.clear();
    }
}

fn changed_rects(previous: (RECT, RECT), current: (RECT, RECT)) -> u32 {
    let mut flags = 0;
    if previous.0 != current.0 {
        flags |= DWM_TNP_RECTDESTINATION;
    }
    if previous.1 != current.1 {
        flags |= DWM_TNP_RECTSOURCE;
    }
    flags
}

fn build_thumbnail_props(slot: ThumbnailSlot, src_w: i32, src_h: i32) -> DWM_THUMBNAIL_PROPERTIES {
    let slot_w = slot.slot_px.width() as f64;
    let slot_h = slot.slot_px.height() as f64;
    if slot_w < 1.0 || slot_h < 1.0 {
        return hidden_props();
    }

    let scale = (slot_w / src_w as f64).min(slot_h / src_h as f64);
    let dst_w = src_w as f64 * scale;
    let dst_h = src_h as f64 * scale;
    let dst_x = slot.slot_px.left as f64 + (slot_w - dst_w) * 0.5;
    let dst_y = slot.slot_px.top as f64 + (slot_h - dst_h) * 0.5;

    let dest = PxRect {
        left: dst_x.round() as i32,
        top: dst_y.round() as i32,
        right: (dst_x + dst_w).round() as i32,
        bottom: (dst_y + dst_h).round() as i32,
    };

    let Some(clipped) = dest.intersect(slot.viewport_px) else {
        return hidden_props();
    };
    if clipped.width() < 1 || clipped.height() < 1 {
        return hidden_props();
    }

    let src_left = ((clipped.left as f64 - dst_x) / scale)
        .round()
        .clamp(0.0, src_w as f64) as i32;
    let src_top = ((clipped.top as f64 - dst_y) / scale)
        .round()
        .clamp(0.0, src_h as f64) as i32;
    let src_right = ((clipped.right as f64 - dst_x) / scale)
        .round()
        .clamp(0.0, src_w as f64) as i32;
    let src_bottom = ((clipped.bottom as f64 - dst_y) / scale)
        .round()
        .clamp(0.0, src_h as f64) as i32;

    if src_right <= src_left || src_bottom <= src_top {
        return hidden_props();
    }

    DWM_THUMBNAIL_PROPERTIES {
        dwFlags: DWM_TNP_RECTDESTINATION
            | DWM_TNP_RECTSOURCE
            | DWM_TNP_OPACITY
            | DWM_TNP_VISIBLE
            | DWM_TNP_SOURCECLIENTAREAONLY,
        rcDestination: RECT {
            left: clipped.left,
            top: clipped.top,
            right: clipped.right,
            bottom: clipped.bottom,
        },
        rcSource: RECT {
            left: src_left,
            top: src_top,
            right: src_right,
            bottom: src_bottom,
        },
        opacity: 255,
        fVisible: BOOL(1),
        fSourceClientAreaOnly: BOOL(0),
    }
}

fn hidden_props() -> DWM_THUMBNAIL_PROPERTIES {
    DWM_THUMBNAIL_PROPERTIES {
        dwFlags: DWM_TNP_VISIBLE,
        fVisible: BOOL(0),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnail_props_clips_scrolled_card_and_hides_offscreen() {
        let viewport = PxRect {
            left: 20,
            top: 80,
            right: 700,
            bottom: 500,
        };
        let half_clipped = ThumbnailSlot {
            window_id: WindowId(1),
            slot_px: PxRect {
                left: 30,
                top: 40,
                right: 230,
                bottom: 140,
            },
            viewport_px: viewport,
        };
        let props = build_thumbnail_props(half_clipped, 1000, 500);
        let visible = props.fVisible;
        let dst = props.rcDestination;
        let src = props.rcSource;
        assert!(visible.as_bool());
        assert_eq!(dst.top, 80);
        assert_eq!(dst.bottom, 140);
        assert_eq!(src.top, 200);
        assert_eq!(src.bottom, 500);
        let same = (dst, src);
        let moved = RECT {
            top: dst.top + 1,
            bottom: dst.bottom + 1,
            ..dst
        };
        let clipped = RECT {
            top: src.top + 1,
            ..src
        };
        assert_eq!(changed_rects(same, same), 0);
        assert_eq!(changed_rects(same, (moved, src)), DWM_TNP_RECTDESTINATION);
        assert_eq!(changed_rects(same, (dst, clipped)), DWM_TNP_RECTSOURCE);
        assert_eq!(
            changed_rects(same, (moved, clipped)),
            DWM_TNP_RECTSOURCE | DWM_TNP_RECTDESTINATION
        );

        let offscreen = ThumbnailSlot {
            window_id: WindowId(2),
            slot_px: PxRect {
                left: 30,
                top: 520,
                right: 230,
                bottom: 620,
            },
            viewport_px: viewport,
        };
        let hidden = build_thumbnail_props(offscreen, 1000, 500);
        let hidden_vis = hidden.fVisible;
        assert!(!hidden_vis.as_bool());
    }
}
