use paneset_protocol::{DisplayArea, DisplayId, Rect};

use super::ffi;
use crate::PlatformError;

pub fn list_displays() -> Result<Vec<DisplayArea>, PlatformError> {
    let mut count: u32 = 0;
    let err = unsafe { ffi::CGGetActiveDisplayList(0, std::ptr::null_mut(), &mut count) };
    if err != 0 {
        return Err(PlatformError::OsError(format!(
            "CGGetActiveDisplayList failed with code {err}"
        )));
    }
    if count == 0 {
        return Ok(Vec::new());
    }

    let mut ids = vec![0u32; count as usize];
    let err = unsafe { ffi::CGGetActiveDisplayList(count, ids.as_mut_ptr(), &mut count) };
    if err != 0 {
        return Err(PlatformError::OsError(format!(
            "CGGetActiveDisplayList(fetch) failed with code {err}"
        )));
    }
    ids.truncate(count as usize);

    let visible_frames = ffi::nsscreen_visible_frames();
    let main_id = unsafe { ffi::CGMainDisplayID() };
    let mut displays = Vec::with_capacity(ids.len());
    for id in ids {
        let cg_bounds = unsafe { ffi::CGDisplayBounds(id) };
        let bounds = Rect::new(
            cg_bounds.origin.x.round() as i32,
            cg_bounds.origin.y.round() as i32,
            cg_bounds.size.width.round() as i32,
            cg_bounds.size.height.round() as i32,
        );
        let is_primary = id == main_id;
        let work_area = visible_frames
            .iter()
            .find(|(did, _)| *did == id)
            .map(|(_, vis)| {
                Rect::new(
                    vis.origin.x.round() as i32,
                    vis.origin.y.round() as i32,
                    vis.size.width.round() as i32,
                    vis.size.height.round() as i32,
                )
            })
            .unwrap_or(bounds);
        let scale_factor = display_scale(id);
        displays.push(DisplayArea {
            id: DisplayId(id as u64),
            name: String::new(),
            work_area,
            bounds,
            scale_factor,
            is_primary,
        });
    }

    displays.sort_by(|a, b| {
        b.is_primary
            .cmp(&a.is_primary)
            .then(a.bounds.x.cmp(&b.bounds.x))
            .then(a.bounds.y.cmp(&b.bounds.y))
    });
    for (i, d) in displays.iter_mut().enumerate() {
        d.name = if d.is_primary {
            format!("显示器 {}（主屏）", i + 1)
        } else {
            format!("显示器 {}", i + 1)
        };
    }

    Ok(displays)
}

fn display_scale(id: ffi::CGDirectDisplayID) -> f64 {
    let mode = unsafe { ffi::CGDisplayCopyDisplayMode(id) };
    let Some(owned) = (unsafe { ffi::CfOwned::from_raw(mode) }) else {
        return 1.0;
    };
    let pixel_w = unsafe { ffi::CGDisplayModeGetPixelWidth(owned.as_ptr()) };
    let point_w = unsafe { ffi::CGDisplayModeGetWidth(owned.as_ptr()) };
    if point_w == 0 {
        1.0
    } else {
        (pixel_w as f64 / point_w as f64).max(1.0)
    }
}
