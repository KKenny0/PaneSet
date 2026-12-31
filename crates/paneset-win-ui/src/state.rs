use paneset_core::layout::{DEFAULT_GAP, arrange, validate_min_size};
use paneset_core::{OverviewItem, OverviewPreview, OverviewSelection};
use paneset_protocol::{
    ArrangementKind, DaemonStatus, DisplayArea, DisplayId, Rect, SnapshotSummary, WindowId,
    WindowInfo,
};

use crate::ime_input::SearchInputState;
use crate::layout_box::DipRect;
use crate::settings::{DragModifier, HotkeyConfig, HotkeySlot, ThemePreference};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowScope {
    AllScreens,
    TargetScreen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusZone {
    Initial,
    Search,
    Grid,
    #[cfg(feature = "panels-preview")]
    Control(HitTarget),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HudNotice {
    pub severity: NoticeSeverity,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyConflict {
    pub action_label: String,
    pub shortcut: String,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Shortcuts,
    General,
    Layout,
    LiveGroup,
    Appearance,
    Diagnostics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitTarget {
    CloseHud,
    EnterStage,
    ToggleOutput,
    #[cfg(feature = "panels-preview")]
    ToggleOutputPause,
    #[cfg(feature = "panels-preview")]
    BeginReplacement,
    #[cfg(feature = "panels-preview")]
    SelectReplacement(usize),
    #[cfg(feature = "panels-preview")]
    ConfirmReplacement,
    #[cfg(feature = "panels-preview")]
    CancelReplacement,
    StageSelect(WindowId),
    ReleaseStage(WindowId),
    ExitStage,
    SearchBox,
    SearchClear,
    MruQuick(usize),
    Scope(WindowScope),
    OpenSettings,
    CandidateCard(usize),
    ToggleMinimized,
    DismissNotice,
    DisplayTile(DisplayId),
    LayoutKind(ArrangementKind),
    #[cfg(feature = "panels-preview")]
    ToggleOrder,
    #[cfg(feature = "panels-preview")]
    PreviewWindow(usize),
    RotateSelected,
    MoveSelected(usize, isize),
    RemoveSelected(usize),
    ToggleLiveGroup,
    CommitArrange,
    UndoLatest,
    TraySummonHud,
    TrayMru2,
    TraySelectScreen,
    TrayArrangeScreen,
    TrayUndoLatest,
    TrayRestoreSnapshot(usize),
    TrayOpenSettings,
    TrayRefresh,
    TrayQuit,
    SettingsTab(SettingsTab),
    SettingsRecordHotkey(HotkeySlot),
    SettingsToggleHotkey(HotkeySlot),
    SettingsFixPhotoshopUndo,
    SettingsToggleDragEnabled,
    SettingsDragModifier(DragModifier),
    SettingsGap(i32),
    SettingsDefaultLayout(ArrangementKind),
    SettingsToggleDefaultLiveGroup,
    SettingsTheme(ThemePreference),
    SettingsTransparency,
    SettingsTransparencyStep(i8),
    SettingsToggleStartup,
    SettingsResetDefaults,
    SettingsClose,
    ToastUndo,
    ToastDismiss,
    LiveGroupSyncScroll,
    LiveGroupSwap,
    LiveGroupDissolve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitRegion {
    pub rect: DipRect,
    pub target: HitTarget,
}

#[derive(Debug, Clone, Default)]
pub struct HitMap {
    regions: Vec<HitRegion>,
}

impl HitMap {
    pub fn clear(&mut self) {
        self.regions.clear();
    }

    pub fn push(&mut self, rect: DipRect, target: HitTarget) {
        if !rect.is_empty() {
            self.regions.push(HitRegion { rect, target });
        }
    }

    pub fn clip(&mut self, viewport: DipRect) {
        self.regions.retain_mut(|region| {
            let Some(rect) = region.rect.intersect(viewport) else {
                return false;
            };
            region.rect = rect;
            true
        })
    }
    #[cfg(windows)]
    pub fn feedback(
        &self,
        p: &mut crate::d2d::FramePainter<'_>,
        hover: Option<HitTarget>,
        pal: &crate::theme::Palette,
    ) {
        let down = crate::hotkeys::logical_primary_button_down();
        for (i, r) in self.regions.iter().enumerate() {
            let alpha = if Some(r.target) != hover {
                0.
            } else if down {
                0.14
            } else {
                0.035
            };
            let a = p.motion.value(crate::motion::Track::Feedback(i), alpha);
            if a > 0. {
                p.fill_rounded_rect(r.rect, 8., pal.ink_primary.with_alpha(a))
            }
        }
    }
    #[cfg(all(windows, feature = "panels-preview"))]
    pub(crate) fn targets(&self) -> impl Iterator<Item = HitTarget> + '_ {
        self.regions.iter().map(|region| region.target)
    }

    pub fn bounds_for(&self, target: HitTarget) -> Option<DipRect> {
        self.regions
            .iter()
            .find(|r| r.target == target)
            .map(|r| r.rect)
    }
    pub fn hit_test(&self, x: f32, y: f32) -> Option<HitTarget> {
        self.regions
            .iter()
            .rev()
            .find(|r| r.rect.contains(x, y))
            .map(|r| r.target)
    }
}

#[cfg(feature = "panels-preview")]
struct SelectionEdit {
    candidate: usize,
    previous_order: Option<usize>,
}

pub struct Surface1State {
    pub displays: Vec<DisplayArea>,
    pub target_display: DisplayId,
    pub scope: WindowScope,
    pub layout_kind: ArrangementKind,
    pub create_live_group: bool,
    pub gap_px: i32,
    pub undo_shortcut: String,
    pub search: SearchInputState,
    pub focus_zone: FocusZone,
    pub focused_filtered_idx: usize,
    pub scroll_y: f32,
    pub max_scroll_y: f32,
    #[cfg(feature = "panels-preview")]
    pub(crate) order_expanded: bool,
    pub queue_offset: usize,
    pub queue_limit: usize,
    pub(crate) reveal_selected: Option<usize>,
    selection_edited: bool,
    #[cfg(feature = "panels-preview")]
    selection_history: Vec<SelectionEdit>,
    pub hovered: Option<HitTarget>,
    pub minimized_windows: Vec<WindowInfo>,
    pub minimized_expanded: bool,
    pub snapshots: Vec<SnapshotSummary>,
    pub notice: Option<HudNotice>,
    pub stage: Option<paneset_protocol::StageStatus>,
    pub stage_output_active: bool,
    #[cfg(feature = "panels-preview")]
    pub stage_output_paused: bool,
    #[cfg(all(windows, feature = "panels-preview"))]
    pub(crate) group: Option<paneset_protocol::LiveGroupInfo>,
    #[cfg(all(windows, feature = "panels-preview"))]
    pub(crate) replacement: Option<crate::replacement::Choices>,
    pub stage_capture_excluded: bool,
    pub stage_selection: Option<WindowId>,
    #[cfg(all(windows, feature = "paper-ui"))]
    pub(crate) titles: crate::d2d::titles::Titles,
    selection: OverviewSelection,
    foreground_id: Option<WindowId>,
}

impl Surface1State {
    pub fn new(
        displays: Vec<DisplayArea>,
        all_windows: Vec<WindowInfo>,
        foreground: Option<WindowId>,
        fallback_display: Option<DisplayId>,
        snapshots: Vec<SnapshotSummary>,
        initial_layout: ArrangementKind,
    ) -> Self {
        let mut active = Vec::new();
        let mut minimized_windows = Vec::new();
        for win in all_windows {
            if win.minimized {
                minimized_windows.push(win);
            } else {
                active.push(win);
            }
        }

        let fg_candidate =
            foreground.and_then(|fg| active.iter().find(|w| w.identity.id == fg && !w.elevated));
        let target_display = fg_candidate
            .map(|w| w.display_id)
            .filter(|id| displays.iter().any(|d| d.id == *id))
            .or_else(|| fallback_display.filter(|id| displays.iter().any(|d| d.id == *id)))
            .or_else(|| displays.iter().find(|d| d.is_primary).map(|d| d.id))
            .or_else(|| displays.first().map(|d| d.id))
            .unwrap_or(DisplayId(0));

        let work_area = displays
            .iter()
            .find(|d| d.id == target_display)
            .map(|d| d.work_area)
            .unwrap_or_else(|| Rect::new(0, 0, 1920, 1080));

        let preselect_fg = fg_candidate.map(|w| w.identity.id);
        let selection = OverviewSelection::new(active, preselect_fg, work_area);

        Self {
            displays,
            target_display,
            scope: WindowScope::AllScreens,
            layout_kind: initial_layout,
            create_live_group: false,
            gap_px: DEFAULT_GAP,
            undo_shortcut: "Ctrl+Alt+Z".into(),
            search: SearchInputState::default(),
            focus_zone: if cfg!(feature = "paper-ui") {
                FocusZone::Grid
            } else {
                FocusZone::Initial
            },
            focused_filtered_idx: 0,
            scroll_y: 0.0,
            max_scroll_y: 0.0,
            #[cfg(feature = "panels-preview")]
            order_expanded: false,
            queue_offset: 0,
            queue_limit: 0,
            reveal_selected: None,
            selection_edited: false,
            #[cfg(feature = "panels-preview")]
            selection_history: Vec::new(),
            hovered: None,
            minimized_windows,
            minimized_expanded: false,
            snapshots,
            notice: None,
            stage: None,
            stage_output_active: false,
            #[cfg(feature = "panels-preview")]
            stage_output_paused: false,
            #[cfg(all(windows, feature = "panels-preview"))]
            group: None,
            #[cfg(all(windows, feature = "panels-preview"))]
            replacement: None,
            stage_capture_excluded: false,
            stage_selection: None,
            #[cfg(all(windows, feature = "paper-ui"))]
            titles: Self::title_index(&selection),
            selection,
            foreground_id: preselect_fg,
        }
    }

    pub fn stage_controls(&self) -> bool {
        self.stage
            .as_ref()
            .is_some_and(|s| s.phase != paneset_protocol::StagePhase::Idle)
    }

    pub fn foreground_id(&self) -> Option<WindowId> {
        self.foreground_id
    }

    #[cfg(all(windows, feature = "paper-ui"))]
    fn title_index(selection: &OverviewSelection) -> crate::d2d::titles::Titles {
        crate::d2d::titles::Titles::new(
            selection
                .candidates()
                .iter()
                .map(|w| (w.info.app_name.as_str(), w.info.title.as_str())),
        )
    }
    pub fn candidates(&self) -> &[OverviewItem] {
        self.selection.candidates()
    }

    pub fn selected(&self) -> Vec<&OverviewItem> {
        self.selection.selected()
    }

    pub fn selected_candidate_indices(&self) -> Vec<usize> {
        let mut pairs: Vec<(usize, usize)> = (0..self.selection.candidates().len())
            .filter_map(|idx| self.selection.order_of(idx).map(|ord| (ord, idx)))
            .collect();
        pairs.sort_by_key(|(ord, _)| *ord);
        pairs.into_iter().map(|(_, idx)| idx).collect()
    }

    pub fn selected_window_ids(&self) -> Vec<WindowId> {
        self.selection
            .selected()
            .into_iter()
            .map(|item| item.info.identity.id)
            .collect()
    }

    pub fn order_of(&self, candidate_idx: usize) -> Option<usize> {
        self.selection.order_of(candidate_idx)
    }

    pub fn target_display_area(&self) -> Option<&DisplayArea> {
        self.displays.iter().find(|d| d.id == self.target_display)
    }

    pub fn display_short_tag(&self, id: DisplayId) -> String {
        self.displays
            .iter()
            .position(|d| d.id == id)
            .map(|idx| format!("D{}", idx + 1))
            .unwrap_or_else(|| "D?".into())
    }

    pub fn display_badge_tag(&self, id: DisplayId) -> String {
        self.displays
            .iter()
            .enumerate()
            .find(|(_, d)| d.id == id)
            .map(|(idx, d)| {
                if d.is_primary {
                    format!("主屏 D{}", idx + 1)
                } else {
                    format!("副屏 D{}", idx + 1)
                }
            })
            .unwrap_or_else(|| "其他屏".into())
    }

    pub fn filtered_candidate_indices(&self) -> Vec<usize> {
        let query_matches = self.selection.filter(self.search.filter_query());
        match self.scope {
            WindowScope::AllScreens => query_matches,
            WindowScope::TargetScreen => query_matches
                .into_iter()
                .filter(|&idx| {
                    self.selection.candidates()[idx].info.display_id == self.target_display
                })
                .collect(),
        }
    }

    pub fn clamp_focus(&mut self) {
        let len = self.filtered_candidate_indices().len();
        if len == 0 {
            self.focused_filtered_idx = 0;
        } else if self.focused_filtered_idx >= len {
            self.focused_filtered_idx = len - 1;
        }
    }

    pub fn focused_candidate(&self) -> Option<usize> {
        self.filtered_candidate_indices()
            .get(self.focused_filtered_idx)
            .copied()
    }

    pub fn can_quick_arrange(&self) -> bool {
        !self.selection_edited
            && self.search.is_empty()
            && matches!(self.focus_zone, FocusZone::Initial | FocusZone::Grid)
            && self.scope == WindowScope::AllScreens
    }

    pub fn search_changed(&mut self) {
        self.focus_zone = FocusZone::Search;
        self.reset_grid();
        self.notice = None;
    }

    fn reset_grid(&mut self) {
        self.scroll_y = 0.;
        self.focused_filtered_idx = 0;
        self.hovered = None;
    }

    pub fn focus_candidate(&mut self, candidate_idx: usize) {
        if let Some(pos) = self
            .filtered_candidate_indices()
            .iter()
            .position(|&i| i == candidate_idx)
        {
            self.focused_filtered_idx = pos;
            self.focus_zone = FocusZone::Grid;
        }
    }

    pub fn toggle_candidate(&mut self, candidate_idx: usize) {
        let Some(item) = self.selection.candidates().get(candidate_idx) else {
            return;
        };
        if item.info.elevated {
            self.notice = Some(HudNotice {
                severity: NoticeSeverity::Warning,
                text: format!(
                    "「{}」以管理员权限运行（Windows UIPI 边界），普通权限下无法排布。",
                    item.info.title
                ),
            });
            return;
        }
        if !item.valid && self.order_of(candidate_idx).is_none() {
            return;
        }
        self.notice = None;
        self.selection_edited = true;
        let previous_order = self.selection.order_of(candidate_idx);
        #[cfg(feature = "panels-preview")]
        self.selection_history.push(SelectionEdit {
            candidate: candidate_idx,
            previous_order,
        });
        let currently_selected = previous_order.is_some();
        self.selection
            .set_selected(candidate_idx, !currently_selected);
        self.reveal_selected = self.order_of(candidate_idx);
    }

    #[cfg(feature = "panels-preview")]
    pub(crate) fn undo_selection(&mut self) -> bool {
        let Some(SelectionEdit {
            candidate,
            previous_order,
        }) = self.selection_history.pop()
        else {
            return false;
        };
        if previous_order.is_some() {
            let item = &self.candidates()[candidate];
            if !item.valid || item.info.elevated {
                self.notice = Some(HudNotice {
                    severity: NoticeSeverity::Warning,
                    text: "该窗口已不可用，无法重新选中".into(),
                });
                return true;
            }
        }
        self.selection
            .set_selected(candidate, previous_order.is_some());
        if let Some(previous) = previous_order
            && let Some(now) = self.order_of(candidate)
        {
            self.selection
                .move_selected(candidate, previous as isize - now as isize);
        }
        self.reveal_selected = self.order_of(candidate);
        self.focus_candidate(candidate);
        self.notice = None;
        true
    }

    pub fn toggle_focused(&mut self) {
        let filtered = self.filtered_candidate_indices();
        if let Some(&cand_idx) = filtered.get(self.focused_filtered_idx) {
            self.toggle_candidate(cand_idx);
        }
    }

    pub fn move_selected(&mut self, candidate_idx: usize, delta: isize) {
        #[cfg(feature = "panels-preview")]
        let previous_order = self.order_of(candidate_idx);
        self.selection.move_selected(candidate_idx, delta);
        #[cfg(feature = "panels-preview")]
        if previous_order != self.order_of(candidate_idx) {
            self.selection_history.push(SelectionEdit {
                candidate: candidate_idx,
                previous_order,
            });
        }
        if let Some(order) = self.order_of(candidate_idx) {
            self.selection_edited = true;
            self.reveal_selected = Some(order);
        }
    }

    pub fn rotate_selected(&mut self) {
        let ordered = self.selected_candidate_indices();
        if ordered.len() < 2 {
            return;
        }
        let first = ordered[0];
        let steps = (ordered.len() - 1) as isize;
        self.move_selected(first, steps);
    }

    pub fn set_target_display(&mut self, display_id: DisplayId) {
        if self.displays.iter().any(|d| d.id == display_id) {
            self.target_display = display_id;
            if self.scope == WindowScope::TargetScreen {
                self.reset_grid();
            }
        }
    }

    pub fn set_scope(&mut self, scope: WindowScope) {
        self.scope = scope;
        self.reset_grid();
    }

    pub fn set_layout_kind(&mut self, kind: ArrangementKind) {
        self.layout_kind = kind;
    }

    pub fn refresh_world(
        &mut self,
        displays: Vec<DisplayArea>,
        all_windows: Vec<WindowInfo>,
        snapshots: Vec<SnapshotSummary>,
        notice: HudNotice,
    ) {
        if !displays.is_empty() {
            self.displays = displays;
            if !self.displays.iter().any(|d| d.id == self.target_display) {
                self.target_display = self
                    .displays
                    .iter()
                    .find(|d| d.is_primary)
                    .or_else(|| self.displays.first())
                    .map(|d| d.id)
                    .unwrap_or(DisplayId(0));
            }
        }
        let mut active = Vec::new();
        let mut minimized = Vec::new();
        for win in all_windows {
            if win.minimized {
                minimized.push(win);
            } else {
                active.push(win);
            }
        }
        self.selection.refresh(&active);
        #[cfg(all(windows, feature = "paper-ui"))]
        {
            self.titles = Self::title_index(&self.selection);
        }
        self.minimized_windows = minimized;
        self.snapshots = snapshots;
        self.notice = Some(notice);
        self.clamp_focus();
    }

    pub fn navigate_grid(&mut self, delta: isize) {
        let len = self.filtered_candidate_indices().len();
        if len == 0 {
            self.focused_filtered_idx = 0;
            return;
        }
        if self.focus_zone == FocusZone::Search {
            self.focus_zone = FocusZone::Grid;
            return;
        }
        let current = self.focused_filtered_idx as isize;
        let next = (current + delta).clamp(0, (len - 1) as isize);
        self.focused_filtered_idx = next as usize;
    }

    pub fn evaluate_preview(&self) -> OverviewPreview {
        let selected = self.selection.selected();
        let has_invalid = selected.iter().any(|item| !item.valid);
        let selected_count = selected.len();
        let work_area = self
            .target_display_area()
            .map(|d| d.work_area)
            .unwrap_or_else(|| Rect::new(0, 0, 1920, 1080));

        let mut message = if has_invalid {
            "成员已失效，请移出失效窗口。".to_string()
        } else if selected_count < 2 {
            "在左侧勾选至少 2 扇窗口".to_string()
        } else {
            "编号对应位置 · Enter 确认排布".to_string()
        };

        match arrange(
            work_area,
            selected_count.max(2),
            self.layout_kind,
            self.gap_px,
        ) {
            Ok(areas) => {
                let fits = validate_min_size(&areas).is_ok();
                if selected_count >= 2 && !fits {
                    message = "目标窗口小于 240×160，请减少选择或改用网格。".to_string();
                }
                let mut can_confirm =
                    selected_count >= 2 && !has_invalid && fits && !self.search.is_composing();
                if !self.search.committed().trim().is_empty() {
                    match self.focused_candidate() {
                        None => {
                            message = "没有匹配的窗口，按 Esc 清空搜索".into();
                            can_confirm = false;
                        }
                        Some(idx) if self.order_of(idx).is_none() => {
                            message = "按 Shift+Enter 加入搜索结果，或按 Esc 清空搜索".into();
                            can_confirm = false;
                        }
                        _ => {}
                    }
                }
                let preview_areas = if has_invalid || selected_count == 0 {
                    Vec::new()
                } else {
                    areas.into_iter().take(selected_count).collect()
                };
                OverviewPreview {
                    can_confirm,
                    areas: preview_areas,
                    message,
                }
            }
            Err(err) => OverviewPreview {
                can_confirm: false,
                areas: Vec::new(),
                message: err.to_string(),
            },
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TrayPopoverState {
    pub status: Option<DaemonStatus>,
    pub snapshots: Vec<SnapshotSummary>,
    pub hotkeys: HotkeyConfig,
    pub hotkey_conflicts: Vec<HotkeyConflict>,
    pub last_notice: Option<HudNotice>,
    pub hovered: Option<HitTarget>,
    pub spawned_daemon: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use paneset_protocol::WindowIdentity;

    fn display(id: u64, x: i32, primary: bool) -> DisplayArea {
        DisplayArea {
            id: DisplayId(id),
            name: format!("显示器 {id}"),
            work_area: Rect::new(x, 40, 2560, 1400),
            bounds: Rect::new(x, 0, 2560, 1440),
            scale_factor: 1.0,
            is_primary: primary,
        }
    }

    fn window(
        id: u64,
        app: &str,
        title: &str,
        display_id: u64,
        minimized: bool,
        elevated: bool,
    ) -> WindowInfo {
        WindowInfo {
            identity: WindowIdentity {
                id: WindowId(id),
                pid: id as u32,
                thread_id: 1,
                started_ticks: 100,
                class_name: "TestClass".into(),
                generation: 1,
            },
            app_name: app.into(),
            title: title.into(),
            bounds: Rect::new(100 * id as i32, 100, 900, 700),
            normal_bounds: None,
            display_id: DisplayId(display_id),
            maximized: false,
            minimized,
            elevated,
            hidden_by_paneset: false,
        }
    }

    #[test]
    fn surface1_splits_minimized_blocks_uipi_and_rotates_selection() {
        let displays = vec![display(1, 0, true), display(2, 2560, false)];
        let windows = vec![
            window(1, "Code", "main.rs", 1, false, false),
            window(2, "Chrome", "Issue #2", 2, false, false),
            window(3, "Taskmgr", "任务管理器", 1, false, true),
            window(4, "Notepad", "draft.txt", 1, true, false),
        ];

        let mut state = Surface1State::new(
            displays,
            windows,
            Some(WindowId(1)),
            None,
            Vec::new(),
            ArrangementKind::Automatic,
        );
        assert_eq!(state.candidates().len(), 3);
        assert_eq!(state.minimized_windows.len(), 1);
        assert_eq!(state.selected_window_ids(), vec![WindowId(1)]);

        let uipi_idx = state
            .candidates()
            .iter()
            .position(|c| c.info.identity.id == WindowId(3))
            .unwrap();
        state.toggle_candidate(uipi_idx);
        assert!(state.notice.is_some());
        assert_eq!(state.selected_window_ids(), vec![WindowId(1)]);

        let chrome_idx = state
            .candidates()
            .iter()
            .position(|c| c.info.identity.id == WindowId(2))
            .unwrap();
        state.toggle_candidate(chrome_idx);
        assert!(state.notice.is_none());
        assert_eq!(state.selected_window_ids(), vec![WindowId(1), WindowId(2)]);
        assert!(state.evaluate_preview().can_confirm);

        state.rotate_selected();
        assert_eq!(state.selected_window_ids(), vec![WindowId(2), WindowId(1)]);

        state.set_scope(WindowScope::TargetScreen);
        let filtered = state.filtered_candidate_indices();
        assert_eq!(filtered.len(), 2);
        assert_eq!(state.selected_window_ids(), vec![WindowId(2), WindowId(1)]);

        let moved_windows = vec![
            window(1, "Code", "main.rs", 1, false, false),
            window(2, "Chrome", "Issue #2", 1, false, false),
            window(3, "Taskmgr", "任务管理器", 1, false, true),
        ];
        state.refresh_world(
            vec![display(1, 0, true), display(2, 2560, false)],
            moved_windows,
            Vec::new(),
            HudNotice {
                severity: NoticeSeverity::Info,
                text: "已恢复".into(),
            },
        );
        assert_eq!(state.filtered_candidate_indices().len(), 3);
        assert_eq!(state.selected_window_ids(), vec![WindowId(2), WindowId(1)]);
    }

    #[test]
    fn hit_map_prefers_topmost_region() {
        let mut map = HitMap::default();
        map.push(DipRect::new(0.0, 0.0, 200.0, 100.0), HitTarget::SearchBox);
        map.push(
            DipRect::new(170.0, 10.0, 20.0, 20.0),
            HitTarget::SearchClear,
        );
        assert_eq!(map.hit_test(175.0, 15.0), Some(HitTarget::SearchClear));
        assert_eq!(map.hit_test(50.0, 50.0), Some(HitTarget::SearchBox));
        assert_eq!(map.hit_test(250.0, 50.0), None);
    }

    #[cfg(windows)]
    #[test]
    fn thumbnail_bounds_follow_work_area_and_scale() {
        use crate::{hud_overview::compute_grid_thumb_slots, layout_box::DpiScale};
        for (w, h) in [(1366., 728.), (1920., 1040.), (2560., 1400.)] {
            for dpi in [96, 120, 144, 192] {
                let scale = DpiScale::from_dpi(dpi);
                let bounds = DipRect::new(
                    0.,
                    0.,
                    (scale.to_dip(w) - 32.).min(1240.),
                    (scale.to_dip(h) - 16.).min(800.),
                );
                for count in [0, 1, 6, 30] {
                    let mut state = Surface1State::new(
                        vec![display(1, 0, true)],
                        (1..=count)
                            .map(|i| window(i, "应用", "文档", 1, false, false))
                            .collect(),
                        None,
                        None,
                        vec![],
                        ArrangementKind::Automatic,
                    );
                    for offset in [0., f32::MAX] {
                        state.scroll_y = offset;
                        let (slots, viewport) = compute_grid_thumb_slots(bounds, scale, &mut state);
                        assert_eq!(slots.len(), count as usize);
                        assert!(viewport.h > 0. && viewport.w > 0.);
                        for (i, slot) in slots.iter().enumerate() {
                            assert!(
                                slot.slot_px.left >= slot.viewport_px.left
                                    && slot.slot_px.right <= slot.viewport_px.right
                            );
                            assert!(slot.slot_px.height() > 0 && slot.slot_px.width() > 0);
                            assert!(
                                slots[..i]
                                    .iter()
                                    .all(|other| other.slot_px.intersect(slot.slot_px).is_none())
                            );
                        }
                        if count > 0 {
                            let edge = if offset == 0. {
                                slots.first()
                            } else {
                                slots.last()
                            }
                            .unwrap();
                            assert!(edge.slot_px.intersect(edge.viewport_px).is_some());
                        }
                    }
                }
            }
        }
    }
}
