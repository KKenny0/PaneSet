use std::collections::{HashMap, HashSet};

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

/// Manages `HTHUMBNAIL` handles attached to one destination HWND, clipping scrolled slots
/// against the viewport and unregistering every handle on removal, hide, or drop.
pub struct ThumbnailPool {
    dest_hwnd: HWND,
    entries: HashMap<WindowId, isize>,
}

impl ThumbnailPool {
    pub fn new(dest_hwnd: HWND) -> Self {
        Self {
            dest_hwnd,
            entries: HashMap::new(),
        }
    }

    pub fn active_count(&self) -> usize {
        self.entries.len()
    }

    /// Synchronizes live DWM thumbnails against the currently laid-out slots and returns the
    /// set of windows that have a valid registered thumbnail (visible or scrolled off-screen).
    pub fn sync(&mut self, slots: &[ThumbnailSlot]) -> HashSet<WindowId> {
        let wanted: HashSet<WindowId> = slots.iter().map(|s| s.window_id).collect();
        let stale: Vec<WindowId> = self
            .entries
            .keys()
            .copied()
            .filter(|id| !wanted.contains(id))
            .collect();
        for id in stale {
            self.unregister_one(id);
        }

        let mut available = HashSet::with_capacity(slots.len());
        for slot in slots {
            if self.update_slot(*slot) {
                available.insert(slot.window_id);
            }
        }
        available
    }

    pub fn clear(&mut self) {
        let handles: Vec<isize> = self.entries.drain().map(|(_, h)| h).collect();
        for handle in handles {
            unsafe {
                let _ = DwmUnregisterThumbnail(handle);
            }
        }
    }

    fn unregister_one(&mut self, id: WindowId) {
        if let Some(handle) = self.entries.remove(&id) {
            unsafe {
                let _ = DwmUnregisterThumbnail(handle);
            }
        }
    }

    fn update_slot(&mut self, slot: ThumbnailSlot) -> bool {
        let src_hwnd = HWND(slot.window_id.0 as usize as *mut core::ffi::c_void);
        if src_hwnd.0.is_null() || src_hwnd == self.dest_hwnd {
            return false;
        }

        let handle = match self.entries.get(&slot.window_id).copied() {
            Some(existing) => existing,
            None => match unsafe { DwmRegisterThumbnail(self.dest_hwnd, src_hwnd) } {
                Ok(h) if h != 0 => {
                    self.entries.insert(slot.window_id, h);
                    h
                }
                _ => return false,
            },
        };

        let Ok(src_size) = (unsafe { DwmQueryThumbnailSourceSize(handle) }) else {
            self.unregister_one(slot.window_id);
            return false;
        };
        if src_size.cx <= 0 || src_size.cy <= 0 {
            self.unregister_one(slot.window_id);
            return false;
        }

        let props = build_thumbnail_props(slot, src_size.cx, src_size.cy);
        if unsafe { DwmUpdateThumbnailProperties(handle, &props) }.is_err() {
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
