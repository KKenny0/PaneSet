use paneset_protocol::{ArrangementKind, Rect, ZoneTemplate};
use thiserror::Error;

pub const DEFAULT_GAP: i32 = 12;
pub const MIN_PANE_WIDTH: i32 = 240;
pub const MIN_PANE_HEIGHT: i32 = 160;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LayoutError {
    #[error("工作区域无法容纳所选窗口。")]
    InvalidArea,
    #[error("坐标计算溢出。")]
    CoordinateOverflow,
    #[error("窗口太多，请减少选择或改用网格。")]
    TooManyWindows,
    #[error("预期窗口小于 {MIN_PANE_WIDTH} × {MIN_PANE_HEIGHT}，请减少选择或改用网格。")]
    BelowMinSize,
}

pub fn two_columns(work_area: Rect, gap: i32) -> Result<Vec<Rect>, LayoutError> {
    arrange(work_area, 2, ArrangementKind::Columns, gap)
}

pub fn zones(area: Rect, template: ZoneTemplate, gap: i32) -> Result<Vec<Rect>, LayoutError> {
    match template {
        ZoneTemplate::TwoColumns => arrange(area, 2, ArrangementKind::Columns, gap),
        ZoneTemplate::ThreeColumns => arrange(area, 3, ArrangementKind::Columns, gap),
        ZoneTemplate::MainAndSide => arrange(area, 2, ArrangementKind::MainAndOthers, gap),
        ZoneTemplate::SideAndMain => {
            let base = arrange(area, 2, ArrangementKind::MainAndOthers, gap)?;
            mirror(&base, area)
        }
        ZoneTemplate::TwoRows => rows(area, 2, gap),
        ZoneTemplate::Grid => arrange(area, 4, ArrangementKind::Grid, gap),
    }
}

/// Horizontally flips zones within their work area while preserving left-to-right spatial order.
fn mirror(zones: &[Rect], area: Rect) -> Result<Vec<Rect>, LayoutError> {
    let mut result = Vec::with_capacity(zones.len());
    for zone in zones.iter().rev() {
        let offset = (zone.x as i64)
            .checked_sub(area.x as i64)
            .ok_or(LayoutError::CoordinateOverflow)?;
        let mirrored_x = (area.x as i64)
            .checked_add(area.width as i64)
            .and_then(|v| v.checked_sub(offset))
            .and_then(|v| v.checked_sub(zone.width as i64))
            .ok_or(LayoutError::CoordinateOverflow)?;
        let x = i32::try_from(mirrored_x).map_err(|_| LayoutError::CoordinateOverflow)?;
        result.push(Rect::new(x, zone.y, zone.width, zone.height));
    }
    Ok(result)
}

fn rows(area: Rect, count: usize, gap: i32) -> Result<Vec<Rect>, LayoutError> {
    if count == 0
        || gap < 0
        || area.width <= 0
        || area.height <= 0
        || area.right() > i32::MAX as i64
        || area.bottom() > i32::MAX as i64
    {
        return Err(LayoutError::InvalidArea);
    }
    if count > area.height as usize {
        return Err(LayoutError::TooManyWindows);
    }
    let mut result = Vec::with_capacity(count);
    for i in 0..count {
        let (top, height) = partition(area.height, count, i, gap)?;
        let y = area
            .y
            .checked_add(top)
            .ok_or(LayoutError::CoordinateOverflow)?;
        if height <= 0 {
            return Err(LayoutError::TooManyWindows);
        }
        result.push(Rect::new(area.x, y, area.width, height));
    }
    Ok(result)
}

pub fn arrange(
    area: Rect,
    count: usize,
    kind: ArrangementKind,
    gap: i32,
) -> Result<Vec<Rect>, LayoutError> {
    if count < 2
        || gap < 0
        || area.width <= 0
        || area.height <= 0
        || area.right() > i32::MAX as i64
        || area.bottom() > i32::MAX as i64
    {
        return Err(LayoutError::InvalidArea);
    }

    let resolved = match kind {
        ArrangementKind::Automatic => {
            if count <= 3 {
                ArrangementKind::Columns
            } else {
                ArrangementKind::Grid
            }
        }
        other => other,
    };

    let max_cells = (area.width as u64).saturating_mul(area.height as u64);
    if (count as u64) > max_cells || count > 4096 {
        return Err(LayoutError::TooManyWindows);
    }

    let mut result = Vec::with_capacity(count);
    match resolved {
        ArrangementKind::MainAndOthers => {
            let main_width_i64 = ((area.width as i64) - (gap as i64)) * 2 / 3;
            let main_width =
                i32::try_from(main_width_i64).map_err(|_| LayoutError::CoordinateOverflow)?;
            let side_width = area
                .width
                .checked_sub(gap)
                .and_then(|v| v.checked_sub(main_width))
                .ok_or(LayoutError::CoordinateOverflow)?;
            if main_width <= 0 || side_width <= 0 {
                return Err(LayoutError::TooManyWindows);
            }
            result.push(Rect::new(area.x, area.y, main_width, area.height));
            let side_x = area
                .x
                .checked_add(main_width)
                .and_then(|v| v.checked_add(gap))
                .ok_or(LayoutError::CoordinateOverflow)?;
            for i in 0..(count - 1) {
                let (top, height) = partition(area.height, count - 1, i, gap)?;
                let y = area
                    .y
                    .checked_add(top)
                    .ok_or(LayoutError::CoordinateOverflow)?;
                result.push(Rect::new(side_x, y, side_width, height));
            }
        }
        ArrangementKind::Columns | ArrangementKind::Grid | ArrangementKind::Automatic => {
            let columns = if resolved == ArrangementKind::Grid {
                (count as f64).sqrt().ceil() as usize
            } else {
                count
            };
            let rows = count.div_ceil(columns);
            for i in 0..count {
                let (left, width) = partition(area.width, columns, i % columns, gap)?;
                let (top, height) = partition(area.height, rows, i / columns, gap)?;
                let x = area
                    .x
                    .checked_add(left)
                    .ok_or(LayoutError::CoordinateOverflow)?;
                let y = area
                    .y
                    .checked_add(top)
                    .ok_or(LayoutError::CoordinateOverflow)?;
                result.push(Rect::new(x, y, width, height));
            }
        }
    }

    if result.iter().any(|r| r.width <= 0 || r.height <= 0) {
        return Err(LayoutError::TooManyWindows);
    }
    Ok(result)
}

