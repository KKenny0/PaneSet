use paneset_protocol::{ArrangementKind, Rect, WindowId, WindowInfo};

use crate::layout::{DEFAULT_GAP, arrange, validate_min_size};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverviewItem {
    pub info: WindowInfo,
    pub valid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverviewPreview {
    pub can_confirm: bool,
    pub areas: Vec<Rect>,
    pub message: String,
}

/// Pure overview selection session with stable candidate order (foreground first, then Y/X).
#[derive(Debug, Clone)]
pub struct OverviewSelection {
    work_area: Rect,
    candidates: Vec<OverviewItem>,
    selected_indices: Vec<usize>,
}

impl OverviewSelection {
    pub fn new(candidates: Vec<WindowInfo>, foreground: Option<WindowId>, work_area: Rect) -> Self {
        let mut indexed: Vec<(usize, WindowInfo)> = candidates.into_iter().enumerate().collect();
        indexed.sort_by_key(|(idx, win)| {
            (
                if Some(win.identity.id) == foreground {
                    0u8
                } else {
                    1u8
                },
                win.bounds.y,
                win.bounds.x,
                *idx,
            )
        });
        let items: Vec<OverviewItem> = indexed
            .into_iter()
            .map(|(_, info)| OverviewItem { info, valid: true })
            .collect();
        let mut selected_indices = Vec::new();
        if let Some(fg) = foreground
            && let Some(pos) = items.iter().position(|item| item.info.identity.id == fg)
        {
            selected_indices.push(pos);
        }
        Self {
            work_area,
            candidates: items,
            selected_indices,
        }
    }

    pub fn candidates(&self) -> &[OverviewItem] {
        &self.candidates
    }

    pub fn selected(&self) -> Vec<&OverviewItem> {
        self.selected_indices
            .iter()
            .map(|&idx| &self.candidates[idx])
            .collect()
    }

    pub fn order_of(&self, candidate_idx: usize) -> Option<usize> {
        self.selected_indices
            .iter()
            .position(|&i| i == candidate_idx)
            .map(|p| p + 1)
    }

    pub fn set_selected(&mut self, candidate_idx: usize, value: bool) -> bool {
        let Some(item) = self.candidates.get(candidate_idx) else {
            return false;
        };
        if value {
            if item.valid && !self.selected_indices.contains(&candidate_idx) {
                self.selected_indices.push(candidate_idx);
            }
        } else {
            self.selected_indices.retain(|&i| i != candidate_idx);
        }
        true
    }

    pub fn move_selected(&mut self, candidate_idx: usize, delta: isize) {
        let Some(pos) = self
            .selected_indices
            .iter()
            .position(|&i| i == candidate_idx)
        else {
            return;
        };
        let Some(next) = pos.checked_add_signed(delta) else {
            return;
        };
        if next >= self.selected_indices.len() {
            return;
        }
        let item = self.selected_indices.remove(pos);
        self.selected_indices.insert(next, item);
    }

    pub fn filter(&self, query: &str) -> Vec<usize> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return (0..self.candidates.len()).collect();
        }
        self.candidates
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                item.info.title.to_lowercase().contains(&q)
                    || item.info.app_name.to_lowercase().contains(&q)
            })
            .map(|(idx, _)| idx)
            .collect()
    }

    pub fn refresh(&mut self, current: &[WindowInfo]) {
        for item in &mut self.candidates {
            if let Some(updated) = current.iter().find(|w| w.identity == item.info.identity) {
                item.valid = true;
                item.info = updated.clone();
            } else {
                item.valid = false;
            }
        }
    }

    pub fn evaluate(&self, kind: ArrangementKind) -> OverviewPreview {
        let has_invalid = self
            .selected_indices
            .iter()
            .any(|&idx| !self.candidates[idx].valid);
        let selected_count = self.selected_indices.len();
        let mut message = if has_invalid {
            "成员已失效，请取消该成员或等待其恢复。".to_string()
        } else if selected_count < 2 {
            "至少选择两扇窗口。".to_string()
        } else {
            "编号对应顺序。Enter 确认，Esc 取消。".to_string()
        };

        match arrange(self.work_area, selected_count.max(2), kind, DEFAULT_GAP) {
            Ok(areas) => {
                let fits = validate_min_size(&areas).is_ok();
                if selected_count >= 2 && !fits {
                    message = "目标窗口尺寸过小，请减少选择或改用网格。".to_string();
                }
                let can_confirm = selected_count >= 2 && !has_invalid && fits;
                let preview_areas = if has_invalid {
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

#[cfg(test)]
mod tests {
    use super::*;
    use paneset_protocol::{DisplayId, WindowIdentity};

    fn win(id: u64, title: &str, app: &str, x: i32, y: i32) -> WindowInfo {
        WindowInfo {
            identity: WindowIdentity {
                id: WindowId(id),
                pid: id as u32,
                thread_id: 1,
                started_ticks: 1000,
                class_name: "Test".into(),
                generation: 1,
            },
            app_name: app.into(),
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
    fn foreground_first_and_stable_refresh_invalidation() {
        let w1 = win(1, "Contract A.pdf", "Preview", 500, 300);
        let w2 = win(2, "Model.xlsx", "Excel", 100, 50);
        let w3 = win(3, "Notes.md", "Obsidian", 100, 400);
        let mut sel = OverviewSelection::new(
            vec![w1.clone(), w2.clone(), w3.clone()],
            Some(WindowId(1)),
            Rect::new(0, 0, 1920, 1080),
        );
        assert_eq!(sel.candidates()[0].info.identity.id, WindowId(1));
        assert_eq!(sel.candidates()[1].info.identity.id, WindowId(2));
        assert_eq!(sel.selected().len(), 1);
        assert!(!sel.evaluate(ArrangementKind::Automatic).can_confirm);

        sel.set_selected(1, true);
        assert!(sel.evaluate(ArrangementKind::Automatic).can_confirm);

        // Invalidate w2 on refresh
        sel.refresh(&[w1.clone(), w3.clone()]);
        assert!(!sel.evaluate(ArrangementKind::Automatic).can_confirm);

        // Restore w2 -> confirmation returns
        sel.refresh(&[w1, w2, w3]);
        assert!(sel.evaluate(ArrangementKind::Automatic).can_confirm);

        // Reorder
        sel.move_selected(1, -1);
        assert_eq!(sel.selected()[0].info.identity.id, WindowId(2));
        assert_eq!(sel.filter("excel"), vec![1]);
    }
}
