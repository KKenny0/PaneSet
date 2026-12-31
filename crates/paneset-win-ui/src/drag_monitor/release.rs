use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropBlock {
    Unconfirmed,
    Stale,
    Window,
    Display,
    Toolbar,
    Gap,
    Changed,
}

impl DropBlock {
    pub(crate) fn message(self) -> &'static str {
        match self {
            Self::Unconfirmed => "未检测到鼠标主键松开，已保留移动后的位置",
            Self::Stale => "拖动结束信号超时，未排布",
            Self::Window => "窗口已变化，未排布",
            Self::Display => "显示区域已变化，请在目标屏重新拖动",
            Self::Toolbar => "模板栏只用于选择，请在高亮分区内松手",
            Self::Gap => "松手位置在分区外，已保留移动后的位置",
            Self::Changed => "目标分区已变化，未排布",
        }
    }
}

#[derive(Default)]
pub(super) struct ReleaseWait {
    pub(super) started: Option<Instant>,
    ended: bool,
}

const END_GRACE: Duration = Duration::from_millis(96);
const RELEASE_TTL: Duration = Duration::from_secs(1);

impl HookState {
    pub(super) fn can_present(&self) -> bool {
        !self.cancelled && self.release.is_none() && self.pending.is_none()
    }

    pub(super) fn publish_preview(&mut self, preview: Option<DragDestination>) -> bool {
        if self.can_present() {
            self.shown = preview;
            return true;
        }
        if self.cancelled || self.pending.is_some() || self.shown != preview {
            self.shown = None;
        }
        false
    }

    pub(super) fn confirmed_drop(
        &self,
        machine: &DragPlacementStateMachine,
        view: &DragZoneView,
        replacement: Option<crate::replacement::Target>,
        primary_down: bool,
    ) -> Result<DragDestination, DropBlock> {
        let (pointer, time) = self.release.ok_or(DropBlock::Unconfirmed)?;
        if self.cancelled || primary_down {
            return Err(DropBlock::Unconfirmed);
        }
        if time.elapsed() > RELEASE_TTL {
            return Err(DropBlock::Stale);
        }
        if self.pending.is_some() {
            return Err(DropBlock::Changed);
        }
        if !view.work_area.contains(pointer) {
            return Err(DropBlock::Display);
        }
        if view.toolbar.bounds.contains(pointer) {
            return Err(DropBlock::Toolbar);
        }
        let current = if let Some(target) = replacement {
            DragDestination::Replace(target)
        } else {
            let destination = machine.should_commit(view, true, false);
            if !view.zones.iter().any(|zone| zone.contains(pointer)) {
                return Err(DropBlock::Gap);
            }
            let zone = destination
                .filter(|d| d.zone.contains(pointer))
                .ok_or(DropBlock::Changed)?;
            DragDestination::Zone(zone)
        };
        if self.shown.as_ref() != Some(&current) {
            return Err(DropBlock::Changed);
        }
        Ok(current)
    }
}

impl DragMonitor {
    pub(super) fn blocked(&mut self, reason: DropBlock) -> DragOutcome {
        let outcome = DragOutcome::Blocked {
            reason,
            work_area: self.view.work_area,
            dpi: self.current_dpi,
        };
        self.finish();
        outcome
    }

    pub(super) fn settle(&mut self, hwnd: HWND, ended: bool) -> Option<DragOutcome> {
        let (release, cancelled, target) =
            HOOKS.with_borrow(|h| (h.release, h.cancelled, h.target));
        if cancelled || !self.overlay.is_visible() || (release.is_none() && target.is_none()) {
            self.finish();
            return None;
        }
        if !is_eligible_drag_window(hwnd)
            || self.owner != window_owner(hwnd)
            || unsafe { GetForegroundWindow() } != hwnd
        {
            return Some(self.blocked(DropBlock::Window));
        }
        if release.is_some_and(|(_, at)| at.elapsed() > RELEASE_TTL) {
            return Some(self.blocked(DropBlock::Stale));
        }
        self.wait.ended |= ended;
        let primary_down = logical_primary_button_down();
        if self.wait.ended && release.is_some() && !primary_down {
            let result = self.drop_request(hwnd);
            return match result {
                Ok(request) => {
                    self.finish();
                    Some(DragOutcome::Submit(request))
                }
                Err(reason) => Some(self.blocked(reason)),
            };
        }
        if release.is_none() && !is_modifier_held(self.modifier) {
            self.finish();
            return None;
        }
        if self.wait.ended && primary_down && release.is_none() {
            self.finish();
            return None;
        }
        if self.wait.started.get_or_insert_with(Instant::now).elapsed() >= END_GRACE
            && (release.is_none() || self.wait.ended)
        {
            return Some(self.blocked(DropBlock::Unconfirmed));
        }
        None
    }
}

pub(super) fn window_owner(hwnd: HWND) -> (u32, u32) {
    let mut pid = 0;
    let tid = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    (pid, tid)
}
