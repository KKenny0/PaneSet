use paneset_core::drag::{DragThumbSlot, DragToolbar, ZoneTemplateCatalog};
use paneset_protocol::{Rect, ZoneTemplate};

pub mod controls {
    include!("../../../designs/paneset-system/project/native/controls.rs");
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DpiScale(pub f32);

impl DpiScale {
    pub fn from_dpi(dpi: u32) -> Self {
        let clamped = dpi.max(48) as f32;
        Self(clamped / 96.0)
    }

    pub fn factor(self) -> f32 {
        self.0.max(0.5)
    }

    pub fn to_px(self, dip: f32) -> f32 {
        dip * self.factor()
    }

    pub fn to_px_i32(self, dip: f32) -> i32 {
        self.to_px(dip).round() as i32
    }

    pub fn to_dip(self, px: f32) -> f32 {
        px / self.factor()
    }

    pub fn one_px_dip(self) -> f32 {
        1.0 / self.factor()
    }

    pub fn snap_dip(self, dip: f32) -> f32 {
        (dip * self.factor()).round() / self.factor()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DipRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl DipRect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn is_empty(self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }

    pub fn contains(self, px: f32, py: f32) -> bool {
        !self.is_empty() && px >= self.x && py >= self.y && px < self.right() && py < self.bottom()
    }

    pub fn inset(self, dx: f32, dy: f32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            w: (self.w - dx * 2.0).max(0.0),
            h: (self.h - dy * 2.0).max(0.0),
        }
    }

    pub fn inset_all(self, pad: f32) -> Self {
        self.inset(pad, pad)
    }

    pub fn split_top(self, height: f32, gap: f32) -> (Self, Self) {
        let h = height.clamp(0.0, self.h);
        let top = Self::new(self.x, self.y, self.w, h);
        let used = (h + gap).min(self.h);
        let rest = Self::new(self.x, self.y + used, self.w, (self.h - used).max(0.0));
        (top, rest)
    }

    pub fn split_bottom(self, height: f32, gap: f32) -> (Self, Self) {
        let h = height.clamp(0.0, self.h);
        let bottom = Self::new(self.x, self.bottom() - h, self.w, h);
        let used = (h + gap).min(self.h);
        let rest = Self::new(self.x, self.y, self.w, (self.h - used).max(0.0));
        (rest, bottom)
    }

    pub fn split_left(self, width: f32, gap: f32) -> (Self, Self) {
        let w = width.clamp(0.0, self.w);
        let left = Self::new(self.x, self.y, w, self.h);
        let used = (w + gap).min(self.w);
        let rest = Self::new(self.x + used, self.y, (self.w - used).max(0.0), self.h);
        (left, rest)
    }

    pub fn split_right(self, width: f32, gap: f32) -> (Self, Self) {
        let w = width.clamp(0.0, self.w);
        let right = Self::new(self.right() - w, self.y, w, self.h);
        let used = (w + gap).min(self.w);
        let rest = Self::new(self.x, self.y, (self.w - used).max(0.0), self.h);
        (rest, right)
    }

    pub fn grid_cell(self, cols: usize, gap_x: f32, gap_y: f32, row_h: f32, index: usize) -> Self {
        let cols = cols.max(1);
        let cell_w = ((self.w - gap_x * (cols - 1) as f32) / cols as f32).max(0.0);
        let col = index % cols;
        let row = index / cols;
        Self::new(
            self.x + col as f32 * (cell_w + gap_x),
            self.y + row as f32 * (row_h + gap_y),
            cell_w,
            row_h,
        )
    }

    pub fn segment(self, count: usize, index: usize) -> Self {
        let area = self.inset_all(controls::SEGMENT_INSET);
        area.grid_cell(count, 0., 0., area.h, index)
    }

    pub fn switch_at(self, x: f32) -> Self {
        Self::new(
            x,
            self.y + (self.h - controls::SWITCH_HEIGHT) * 0.5,
            controls::SWITCH_WIDTH,
            controls::SWITCH_HEIGHT,
        )
    }