pub fn validate_min_size(rects: &[Rect]) -> Result<(), LayoutError> {
    if rects
        .iter()
        .any(|r| r.width < MIN_PANE_WIDTH || r.height < MIN_PANE_HEIGHT)
    {
        return Err(LayoutError::BelowMinSize);
    }
    Ok(())
}

fn partition(extent: i32, parts: usize, index: usize, gap: i32) -> Result<(i32, i32), LayoutError> {
    let parts_i64 = parts as i64;
    let index_i64 = index as i64;
    let gap_i64 = gap as i64;
    let available = (extent as i64) - gap_i64 * (parts_i64 - 1);
    if available < parts_i64 {
        return Err(LayoutError::TooManyWindows);
    }
    let start_i64 = available * index_i64 / parts_i64 + gap_i64 * index_i64;
    let end_i64 = available * (index_i64 + 1) / parts_i64 + gap_i64 * index_i64;
    let start = i32::try_from(start_i64).map_err(|_| LayoutError::CoordinateOverflow)?;
    let size = i32::try_from(end_i64 - start_i64).map_err(|_| LayoutError::CoordinateOverflow)?;
    Ok((start, size))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_contained_and_disjoint(area: Rect, rects: &[Rect]) {
        for r in rects {
            assert!(r.width > 0 && r.height > 0);
            assert!(r.x >= area.x && r.y >= area.y);
            assert!(r.right() <= area.right() && r.bottom() <= area.bottom());
        }
        for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                let a = rects[i];
                let b = rects[j];
                let overlap_x = a.x < b.right() as i32 && b.x < a.right() as i32;
                let overlap_y = a.y < b.bottom() as i32 && b.y < a.bottom() as i32;
                assert!(!(overlap_x && overlap_y), "overlap: {a:?} vs {b:?}");
            }
        }
    }

    #[test]
    fn arrange_automatic_odd_and_negative_coords() {
        let area = Rect::new(-2561, -1441, 2561, 1441);
        for count in [2, 3, 4, 8] {
            let rects = arrange(area, count, ArrangementKind::Automatic, DEFAULT_GAP).unwrap();
            assert_eq!(rects.len(), count);
            assert_contained_and_disjoint(area, &rects);
            validate_min_size(&rects).unwrap();
        }
    }

    #[test]
    fn arrange_main_and_others_exact_ratios() {
        let area = Rect::new(0, 40, 2560, 1400);
        let rects = arrange(area, 3, ArrangementKind::MainAndOthers, 12).unwrap();
        assert_eq!(rects.len(), 3);
        assert_eq!(rects[0].x, 0);
        assert_eq!(rects[0].height, 1400);
        assert_eq!(rects[1].x, rects[0].width + 12);
        assert_eq!(rects[1].x, rects[2].x);
        assert_eq!(rects[1].width, rects[2].width);
        assert_eq!(rects[0].width + 12 + rects[1].width, 2560);
        assert_contained_and_disjoint(area, &rects);
    }

    #[test]
    fn zones_side_and_main_mirrors_main_and_side() {
        let area = Rect::new(100, 50, 1920, 1000);
        let main_side = zones(area, ZoneTemplate::MainAndSide, 12).unwrap();
        let side_main = zones(area, ZoneTemplate::SideAndMain, 12).unwrap();
        assert_eq!(side_main[0].width, main_side[1].width);
        assert_eq!(side_main[1].width, main_side[0].width);
        assert_eq!(side_main[0].x, area.x);
        assert_eq!(side_main[1].right(), area.right());
        assert_contained_and_disjoint(area, &side_main);
    }

    #[test]
    fn rejects_overflow_and_tiny_panes() {
        let overflow = Rect::new(i32::MAX - 10, 0, 100, 100);
        assert_eq!(
            arrange(overflow, 2, ArrangementKind::Columns, 12),
            Err(LayoutError::InvalidArea)
        );
        let tiny = Rect::new(0, 0, 400, 300);
        let rects = arrange(tiny, 2, ArrangementKind::Columns, 12).unwrap();
        assert_eq!(validate_min_size(&rects), Err(LayoutError::BelowMinSize));
    }
}
