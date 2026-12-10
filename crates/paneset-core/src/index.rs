use std::collections::{HashMap, HashSet, VecDeque};

use paneset_protocol::{DisplayArea, DisplayId, WindowId, WindowIdentity, WindowInfo};

const MAX_FOCUS_HISTORY: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexEvent {
    FocusChanged(WindowId),
    WindowUpserted(WindowInfo),
    WindowDestroyed(WindowId),
}

/// In-memory hot index of displays, windows, generation tokens, and MRU focus stack.
#[derive(Debug, Default)]
pub struct WindowIndex {
    displays: Vec<DisplayArea>,
    windows: HashMap<WindowId, WindowInfo>,
    generations: HashMap<WindowId, u64>,
    next_generation: u64,
    focus_history: VecDeque<WindowId>,
    foreground: Option<WindowId>,
}

impl WindowIndex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn displays(&self) -> &[DisplayArea] {
        &self.displays
    }

    pub fn display(&self, id: DisplayId) -> Option<&DisplayArea> {
        self.displays.iter().find(|d| d.id == id)
    }

    pub fn primary_display(&self) -> Option<&DisplayArea> {
        self.displays
            .iter()
            .find(|d| d.is_primary)
            .or_else(|| self.displays.first())
    }

    pub fn foreground(&self) -> Option<WindowId> {
        self.foreground
    }

    pub fn window(&self, id: WindowId) -> Option<&WindowInfo> {
        self.windows.get(&id)
    }

    pub fn window_count(&self) -> usize {
        self.windows.values().filter(|w| !w.minimized).count()
    }

    pub fn list_windows(
        &self,
        display_id: Option<DisplayId>,
        include_minimized: bool,
    ) -> Vec<WindowInfo> {
        let mut out: Vec<WindowInfo> = self
            .windows
            .values()
            .filter(|w| display_id.is_none_or(|d| w.display_id == d))
            .filter(|w| include_minimized || !w.minimized)
            .cloned()
            .collect();
        out.sort_by_key(|w| {
            (
                if Some(w.identity.id) == self.foreground {
                    0u8
                } else {
                    1u8
                },
                w.bounds.y,
                w.bounds.x,
                w.identity.id.0,
            )
        });
        out
    }

    pub fn sync_displays(&mut self, displays: Vec<DisplayArea>) {
        self.displays = displays;
    }

    /// Reconciles a full window enumeration snapshot while preserving generation tokens for
    /// still-alive windows with matching `(pid, thread_id, started_ticks, class_name)`.
    pub fn sync_windows(&mut self, snapshot: Vec<WindowInfo>, foreground: Option<WindowId>) {
        let mut seen = HashSet::with_capacity(snapshot.len());
        let mut next_windows = HashMap::with_capacity(snapshot.len());

        for mut win in snapshot {
            let id = win.identity.id;
            seen.insert(id);
            let generation = match self.windows.get(&id) {
                Some(prev)
                    if prev.identity.pid == win.identity.pid
                        && prev.identity.thread_id == win.identity.thread_id
                        && prev.identity.started_ticks == win.identity.started_ticks
                        && prev.identity.class_name == win.identity.class_name =>
                {
                    prev.identity.generation
                }
                _ => self.bump_generation(id),
            };
            win.identity.generation = generation;
            next_windows.insert(id, win);
        }

        self.generations.retain(|id, _| seen.contains(id));
        self.windows = next_windows;
        self.focus_history.retain(|id| seen.contains(id));

        if let Some(fg) = foreground
            && self.windows.contains_key(&fg)
        {
            self.record_focus(fg);
        } else if let Some(fg) = self.foreground
            && !self.windows.contains_key(&fg)
        {
            self.foreground = self.focus_history.front().copied();
        }
    }

    pub fn apply_event(&mut self, event: IndexEvent) {
        match event {
            IndexEvent::FocusChanged(id) => {
                self.record_focus(id);
            }
            IndexEvent::WindowUpserted(mut win) => {
                let id = win.identity.id;
                let generation = match self.windows.get(&id) {
                    Some(prev)
                        if prev.identity.pid == win.identity.pid
                            && prev.identity.thread_id == win.identity.thread_id
                            && prev.identity.started_ticks == win.identity.started_ticks
                            && prev.identity.class_name == win.identity.class_name =>
                    {
                        prev.identity.generation
                    }
                    _ => self.bump_generation(id),
                };
                win.identity.generation = generation;
                self.windows.insert(id, win);
            }
            IndexEvent::WindowDestroyed(id) => {
                self.windows.remove(&id);
                self.generations.remove(&id);
                self.focus_history.retain(|&w| w != id);
                if self.foreground == Some(id) {
                    self.foreground = self.focus_history.front().copied();
                }
            }
        }
    }

    pub fn identity_matches(&self, expected: &WindowIdentity) -> bool {
        self.windows.get(&expected.id).is_some_and(|live| {
            let durable_match = live.identity.id == expected.id
                && live.identity.pid == expected.pid
                && live.identity.thread_id == expected.thread_id
                && live.identity.started_ticks == expected.started_ticks
                && live.identity.class_name == expected.class_name;
            durable_match
                && (expected.generation == 0 || live.identity.generation == expected.generation)
        })
    }

    /// Returns up to `count` eligible non-minimized windows ordered by most-recent focus.
    /// Falls back to spatial order if focus history has fewer entries than `count`.
    pub fn mru_targets(&self, count: usize, display_id: Option<DisplayId>) -> Vec<WindowInfo> {
        let cap = count.min(self.windows.len());
        let mut chosen = Vec::with_capacity(cap);
        let mut picked = HashSet::with_capacity(cap);

        for id in &self.focus_history {
            if chosen.len() >= count {
                break;
            }
            if let Some(win) = self.windows.get(id)
                && !win.minimized
                && !win.hidden_by_paneset
                && display_id.is_none_or(|d| win.display_id == d)
                && picked.insert(*id)
            {
                chosen.push(win.clone());
            }
        }

        if chosen.len() < count {
            for win in self.list_windows(display_id, false) {
                if chosen.len() >= count {
                    break;
                }
                if !win.hidden_by_paneset && picked.insert(win.identity.id) {
                    chosen.push(win);
                }
            }
        }

        chosen
    }

    /// Eligible windows on one display, foreground first then Y/X order (matches C# A-action).
    pub fn screen_targets(&self, display_id: DisplayId) -> Vec<WindowInfo> {
        self.list_windows(Some(display_id), false)
            .into_iter()
            .filter(|w| !w.hidden_by_paneset)
            .collect()
    }

    fn record_focus(&mut self, id: WindowId) {
        self.foreground = Some(id);
        self.focus_history.retain(|&w| w != id);
        self.focus_history.push_front(id);
        while self.focus_history.len() > MAX_FOCUS_HISTORY {
            self.focus_history.pop_back();
        }
    }

    fn bump_generation(&mut self, id: WindowId) -> u64 {
        self.next_generation += 1;
        let generation = self.next_generation;
        self.generations.insert(id, generation);
        generation
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paneset_protocol::Rect;

    fn make_win(id: u64, pid: u32, title: &str, x: i32, y: i32) -> WindowInfo {
        WindowInfo {
            identity: WindowIdentity {
                id: WindowId(id),
                pid,
                thread_id: 1,
                started_ticks: 100,
                class_name: "Win".into(),
                generation: 0,
            },
            app_name: "App".into(),
            title: title.into(),
            bounds: Rect::new(x, y, 800, 600),
            normal_bounds: None,
            display_id: DisplayId(1),
            maximized: false,
            minimized: false,
            elevated: false,
            hidden_by_paneset: false,
        }
    }

    #[test]
    fn mru_tracks_focus_and_prunes_destroyed() {
        let mut idx = WindowIndex::new();
        idx.sync_windows(
            vec![
                make_win(1, 10, "A", 0, 0),
                make_win(2, 20, "B", 100, 0),
                make_win(3, 30, "C", 200, 0),
            ],
            Some(WindowId(1)),
        );
        idx.apply_event(IndexEvent::FocusChanged(WindowId(3)));
        idx.apply_event(IndexEvent::FocusChanged(WindowId(2)));

        let mru = idx.mru_targets(2, None);
        assert_eq!(mru.len(), 2);
        assert_eq!(mru[0].identity.id, WindowId(2));
        assert_eq!(mru[1].identity.id, WindowId(3));

        idx.apply_event(IndexEvent::WindowDestroyed(WindowId(2)));
        let mru_after = idx.mru_targets(2, None);
        assert_eq!(mru_after[0].identity.id, WindowId(3));
        assert_eq!(mru_after[1].identity.id, WindowId(1));
    }

    #[test]
    fn handle_reuse_bumps_generation_and_breaks_old_identity() {
        let mut idx = WindowIndex::new();
        idx.sync_windows(vec![make_win(7, 100, "Old", 0, 0)], Some(WindowId(7)));
        let old_identity = idx.window(WindowId(7)).unwrap().identity.clone();
        assert!(idx.identity_matches(&old_identity));

        // Same handle 7, different PID => recycled handle
        idx.sync_windows(vec![make_win(7, 999, "New", 0, 0)], Some(WindowId(7)));
        assert!(!idx.identity_matches(&old_identity));
        assert_ne!(
            idx.window(WindowId(7)).unwrap().identity.generation,
            old_identity.generation
        );
    }

    #[test]
    fn minimized_windows_excluded_from_active_counts_and_included_on_request() {
        let mut idx = WindowIndex::new();
        let active = make_win(1, 10, "Active", 0, 0);
        let mut min_win = make_win(2, 20, "Minimized", 100, 0);
        min_win.minimized = true;
        idx.sync_windows(vec![active, min_win], Some(WindowId(1)));

        assert_eq!(idx.window_count(), 1);
        assert_eq!(idx.list_windows(None, false).len(), 1);
        assert_eq!(idx.list_windows(None, true).len(), 2);
        assert_eq!(idx.mru_targets(2, None).len(), 1);
        assert_eq!(idx.screen_targets(DisplayId(1)).len(), 1);
    }
}
