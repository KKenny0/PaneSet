use crate::layout::zones;
use paneset_protocol::{Point, Rect, ZoneTemplate};

pub struct ZoneTemplateCatalog;

impl ZoneTemplateCatalog {
    pub const ORDER: [ZoneTemplate; 6] = [
        ZoneTemplate::TwoColumns,
        ZoneTemplate::MainAndSide,
        ZoneTemplate::Grid,
        ZoneTemplate::ThreeColumns,
        ZoneTemplate::TwoRows,
        ZoneTemplate::SideAndMain,
    ];

    pub fn number(template: ZoneTemplate) -> usize {
        Self::ORDER.iter().position(|&t| t == template).unwrap() + 1
    }

    pub fn step(template: ZoneTemplate, steps: i32) -> ZoneTemplate {
        let len = Self::ORDER.len() as i32;
        let index = Self::number(template) as i32 - 1;
        Self::ORDER[((index + steps.rem_euclid(len)) % len) as usize]
    }

    pub const fn label(template: ZoneTemplate) -> &'static str {
        match template {
            ZoneTemplate::TwoColumns => "两列",
            ZoneTemplate::ThreeColumns => "三列",
            ZoneTemplate::MainAndSide => "主辅",
            ZoneTemplate::SideAndMain => "辅主",
            ZoneTemplate::TwoRows => "上下",
            ZoneTemplate::Grid => "网格",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DragThumbSlot {
    pub rect: Rect,
    pub template: ZoneTemplate,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DragToolbar {
    pub bounds: Rect,
    pub slots: Vec<DragThumbSlot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DragZoneView {
    pub work_area: Rect,
    pub zones: Vec<Rect>,
    pub toolbar: DragToolbar,
}

impl DragZoneView {
    fn zone_at(&self, pointer: Point) -> Option<usize> {
        if !self.work_area.contains(pointer) || self.toolbar.bounds.contains(pointer) {
            return None;
        }
        self.zones.iter().position(|z| z.contains(pointer))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DragPlacementCommit {
    pub template: ZoneTemplate,
    pub zone_index: usize,
    pub zone: Rect,
    pub work_area: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SizeChange {
    Stable,
    AwaitingDpi(i32, i32),
    AwaitingSize { from: u32, to: u32 },
    Resized,
}

fn matches_dpi_scale(before: Rect, after: Rect, from: u32, to: u32) -> bool {
    let scaled = |old: i32, new: i32| {
        let expected = i64::from(old) * i64::from(to);
        let actual = i64::from(new) * i64::from(from);
        old > 0 && new > 0 && expected.abs_diff(actual) <= u64::from(from) / 2
    };
    scaled(before.width, after.width) && scaled(before.height, after.height)
}

/// Pure drag-placement interaction state machine (zero OS calls).
#[derive(Debug, Clone)]
pub struct DragPlacementStateMachine {
    started: bool,
    left_down_at_start: bool,
    maximized_at_start: bool,
    size_change: SizeChange,
    escape_seen: bool,
    right_button_seen: bool,
    moved: bool,
    hovered: Option<ZoneTemplate>,
    left_down_last: bool,
    start_bounds: Rect,
    hit_zone: Option<usize>,
    active_template: ZoneTemplate,
    session_engaged: bool,
}

impl Default for DragPlacementStateMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl DragPlacementStateMachine {
    pub fn new() -> Self {
        Self {
            started: false,
            left_down_at_start: false,
            maximized_at_start: false,
            size_change: SizeChange::Stable,
            escape_seen: false,
            right_button_seen: false,
            moved: false,
            hovered: None,
            left_down_last: false,
            start_bounds: Rect::default(),
            hit_zone: None,
            active_template: ZoneTemplate::TwoColumns,
            session_engaged: false,
        }
    }

    pub fn active_template(&self) -> ZoneTemplate {
        self.active_template
    }

    pub fn set_active_template(&mut self, template: ZoneTemplate) {
        self.active_template = template;
        self.hit_zone = None;
    }

    pub fn is_dragging(&self) -> bool {
        self.started
            && self.left_down_at_start
            && self.left_down_last
            && self.moved
            && self.size_change == SizeChange::Stable
            && !self.cancelled()
    }

    pub fn session_engaged(&self) -> bool {
        self.session_engaged
    }

    pub fn hit_zone_index(&self) -> Option<usize> {
        if self.session_engaged {
            self.hit_zone
        } else {
            None
        }
    }

    pub fn cancelled(&self) -> bool {
        self.escape_seen || self.right_button_seen
    }

    pub fn start(&mut self, left_down: bool, maximized: bool, bounds: Rect) {
        self.started = true;
        self.left_down_at_start = left_down;
        self.maximized_at_start = maximized;
        self.start_bounds = bounds;
        self.size_change = SizeChange::Stable;
        self.escape_seen = false;
        self.right_button_seen = false;
        self.session_engaged = false;
        self.hit_zone = None;
        self.moved = false;
        self.hovered = None;
        self.left_down_last = false;
    }

    pub fn end(&mut self) {
        self.started = false;
        self.suspend();
    }

    pub fn suspend(&mut self) {
        self.session_engaged = false;
        self.hovered = None;
        self.hit_zone = None;
    }

    pub fn observe_cancel(&mut self, escape: bool, right_button: bool) {
        if escape {
            self.escape_seen = true;
        }
        if right_button {
            self.right_button_seen = true;
        }
        if self.cancelled() {
            self.suspend();
        }
    }

    pub fn hover_template(
        &mut self,
        pointer: Point,
        slots: &[DragThumbSlot],
    ) -> Option<ZoneTemplate> {
        let hover = slots
            .iter()
            .find(|s| s.rect.contains(pointer))
            .map(|s| s.template);
        if self.hovered == hover {
            return None;
        }
        self.hovered = hover;
        let next = hover.filter(|&t| t != self.active_template)?;
        self.set_active_template(next);
        Some(next)
    }

    pub fn update_template(
        &mut self,
        requested: Option<ZoneTemplate>,
        pointer: Point,
        view: &mut DragZoneView,
        gap_px: i32,
    ) {
        if !self.session_engaged || !view.work_area.contains(pointer) {
            self.suspend();
            return;
        }
        let previous = self.active_template;
        self.hover_template(pointer, &view.toolbar.slots);
        if let Some(template) = requested {
            self.set_active_template(template);
        }
        if previous != self.active_template {
            view.zones = zones(view.work_area, self.active_template, gap_px).unwrap_or_default();
        }
        self.hit_zone = view.zone_at(pointer);
    }

    pub fn rebase_for_dpi_change(&mut self, bounds: Rect, from: u32, to: u32) {
        if !self.started || self.maximized_at_start {
            return;
        }
        self.suspend();
        let can_rebase = match self.size_change {
            SizeChange::Stable => true,
            SizeChange::AwaitingDpi(w, h) => (w, h) == (bounds.width, bounds.height),
            SizeChange::AwaitingSize { .. } | SizeChange::Resized => false,
        };
        if !can_rebase || from == 0 || to == 0 || from == to {
            self.size_change = SizeChange::Resized;
            return;
        }
        self.size_change = SizeChange::AwaitingSize { from, to };
        self.observe_size(bounds);
    }

    fn observe_size(&mut self, bounds: Rect) {
        let size = (bounds.width, bounds.height);
        let changed = size != (self.start_bounds.width, self.start_bounds.height);
        self.size_change = match self.size_change {
            SizeChange::Stable if changed => SizeChange::AwaitingDpi(bounds.width, bounds.height),
            SizeChange::AwaitingDpi(w, h) if size != (w, h) => SizeChange::Resized,
            SizeChange::AwaitingSize { from, to } if changed => {
                if matches_dpi_scale(self.start_bounds, bounds, from, to) {
                    self.start_bounds.width = bounds.width;
                    self.start_bounds.height = bounds.height;
                    SizeChange::Stable
                } else {
                    SizeChange::Resized
                }
            }
            state => state,
        };
    }

    pub fn sample(
        &mut self,
        modifier_held: bool,
        left_down: bool,
        pointer: Point,
        bounds: Rect,
        view: &DragZoneView,
    ) {
        if !self.started {
            return;
        }
        self.left_down_last = left_down;
        let translated = bounds.x != self.start_bounds.x || bounds.y != self.start_bounds.y;
        if self.maximized_at_start && translated {
            self.maximized_at_start = false;
            self.start_bounds = bounds;
        } else if !self.maximized_at_start {
            self.observe_size(bounds);
        }
        self.moved |= translated && left_down;
        if !self.is_dragging() || !modifier_held || !view.work_area.contains(pointer) {
            self.suspend();
            return;
        }
        self.session_engaged = true;
        self.hit_zone = view.zone_at(pointer);
    }

    pub fn should_commit(
        &self,
        view: &DragZoneView,
        left_release_observed: bool,
        left_down_now: bool,
    ) -> Option<DragPlacementCommit> {
        if !left_release_observed || left_down_now {
            return None;
        }
        let idx = self.hit_zone_index()?;
        Some(DragPlacementCommit {
            template: self.active_template,
            zone_index: idx,
            zone: *view.zones.get(idx)?,
            work_area: view.work_area,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{DEFAULT_GAP, zones};

    fn sample_view(template: ZoneTemplate) -> DragZoneView {
        let work_area = Rect::new(0, 0, 1920, 1080);
        DragZoneView {
            work_area,
            zones: zones(work_area, template, DEFAULT_GAP).unwrap(),
            toolbar: DragToolbar {
                bounds: Rect::new(790, 6, 124, 80),
                slots: vec![DragThumbSlot {
                    rect: Rect::new(800, 14, 104, 64),
                    template: ZoneTemplate::ThreeColumns,
                }],
            },
        }
    }

    #[test]
    fn commits_when_all_signals_agree() {
        let mut sm = DragPlacementStateMachine::new();
        let start = Rect::new(100, 100, 800, 600);
        let view = sample_view(ZoneTemplate::TwoColumns);
        sm.start(true, false, start);
        sm.sample(
            true,
            true,
            Point::new(200, 500),
            Rect::new(120, 120, 800, 600),
            &view,
        );
        assert!(sm.session_engaged());
        assert_eq!(sm.hit_zone_index(), Some(0));
        let commit = sm.should_commit(&view, true, false).expect("should commit");
        assert_eq!(commit.zone_index, 0);
        assert_eq!(commit.template, ZoneTemplate::TwoColumns);
    }

    #[test]
    fn cancels_on_escape_right_click_or_resize() {
        let view = sample_view(ZoneTemplate::TwoColumns);
        let start = Rect::new(100, 100, 800, 600);

        let mut sm = DragPlacementStateMachine::new();
        sm.start(true, false, start);
        sm.sample(true, true, Point::new(200, 500), start, &view);
        sm.observe_cancel(true, false);
        assert!(!sm.session_engaged());
        assert!(sm.should_commit(&view, true, false).is_none());

        let mut sm_resize = DragPlacementStateMachine::new();
        sm_resize.start(true, false, start);
        sm_resize.sample(
            true,
            true,
            Point::new(200, 500),
            Rect::new(100, 100, 820, 600),
            &view,
        );
        assert!(!sm_resize.session_engaged());
        assert!(sm_resize.should_commit(&view, true, false).is_none());
    }

    #[test]
    fn hover_switches_sticky_template() {
        let mut sm = DragPlacementStateMachine::new();
        let view = sample_view(ZoneTemplate::TwoColumns);
        assert_eq!(
            sm.hover_template(Point::new(820, 30), &view.toolbar.slots),
            Some(ZoneTemplate::ThreeColumns)
        );
        assert_eq!(sm.active_template(), ZoneTemplate::ThreeColumns);
        assert_eq!(
            sm.hover_template(Point::new(820, 30), &view.toolbar.slots),
            None
        );
    }
}
