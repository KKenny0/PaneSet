use crate::layout_box::DipRect;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            KillTimer, SPI_GETCLIENTAREAANIMATION, SetTimer, SystemParametersInfoW,
        },
    },
    core::BOOL,
};

pub const TIMER: usize = 0xC501;
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Track {
    Scope,
    Display,
    Layout,
    Toggle(usize),
    Preview(u64),
    Nav,
    Hover,
    Theme,
    Feedback(usize),
    Badge(u64),
    Page,
    Notice,
    Recording(usize),
    Count(usize),
    Commit,
}

struct Slide {
    start: Instant,
    from: DipRect,
    to: DipRect,
    last: Instant,
}
impl Slide {
    fn sample(&self, now: Instant, ms: f32) -> DipRect {
        let t = now.duration_since(self.start).as_secs_f32() * 1000.0 / ms;
        if t >= 1.0 {
            return self.to;
        }
        let u = ease(t);
        let (a, b) = (self.from, self.to);
        DipRect::new(
            a.x + (b.x - a.x) * u,
            a.y + (b.y - a.y) * u,
            a.w + (b.w - a.w) * u,
            a.h + (b.h - a.h) * u,
        )
    }
}
#[cfg(feature = "panels-preview")]
pub(crate) fn ease(x: f32) -> f32 {
    use crate::panels::paneset_tokens::motion::EASE_OUT;
    let cubic = |t: f32, a: f64, b: f64| {
        let u = 1.0 - t;
        3.0 * u * t * (u * a as f32 + t * b as f32) + t * t * t
    };
    let [x1, y1, x2, y2] = EASE_OUT;
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..12 {
        let t = (lo + hi) * 0.5;
        if cubic(t, x1, x2) < x {
            lo = t;
        } else {
            hi = t;
        }
    }
    cubic(hi, y1, y2)
}
#[cfg(not(feature = "panels-preview"))]
pub(crate) fn ease(x: f32) -> f32 {
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..12 {
        let t = (lo + hi) * 0.5;
        let v = 1. - t;
        if 0.6 * v * v * t + 0.72 * v * t * t + t * t * t < x {
            lo = t
        } else {
            hi = t
        }
    }
    let v = 1. - hi;
    1. - v * v * (v + 0.72 * hi)
}

pub struct Motion {
    hwnd: HWND,
    tracks: HashMap<Track, Slide>,
    now: Instant,
    enabled: bool,
    active: bool,
    scheduled: bool,
    changes: HashMap<Track, u64>,
    checked: Option<Instant>,
}
impl Motion {
    pub fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            tracks: HashMap::new(),
            now: Instant::now(),
            enabled: false,
            active: false,
            scheduled: false,
            changes: HashMap::new(),
            checked: None,
        }
    }
    pub fn begin(&mut self) {
        self.now = Instant::now();
        self.active = false;
        if self
            .checked
            .is_some_and(|t| self.now.duration_since(t) < Duration::from_millis(250))
        {
            return;
        }
        self.checked = Some(self.now);
        let mut enabled = BOOL::default();
        self.enabled = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some((&mut enabled as *mut BOOL).cast()),
                Default::default(),
            )
            .is_ok()
        } && enabled.as_bool();
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn value(&mut self, key: Track, v: f32) -> f32 {
        self.rect(key, DipRect::new(v, 0., 0., 0.)).x
    }
    pub fn change(&mut self, key: Track, index: u64) -> f32 {
        if self
            .changes
            .insert(key, index)
            .is_some_and(|old| old != index)
            && self.enabled
        {
            let start = DipRect::new(0.55, 0., 0., 0.);
            self.tracks.insert(
                key,
                Slide {
                    start: self.now,
                    from: start,
                    to: start,
                    last: self.now,
                },
            );
        }
        self.value(key, 1.)
    }
    pub fn rect(&mut self, key: Track, to: DipRect) -> DipRect {
        let now = self.now;
        #[cfg(feature = "panels-preview")]
        let ms = {
            use crate::panels::paneset_tokens::motion::*;
            match key {
                Track::Hover | Track::Feedback(_) | Track::Badge(_) => TIME_FAST as f32,
                Track::Preview(_) => TIME_LINK as f32,
                _ => TIME_SHIFT as f32,
            }
        };
        #[cfg(all(feature = "paper-ui", not(feature = "panels-preview")))]
        let ms = crate::paper::windows::duration_ms(key, false) as f32;
        #[cfg(not(feature = "paper-ui"))]
        let ms = match key {
            Track::Hover | Track::Feedback(_) | Track::Badge(_) => 110.,
            Track::Preview(_) => 220.,
            _ => 165.,
        };
        let slide = self.tracks.entry(key).or_insert(Slide {
            start: now,
            from: to,
            to,
            last: now,
        });
        if !self.enabled || now.duration_since(slide.last) > Duration::from_secs(30) {
            slide.from = to;
            slide.to = to;
        } else if slide.to != to {
            slide.from = slide.sample(now, ms);
            slide.to = to;
            slide.start = now;
        }
        slide.last = now;
        if slide.from == to {
            return to;
        }
        let current = slide.sample(now, ms);
        if current == to {
            slide.from = to
        } else {
            self.active = true
        }
        current
    }
    pub fn end(&mut self) {
        self.tracks.retain(|_, v| v.last == self.now);
        if self.active == self.scheduled {
            return;
        }
        if self.active {
            self.scheduled = unsafe { SetTimer(Some(self.hwnd), TIMER, 12, None) } != 0;
        } else {
            self.stop()
        }
    }
    fn stop(&mut self) {
        if self.scheduled {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER);
            }
            self.scheduled = false
        }
    }
}
impl Drop for Motion {
    fn drop(&mut self) {
        self.stop()
    }
}
