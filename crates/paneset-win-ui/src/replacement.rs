use paneset_platform::windows::stage::bind_review;
use paneset_protocol::{
    DisplayId, LiveGroupInfo, Point, Rect, ReplacementGuard, WindowId, WindowInfo,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub group_id: u64,
    pub target_id: WindowId,
    pub source_id: WindowId,
    pub guard: ReplacementGuard,
    pub index: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct Choices {
    pub group: LiveGroupInfo,
    pub targets: Vec<Target>,
    pub selected: usize,
}

impl crate::state::Surface1State {
    pub(crate) fn replacement_source(&self) -> Option<WindowId> {
        let group = self.group.as_ref()?;
        let selected = self.selected();
        let [source] = &selected[..] else {
            return None;
        };
        let id = source.info.identity.id;
        (source.valid
            && !source.info.minimized
            && !source.info.elevated
            && !group.member_ids.contains(&id)
            && group.display_id == self.target_display
            && self.target_display_area()?.work_area == group.work_area)
            .then_some(id)
    }

    pub(crate) fn begin_replacement(&self) -> Option<Choices> {
        let source = self.replacement_source()?;
        Choices::bind(
            self.group.clone()?,
            source,
            self.candidates()
                .iter()
                .filter(|w| w.valid)
                .map(|w| &w.info),
        )
    }
}

impl Choices {
    pub fn bind<'a>(
        group: LiveGroupInfo,
        source: WindowId,
        windows: impl Iterator<Item = &'a WindowInfo> + Clone,
    ) -> Option<Self> {
        if group.member_ids.contains(&source)
            || group.member_ids.len() != group.member_bounds.len()
            || group.member_ids.len() < 2
        {
            return None;
        }
        let instance = |id| {
            let info = windows
                .clone()
                .find(|w| w.identity.id == id && !w.elevated && !w.minimized)?;
            bind_review(&info.identity).ok()
        };
        let source_instance = instance(source)?;
        let targets = group
            .member_ids
            .iter()
            .zip(&group.member_bounds)
            .enumerate()
            .map(|(index, (&target_id, &target_bounds))| {
                Some(Target {
                    group_id: group.id,
                    target_id,
                    source_id: source,
                    guard: ReplacementGuard {
                        source_instance,
                        target_instance: instance(target_id)?,
                        target_bounds,
                    },
                    index,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            group,
            targets,
            selected: 1,
        })
    }

    pub fn at(&self, display: DisplayId, work: Rect, point: Point) -> Option<Target> {
        if self.group.display_id != display || self.group.work_area != work {
            return None;
        }
        self.targets
            .iter()
            .find(|t| t.guard.target_bounds.contains(point))
            .copied()
    }
}
