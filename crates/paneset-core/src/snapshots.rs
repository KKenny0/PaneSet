use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use paneset_protocol::{
    SnapshotEntry, SnapshotKind, SnapshotSummary, WindowId, WindowIdentity, WindowStateSnapshot,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const DEFAULT_MAX_SNAPSHOTS: usize = 32;

#[derive(Debug, Error)]
pub enum SnapshotError {
    #[error("活组的原始快照不可用，无法安全换窗。")]
    InvalidOrigin,
    #[error("无法保存快照文件: {0}")]
    Io(#[from] std::io::Error),
    #[error("快照序列化失败: {0}")]
    Serde(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedSnapshots {
    version: u32,
    next_id: u64,
    entries: Vec<SnapshotEntry>,
}

/// Bounded multi-level undo stack with atomic JSON persistence across daemon restarts.
#[derive(Debug, Clone)]
pub struct SnapshotStack {
    entries: Vec<SnapshotEntry>,
    next_id: u64,
    max_entries: usize,
    path: Option<PathBuf>,
}

impl SnapshotStack {
    pub fn in_memory(max_entries: usize) -> Self {
        Self {
            entries: Vec::new(),
            next_id: 1,
            max_entries: max_entries.max(1),
            path: None,
        }
    }

    /// Loads persisted snapshots from `path`. Missing or corrupted files fall back cleanly to an
    /// empty stack and return an optional diagnostic warning instead of crashing startup.
    pub fn load_or_create(path: PathBuf, max_entries: usize) -> (Self, Option<String>) {
        let mut stack = Self {
            entries: Vec::new(),
            next_id: 1,
            max_entries: max_entries.max(1),
            path: Some(path.clone()),
        };

        if !path.exists() {
            return (stack, None);
        }

        match fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<PersistedSnapshots>(&raw).ok())
        {
            Some(persisted) if persisted.version == 1 => {
                let mut entries = persisted.entries;
                if entries.len() > stack.max_entries {
                    let drop_count = entries.len() - stack.max_entries;
                    entries.drain(0..drop_count);
                }
                // Generation tokens are process-local; clear them on load so cross-restart undo
                // matches by the OS-durable 5-tuple regardless of Z-order changes.
                let mut computed_next = persisted.next_id.max(1);
                for entry in &mut entries {
                    let Some(after) = entry.id.checked_add(1) else {
                        return (
                            stack,
                            Some("快照文件包含溢出 ID，已回退为空恢复栈（原文件未覆盖）。".into()),
                        );
                    };
                    computed_next = computed_next.max(after);
                    for win in &mut entry.windows {
                        win.identity.generation = 0;
                    }
                }
                stack.entries = entries;
                stack.next_id = computed_next;
                (stack, None)
            }
            _ => (
                stack,
                Some("检测到损坏或旧版本快照文件，已回退为空恢复栈（原文件未覆盖）。".into()),
            ),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn summaries(&self) -> Vec<SnapshotSummary> {
        self.entries
            .iter()
            .rev()
            .map(SnapshotSummary::from)
            .collect()
    }

    pub fn peek(&self) -> Option<&SnapshotEntry> {
        self.entries.last()
    }

    pub fn push(
        &mut self,
        label: impl Into<String>,
        kind: SnapshotKind,
        windows: Vec<WindowStateSnapshot>,
    ) -> Result<u64, SnapshotError> {
        self.push_entry(label.into(), kind, windows, None, None, None)
    }

    pub(crate) fn push_replacement(
        &mut self,
        origin: u64,
        pair: [WindowStateSnapshot; 2],
        instances: BTreeMap<WindowId, u64>,
        sync_scroll: bool,
    ) -> Result<u64, SnapshotError> {
        if self.max_entries < 2 || !self.entries.iter().any(|entry| entry.id == origin) {
            return Err(SnapshotError::InvalidOrigin);
        }
        self.push_entry(
            "活组原位换窗".into(),
            SnapshotKind::LiveGroup,
            pair.into(),
            Some(origin),
            Some(instances),
            Some(sync_scroll),
        )
    }

    fn remember_instance(
        &mut self,
        origin: u64,
        identity: &WindowIdentity,
        instances: &BTreeMap<WindowId, u64>,
    ) {
        if let Some(token) = instances.get(&identity.id)
            && let Some(base) = self.entries.iter_mut().find(|e| e.id == origin)
            && base.windows.iter().any(|w| &w.identity == identity)
        {
            base.instances
                .get_or_insert_default()
                .insert(identity.id, *token);
        }
    }

    pub(crate) fn rollback_checkpoint(
        &self,
        origin: u64,
        pair: [WindowStateSnapshot; 2],
        instances: BTreeMap<WindowId, u64>,
    ) -> Result<Self, SnapshotError> {
        if self.max_entries < 2 {
            return Err(SnapshotError::InvalidOrigin);
        }
        let mut checkpoint = self.clone();
        checkpoint.remember_instance(origin, &pair[0].identity, &instances);
        if checkpoint.entries.len() == checkpoint.max_entries
            && checkpoint.entries[0].id == origin
            && !checkpoint.has_replacements(origin)
        {
            checkpoint.entries.remove(1);
        }
        checkpoint.push_entry(
            "恢复未完成的换窗".into(),
            SnapshotKind::LiveGroup,
            pair.into(),
            None,
            Some(instances),
            None,
        )?;
        Ok(checkpoint)
    }

    fn push_entry(
        &mut self,
        label: String,
        kind: SnapshotKind,
        windows: Vec<WindowStateSnapshot>,
        replacement_of: Option<u64>,
        instances: Option<BTreeMap<WindowId, u64>>,
        sync_scroll_before: Option<bool>,
    ) -> Result<u64, SnapshotError> {
        let prev_entries = self.entries.clone();
        let prev_next_id = self.next_id;
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let created_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        if let (Some(origin), Some(old), Some(tokens)) =
            (replacement_of, windows.first(), &instances)
        {
            self.remember_instance(origin, &old.identity, tokens);
        }
        self.entries.push(SnapshotEntry {
            id,
            created_unix_ms,
            label,
            kind,
            windows,
            replacement_of,
            instances,
            sync_scroll_before,
        });
        while self.entries.len() > self.max_entries {
            let first = self.entries[0].id;
            if self.entries[1].replacement_of == Some(first) {
                let step = self.entries.remove(1);
                if !merge_replacement(&mut self.entries[0], &step) {
                    self.entries = prev_entries;
                    self.next_id = prev_next_id;
                    return Err(SnapshotError::InvalidOrigin);
                }
            } else if self.has_replacements(first) {
                self.entries.remove(1);
            } else {
                self.entries.remove(0);
            }
        }
        if let Err(err) = self.persist() {
            self.entries = prev_entries;
            self.next_id = prev_next_id;
            return Err(err);
        }
        Ok(id)
    }

    pub fn pop(&mut self) -> Result<Option<SnapshotEntry>, SnapshotError> {
        let Some(popped) = self.entries.pop() else {
            return Ok(None);
        };
        if let Err(err) = self.persist() {
            self.entries.push(popped);
            return Err(err);
        }
        Ok(Some(popped))
    }

    pub fn has_replacements(&self, id: u64) -> bool {
        self.entries.iter().any(|e| e.replacement_of == Some(id))
    }

    pub fn needs_group_readback(&self, id: u64) -> bool {
        self.entries
            .iter()
            .any(|e| e.replacement_of == Some(id) || (e.id == id && e.requires_readback()))
    }

    pub(crate) fn instance_for(&self, origin: u64, identity: &WindowIdentity) -> Option<u64> {
        self.entries
            .iter()
            .rev()
            .filter(|e| e.id == origin || e.replacement_of == Some(origin))
            .filter(|e| e.windows.iter().any(|w| &w.identity == identity))
            .find_map(|e| e.instances.as_ref()?.get(&identity.id).copied())
    }

    pub fn retain_unrestored(&mut self, restored: &[WindowId]) -> Result<(), SnapshotError> {
        if restored.is_empty() {
            return Ok(());
        }
        let entry = self.peek().ok_or(SnapshotError::InvalidOrigin)?.clone();
        let remaining = entry
            .windows
            .iter()
            .filter(|w| !restored.contains(&w.identity.id))
            .cloned()
            .collect();
        self.finish_restore(entry, remaining)
    }

    pub(crate) fn finish_restore(
        &mut self,
        mut entry: SnapshotEntry,
        remaining: Vec<WindowStateSnapshot>,
    ) -> Result<(), SnapshotError> {
        if !self.entries.iter().any(|e| e.id == entry.id) {
            return Err(SnapshotError::InvalidOrigin);
        }
        let previous = self.entries.clone();
        self.entries
            .retain(|e| e.id != entry.id && e.replacement_of != Some(entry.id));
        if !remaining.is_empty() {
            entry.windows = remaining;
            entry.replacement_of = None;
            entry.sync_scroll_before = None;
            entry
                .instances
                .get_or_insert_default()
                .retain(|id, _| entry.windows.iter().any(|w| w.identity.id == *id));
            self.entries.push(entry);
        }
        if let Err(error) = self.persist() {
            self.entries = previous;
            return Err(error);
        }
        Ok(())
    }

    pub(crate) fn group_origin(&self, id: u64) -> Result<SnapshotEntry, SnapshotError> {
        let mut origin = self
            .entries
            .iter()
            .find(|e| e.id == id && e.kind == SnapshotKind::LiveGroup && e.replacement_of.is_none())
            .cloned()
            .ok_or(SnapshotError::InvalidOrigin)?;
        for entry in self.entries.iter().filter(|e| e.replacement_of == Some(id)) {
            if !merge_replacement(&mut origin, entry) {
                return Err(SnapshotError::InvalidOrigin);
            }
        }
        Ok(origin)
    }

    /// Removes a specific snapshot by ID (e.g. when dissolving a LiveGroup back to its origin),
    /// preserving all other stack entries and rolling back if persistence fails.
    pub fn take_by_id(&mut self, id: u64) -> Result<Option<SnapshotEntry>, SnapshotError> {
        if self.has_replacements(id) {
            let origin = self.group_origin(id)?;
            let previous = self.entries.clone();
            self.entries
                .retain(|e| e.id != id && e.replacement_of != Some(id));
            if let Err(err) = self.persist() {
                self.entries = previous;
                return Err(err);
            }
            return Ok(Some(origin));
        }
        let Some(pos) = self.entries.iter().position(|e| e.id == id) else {
            return Ok(None);
        };
        let removed = self.entries.remove(pos);
        if let Err(err) = self.persist() {
            self.entries.insert(pos, removed);
            return Err(err);
        }
        Ok(Some(removed))
    }

    /// Re-inserts remaining failed windows back onto the top of the stack so the user can retry.
    pub fn push_existing(&mut self, entry: SnapshotEntry) -> Result<(), SnapshotError> {
        self.entries.push(entry);
        while self.entries.len() > self.max_entries {
            self.entries.remove(0);
        }
        self.persist()
    }

    pub fn persist(&self) -> Result<(), SnapshotError> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let payload = PersistedSnapshots {
            version: 1,
            next_id: self.next_id,
            entries: self.entries.clone(),
        };
        let bytes = serde_json::to_vec_pretty(&payload)?;
        atomic_write(path, &bytes)?;
        Ok(())
    }
}

fn merge_replacement(origin: &mut SnapshotEntry, step: &SnapshotEntry) -> bool {
    let [old, new] = step.windows.as_slice() else {
        return false;
    };
    let Some(slot) = origin
        .windows
        .iter_mut()
        .find(|w| w.identity == old.identity)
    else {
        return false;
    };
    let instances = origin.instances.get_or_insert_default();
    instances.remove(&old.identity.id);
    if let Some(token) = step
        .instances
        .as_ref()
        .and_then(|m| m.get(&new.identity.id))
    {
        instances.insert(new.identity.id, *token);
    }
    *slot = new.clone();
    true
}

fn atomic_write(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("snapshots.json");
    let tmp = target.with_file_name(format!("{file_name}.tmp.{}", std::process::id()));
    fs::write(&tmp, bytes)?;
    if let Err(err) = fs::rename(&tmp, target) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use paneset_protocol::{DisplayId, Rect, WindowId, WindowIdentity};

    fn sample_snap(id: u64) -> WindowStateSnapshot {
        WindowStateSnapshot {
            identity: WindowIdentity {
                id: WindowId(id),
                pid: 100,
                thread_id: 1,
                started_ticks: 42,
                class_name: "Test".into(),
                generation: 1,
            },
            title: format!("Win {id}"),
            bounds: Rect::new(0, 0, 800, 600),
            normal_bounds: None,
            display_id: DisplayId(1),
            maximized: false,
            was_hidden: false,
        }
    }

    #[test]
    fn multi_level_push_pop_and_eviction() {
        let mut stack = SnapshotStack::in_memory(2);
        let id1 = stack
            .push("first", SnapshotKind::Arrange, vec![sample_snap(1)])
            .unwrap();
        let id2 = stack
            .push("second", SnapshotKind::SingleDrop, vec![sample_snap(2)])
            .unwrap();
        let id3 = stack
            .push("third", SnapshotKind::MruPair, vec![sample_snap(3)])
            .unwrap();
        assert_eq!(stack.len(), 2);
        assert!(id1 < id2 && id2 < id3);
        assert_eq!(stack.pop().unwrap().unwrap().id, id3);
        assert_eq!(stack.pop().unwrap().unwrap().id, id2);
        assert!(stack.pop().unwrap().is_none());
    }

    #[test]
    fn persists_and_recovers_from_corrupt_file() {
        let dir = std::env::temp_dir().join(format!("paneset-snap-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("snapshots.json");

        {
            let (mut stack, warn) = SnapshotStack::load_or_create(path.clone(), 10);
            assert!(warn.is_none());
            stack
                .push("roundtrip", SnapshotKind::Arrange, vec![sample_snap(1)])
                .unwrap();
        }
        {
            let (stack, warn) = SnapshotStack::load_or_create(path.clone(), 10);
            assert!(warn.is_none());
            assert_eq!(stack.len(), 1);
            assert_eq!(stack.peek().unwrap().label, "roundtrip");
        }
        fs::write(&path, "{ not valid json").unwrap();
        {
            let (stack, warn) = SnapshotStack::load_or_create(path.clone(), 10);
            assert!(warn.is_some());
            assert!(stack.is_empty());
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn take_by_id_removes_target_and_preserves_others() {
        let dir =
            std::env::temp_dir().join(format!("paneset-snap-take-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("snapshots.json");

        let (mut stack, _) = SnapshotStack::load_or_create(path.clone(), 10);
        let id1 = stack
            .push("first", SnapshotKind::Arrange, vec![sample_snap(1)])
            .unwrap();
        let id2 = stack
            .push("live-group", SnapshotKind::LiveGroup, vec![sample_snap(2)])
            .unwrap();
        let id3 = stack
            .push("drop", SnapshotKind::SingleDrop, vec![sample_snap(3)])
            .unwrap();

        let taken = stack.take_by_id(id2).unwrap().expect("id2 exists");
        assert_eq!(taken.id, id2);
        assert_eq!(taken.kind, SnapshotKind::LiveGroup);
        assert_eq!(stack.len(), 2);
        assert!(stack.take_by_id(id2).unwrap().is_none());

        let (reloaded, warn) = SnapshotStack::load_or_create(path, 10);
        assert!(warn.is_none());
        assert_eq!(reloaded.len(), 2);
        let ids: Vec<u64> = reloaded.summaries().into_iter().map(|s| s.id).collect();
        assert_eq!(ids, vec![id3, id1]);

        let _ = fs::remove_dir_all(&dir);
    }
}
