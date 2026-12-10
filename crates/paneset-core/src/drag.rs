use paneset_protocol::{Point, Rect, ZoneTemplate};

pub struct ZoneTemplateCatalog;

impl ZoneTemplateCatalog {
    pub const ORDER: [ZoneTemplate; 6] = [
        ZoneTemplate::TwoColumns,
        ZoneTemplate::ThreeColumns,
        ZoneTemplate::MainAndSide,
        ZoneTemplate::SideAndMain,
        ZoneTemplate::TwoRows,
        ZoneTemplate::Grid,
    ];

    pub const fn label(template: ZoneTemplate) -> &'static str {
        match template {
            ZoneTemplate::TwoColumns => "左右两栏",
            ZoneTemplate::ThreeColumns => "三等分栏",
            ZoneTemplate::MainAndSide => "主辅（2/3 + 1/3）",
            ZoneTemplate::SideAndMain => "辅主（1/3 + 2/3）",
            ZoneTemplate::TwoRows => "上下两栏",
            ZoneTemplate::Grid => "2×2 网格",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DragThumbSlot {
    pub rect: Rect,
    pub template: ZoneTemplate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DragZoneView {
    pub work_area: Rect,
    pub zones: Vec<Rect>,
    pub slots: Vec<DragThumbSlot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DragPlacementCommit {
    pub template: ZoneTemplate,
    pub zone_index: usize,
    pub zone: Rect,
    pub work_area: Rect,
}

/// Pure drag-placement interaction state machine (zero OS calls).
#[derive(Debug, Clone)]
pub struct DragPlacementStateMachine {
    started: bool,
    left_down_at_start: bool,
    maximized_at_start: bool,
    resize_observed: bool,
    escape_seen: bool,
    right_button_seen: bool,
    modifier_held_last: bool,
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
            resize_observed: false,
            escape_seen: false,
            right_button_seen: false,
            modifier_held_last: false,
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
        self.resize_observed = false;
        self.escape_seen = false;
        self.right_button_seen = false;
        self.session_engaged = false;
        self.hit_zone = None;
        self.modifier_held_last = false;
        self.left_down_last = false;
    }

    pub fn end(&mut self) {
        self.started = false;
        self.session_engaged = false;
        self.hit_zone = None;
    }

    pub fn observe_cancel(&mut self, escape: bool, right_button: bool) {
        if escape {
            self.escape_seen = true;
        }
        if right_button {
            self.right_button_seen = true;
        }
        if self.escape_seen || self.right_button_seen {
            self.session_engaged = false;
            self.hit_zone = None;
        }
    }

    pub fn hover_template(
        &mut self,
        pointer: Point,
        slots: &[DragThumbSlot],
    ) -> Option<ZoneTemplate> {
        for slot in slots {
            if slot.rect.contains(pointer) {
                if slot.template != self.active_template {
                    self.active_template = slot.template;
                    return Some(slot.template);
                }
                return None;
            }
        }
        None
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
        self.modifier_held_last = modifier_held;
        self.left_down_last = left_down;
        if !self.maximized_at_start
            && (bounds.width != self.start_bounds.width
                || bounds.height != self.start_bounds.height)
        {
            self.resize_observed = true;
        }
        self.hit_zone = view.zones.iter().position(|z| z.contains(pointer));
        self.session_engaged = self.left_down_at_start
            && left_down
            && modifier_held
            && !self.escape_seen
            && !self.right_button_seen
            && !self.resize_observed;
    }

    pub fn should_commit(
        &self,
        view: &DragZoneView,
        left_release_observed: bool,
        left_down_now: bool,
    ) -> Option<DragPlacementCommit> {
        if !self.session_engaged || !self.modifier_held_last {
            return None;
        }
        let idx = self.hit_zone?;
        if idx >= view.zones.len() {
            return None;
        }
        if self.escape_seen
            || self.right_button_seen
            || self.resize_observed
            || !self.left_down_at_start
        {
            return None;
        }
        if !left_release_observed || left_down_now {
            return None;
        }
        Some(DragPlacementCommit {
            template: self.active_template,
            zone_index: idx,
            zone: view.zones[idx],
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
            slots: vec![DragThumbSlot {
                rect: Rect::new(800, 14, 104, 64),
                template: ZoneTemplate::ThreeColumns,
            }],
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
            sm.hover_template(Point::new(820, 30), &view.slots),
            Some(ZoneTemplate::ThreeColumns)
        );
        assert_eq!(sm.active_template(), ZoneTemplate::ThreeColumns);
        assert_eq!(sm.hover_template(Point::new(820, 30), &view.slots), None);
    }
}