    pub fn intersect(self, other: Self) -> Option<Self> {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = self.right().min(other.right());
        let y1 = self.bottom().min(other.bottom());
        if x1 > x0 && y1 > y0 {
            Some(Self::new(x0, y0, x1 - x0, y1 - y0))
        } else {
            None
        }
    }

    pub fn to_px(self, scale: DpiScale) -> PxRect {
        PxRect {
            left: scale.to_px_i32(self.x),
            top: scale.to_px_i32(self.y),
            right: scale.to_px_i32(self.right()),
            bottom: scale.to_px_i32(self.bottom()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PxRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PxRect {
    pub fn width(self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(self) -> i32 {
        (self.bottom - self.top).max(0)
    }

    pub fn intersect(self, other: Self) -> Option<Self> {
        let left = self.left.max(other.left);
        let top = self.top.max(other.top);
        let right = self.right.min(other.right);
        let bottom = self.bottom.min(other.bottom);
        if right > left && bottom > top {
            Some(Self {
                left,
                top,
                right,
                bottom,
            })
        } else {
            None
        }
    }
}

pub fn fit_aspect_ratio(slot: DipRect, src_w: i32, src_h: i32) -> Option<DipRect> {
    if slot.is_empty() || src_w <= 0 || src_h <= 0 {
        return None;
    }
    let scale = (slot.w / src_w as f32).min(slot.h / src_h as f32);
    let w = src_w as f32 * scale;
    let h = src_h as f32 * scale;
    Some(DipRect::new(
        slot.x + (slot.w - w) * 0.5,
        slot.y + (slot.h - h) * 0.5,
        w,
        h,
    ))
}

pub fn project_rect_into(rect: Rect, source_bounds: Rect, target: DipRect) -> DipRect {
    if source_bounds.width <= 0 || source_bounds.height <= 0 || target.is_empty() {
        return DipRect::default();
    }
    let sx = target.w / source_bounds.width as f32;
    let sy = target.h / source_bounds.height as f32;
    DipRect::new(
        target.x + (rect.x - source_bounds.x) as f32 * sx,
        target.y + (rect.y - source_bounds.y) as f32 * sy,
        (rect.width as f32 * sx).max(0.0),
        (rect.height as f32 * sy).max(0.0),
    )
}

/// Anchors a popover near `anchor` inside `work_area` while respecting top, bottom,
/// left, or right taskbar placement.
pub fn anchor_popover(
    anchor_x: i32,
    anchor_y: i32,
    work_area: Rect,
    width: i32,
    height: i32,
    margin: i32,
) -> Rect {
    let w = width.min((work_area.width - margin * 2).max(1));
    let h = height.min((work_area.height - margin * 2).max(1));

    let min_x = work_area.x + margin;
    let max_x = (work_area.x + work_area.width - margin - w).max(min_x);
    let min_y = work_area.y + margin;
    let max_y = (work_area.y + work_area.height - margin - h).max(min_y);

    let desired_x = anchor_x - w / 2;
    let mid_y = work_area.y + work_area.height / 2;
    let desired_y = if anchor_y <= mid_y {
        anchor_y + margin
    } else {
        anchor_y - h - margin
    };

    Rect::new(
        desired_x.clamp(min_x, max_x),
        desired_y.clamp(min_y, max_y),
        w,
        h,
    )
}

#[cfg(feature = "panels-preview")]
pub(crate) fn drag_guide_height(work: Rect, scale: DpiScale) -> f32 {
    if scale.to_dip(work.height as f32) < 370. {
        32.
    } else {
        42.
    }
}

pub fn compute_drag_toolbar(work_area: Rect, scale: DpiScale) -> DragToolbar {
    let order = ZoneTemplateCatalog::ORDER;
    let pad_x = scale.to_px_i32(controls::DRAG_DOCK_PADDING_X);
    let pad_y = scale.to_px_i32(controls::DRAG_DOCK_PADDING_Y);
    let gap = scale.to_px_i32(controls::DRAG_TEMPLATE_GAP);
    let available = work_area.width - 2 * pad_x;
    let width = |columns| (available + gap) / columns - gap;
    let full = order.len() as i32;
    let min_width = if cfg!(feature = "panels-preview") {
        54.
    } else {
        controls::SIZE_64
    };
    let cols = if width(full) >= scale.to_px_i32(min_width) {
        full
    } else {
        full / 2
    };
    let rows = full / cols;
    let slot_w = width(cols).min(scale.to_px_i32(controls::DRAG_TEMPLATE_WIDTH));
    let slot_h = scale.to_px_i32(controls::DRAG_TEMPLATE_HEIGHT);
    let total_w = cols * (slot_w + gap) - gap;
    let total_h = rows * (slot_h + gap) - gap;
    #[cfg(feature = "panels-preview")]
    let total_h = total_h
        + scale.to_px_i32(
            drag_guide_height(work_area, scale)
                + crate::panels::paneset_tokens::shape::JOINT_TIGHT as f32,
        );
    let x = work_area.x + (work_area.width - total_w) / 2;
    let y = work_area.y + scale.to_px_i32(controls::DRAG_TEMPLATE_TOP);
    if slot_w <= 0 || y as i64 + i64::from(total_h + pad_y) > work_area.bottom() {
        return DragToolbar::default();
    }
    let slots = order
        .into_iter()
        .enumerate()
        .map(|(i, template)| {
            let index = i as i32;
            DragThumbSlot {
                rect: Rect::new(
                    x + index % cols * (slot_w + gap),
                    y + index / cols * (slot_h + gap),
                    slot_w,
                    slot_h,
                ),
                template,
            }
        })
        .collect();
    DragToolbar {
        bounds: Rect::new(
            x - pad_x,
            y - pad_y,
            total_w + 2 * pad_x,
            total_h + 2 * pad_y,
        ),
        slots,
    }
}

pub fn drag_zone_label(template: ZoneTemplate, zone_index: usize) -> &'static str {
    match (template, zone_index) {
        (ZoneTemplate::TwoColumns, 0) => "左半屏 · 50%",
        (ZoneTemplate::TwoColumns, 1) => "右半屏 · 50%",
        (ZoneTemplate::ThreeColumns, 0) => "左栏 · 1/3",
        (ZoneTemplate::ThreeColumns, 1) => "中栏 · 1/3",
        (ZoneTemplate::ThreeColumns, 2) => "右栏 · 1/3",
        (ZoneTemplate::MainAndSide, 0) => "主工作区 · 2/3",
        (ZoneTemplate::MainAndSide, 1) => "侧对照栏 · 1/3",
        (ZoneTemplate::SideAndMain, 0) => "侧参考栏 · 1/3",
        (ZoneTemplate::SideAndMain, 1) => "主工作区 · 2/3",
        (ZoneTemplate::TwoRows, 0) => "上半屏 · 50%",
        (ZoneTemplate::TwoRows, 1) => "下半屏 · 50%",
        (ZoneTemplate::Grid, 0) => "左上象限",
        (ZoneTemplate::Grid, 1) => "右上象限",
        (ZoneTemplate::Grid, 2) => "左下象限",
        (ZoneTemplate::Grid, 3) => "右下象限",
        _ => "投放分区",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_splits_and_grid_cells_preserve_bounds() {
        let root = DipRect::new(0.0, 0.0, 1000.0, 600.0);
        let (top, body) = root.split_top(54.0, 1.0);
        assert_eq!(top, DipRect::new(0.0, 0.0, 1000.0, 54.0));
        assert_eq!(body, DipRect::new(0.0, 55.0, 1000.0, 545.0));

        let (mid, footer) = body.split_bottom(42.0, 1.0);
        assert_eq!(footer, DipRect::new(0.0, 558.0, 1000.0, 42.0));
        assert_eq!(mid.h, 502.0);

        let (left, right) = mid.split_right(320.0, 1.0);
        assert_eq!(right.x, 680.0);
        assert_eq!(left.w, 679.0);

        let c0 = left.grid_cell(3, 10.0, 10.0, 140.0, 0);
        let c2 = left.grid_cell(3, 10.0, 10.0, 140.0, 2);
        let c3 = left.grid_cell(3, 10.0, 10.0, 140.0, 3);
        assert!((c2.right() - left.right()).abs() < 0.01);
        assert_eq!(c3.y, c0.y + 150.0);
    }

    #[test]
    fn dpi_scale_snaps_crisp_1px_borders() {
        let s100 = DpiScale::from_dpi(96);
        assert_eq!(s100.one_px_dip(), 1.0);
        let s150 = DpiScale::from_dpi(144);
        assert!((s150.to_px(s150.one_px_dip()) - 1.0).abs() < 0.001);
        let px = DipRect::new(10.0, 20.0, 100.0, 50.0).to_px(s150);
        assert_eq!(px.left, 15);
        assert_eq!(px.top, 30);
        assert_eq!(px.width(), 150);
        assert_eq!(px.height(), 75);
    }

    #[test]
    fn aspect_fit_and_popover_anchor_handle_top_and_bottom_taskbars() {
        let fitted = fit_aspect_ratio(DipRect::new(0.0, 0.0, 200.0, 100.0), 1920, 1080).unwrap();
        assert!((fitted.h - 100.0).abs() < 0.01);
        assert!((fitted.w - 177.77).abs() < 0.1);

        let work_top_tb = Rect::new(0, 40, 2560, 1400);
        let pop = anchor_popover(2480, 20, work_top_tb, 336, 460, 8);
        assert_eq!(pop.y, 48);
        assert_eq!(pop.x + pop.width, 2552);

        let work_bot_tb = Rect::new(0, 0, 1920, 1040);
        let pop_bot = anchor_popover(1860, 1060, work_bot_tb, 336, 460, 8);
        assert_eq!(pop_bot.y + pop_bot.height, 1032);
        assert_eq!(pop_bot.x + pop_bot.width, 1912);
    }

    #[test]
    fn segment_targets_preserve_text_and_icon_rows() {
        let scope = DipRect::new(0., 0., controls::SCOPE_WIDTH, controls::SEGMENT_HEIGHT);
        assert_eq!(scope.segment(2, 1), DipRect::new(79., 3., 76., 28.));
        let settings = DipRect::new(
            0.,
            0.,
            controls::SETTING_CONTROL_WIDTH,
            controls::SEGMENT_HEIGHT,
        );
        assert_eq!(settings.segment(4, 3), DipRect::new(183., 3., 60., 28.));
        for (height, target) in [
            (controls::LAYOUT_HEIGHT, 58.),
            (controls::LAYOUT_COMPACT_HEIGHT, 34.),
        ] {
            let layout = DipRect::new(10., 5., 310., height);
            let cell = layout.segment(4, 0);
            assert_eq!(cell, DipRect::new(13., 8., 76., target));
            assert_eq!(cell.right(), layout.segment(4, 1).x);
            assert!(!cell.contains(cell.right(), cell.y));
        }
        assert_eq!(settings.switch_at(206.), DipRect::new(206., 6., 40., 22.));
    }

    #[test]
    fn drag_thumb_slots_center_six_templates_inside_work_area() {
        let work = Rect::new(2560, 40, 2560, 1400);
        let slots = compute_drag_toolbar(work, DpiScale::from_dpi(96)).slots;
        assert_eq!(slots.len(), 6);
        assert_eq!(slots[0].template, ZoneTemplate::TwoColumns);
        assert_eq!(slots[2].template, ZoneTemplate::Grid);
        assert_eq!(slots[5].template, ZoneTemplate::SideAndMain);
        assert!(slots[0].rect.x > work.x);
        assert!(slots[5].rect.right() < work.right());
        assert_eq!(slots[0].rect, Rect::new(3568, 56, 84, 50));
        let scaled = compute_drag_toolbar(work, DpiScale::from_dpi(144)).slots;
        assert_eq!(scaled[0].rect, Rect::new(3432, 64, 126, 75));
        assert_eq!(i64::from(scaled[1].rect.x) - scaled[0].rect.right(), 12);
        assert_eq!(
            drag_zone_label(ZoneTemplate::MainAndSide, 0),
            "主工作区 · 2/3"
        );
    }
}
