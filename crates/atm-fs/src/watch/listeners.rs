use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use atm_common::Result;
use atm_common::subscription::{OnChange, Subscription};
use notify::RecursiveMode;
use notify_debouncer_full::{DebounceEventResult, DebouncedEvent};

use super::{PathFilter, burst_counts};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum FolderWatch {
    Watch(PathBuf, RecursiveMode),
    Unwatch(PathBuf),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct FolderUse {
    with_subfolders: usize,
    alone: usize,
}

impl FolderUse {
    fn mode(self) -> Option<RecursiveMode> {
        if self.with_subfolders > 0 {
            Some(RecursiveMode::Recursive)
        } else if self.alone > 0 {
            Some(RecursiveMode::NonRecursive)
        } else {
            None
        }
    }

    fn count(&mut self, mode: RecursiveMode) -> &mut usize {
        match mode {
            RecursiveMode::Recursive => &mut self.with_subfolders,
            RecursiveMode::NonRecursive => &mut self.alone,
        }
    }
}

struct Listener {
    folders: Vec<PathBuf>,
    mode: RecursiveMode,
    keep: Option<PathFilter>,
    on_change: OnChange,
}

impl Listener {
    fn concerns(&self, path: &Path) -> bool {
        self.folders.iter().any(|folder| match self.mode {
            RecursiveMode::Recursive => path.starts_with(folder),
            RecursiveMode::NonRecursive => path == folder || path.parent() == Some(folder),
        })
    }

    fn burst(&self, events: &[DebouncedEvent]) -> Vec<DebouncedEvent> {
        events
            .iter()
            .filter(|e| e.need_rescan() || e.paths.iter().any(|p| self.concerns(p)))
            .cloned()
            .collect()
    }
}

#[derive(Default)]
pub(super) struct Listeners {
    next: u64,
    listening: BTreeMap<u64, Listener>,
    folders: BTreeMap<PathBuf, FolderUse>,
}

impl Listeners {
    pub(super) fn add(
        &mut self,
        folders: Vec<PathBuf>,
        mode: RecursiveMode,
        keep: Option<PathFilter>,
        on_change: OnChange,
    ) -> (u64, Vec<FolderWatch>) {
        let id = self.next;
        self.next += 1;
        let changes = folders
            .iter()
            .filter_map(|folder| self.used(folder, mode, true))
            .collect();
        self.listening.insert(
            id,
            Listener {
                folders,
                mode,
                keep,
                on_change,
            },
        );
        (id, changes)
    }

    pub(super) fn remove(&mut self, id: u64) -> Vec<FolderWatch> {
        let Some(gone) = self.listening.remove(&id) else {
            return Vec::new();
        };
        gone.folders
            .iter()
            .filter_map(|folder| self.used(folder, gone.mode, false))
            .collect()
    }

    fn used(&mut self, folder: &Path, mode: RecursiveMode, coming: bool) -> Option<FolderWatch> {
        let usage = self.folders.entry(folder.to_path_buf()).or_default();
        let before = usage.mode();
        let count = usage.count(mode);
        *count = if coming {
            *count + 1
        } else {
            count.saturating_sub(1)
        };
        let after = usage.mode();
        if after.is_none() {
            self.folders.remove(folder);
        }
        match (before, after) {
            (b, a) if b == a => None,
            (_, Some(mode)) => Some(FolderWatch::Watch(folder.to_path_buf(), mode)),
            (_, None) => Some(FolderWatch::Unwatch(folder.to_path_buf())),
        }
    }

    pub(super) fn told(&self, result: &DebounceEventResult) -> Vec<OnChange> {
        self.listening
            .values()
            .filter(|listener| match result {
                Ok(events) => burst_counts(&Ok(listener.burst(events)), listener.keep.as_ref()),
                Err(_) => true,
            })
            .map(|listener| listener.on_change.clone())
            .collect()
    }
}

pub(super) trait FolderWatcher: Send {
    fn watch(&mut self, folder: &Path, mode: RecursiveMode) -> Result<()>;

    fn unwatch(&mut self, folder: &Path);
}

type WatcherStart = Box<dyn Fn() -> Result<Box<dyn FolderWatcher>> + Send + Sync>;

pub(super) struct SharedWatch {
    listeners: Mutex<Listeners>,
    watcher: Mutex<Option<Box<dyn FolderWatcher>>>,
    start: WatcherStart,
}

impl SharedWatch {
    pub(super) fn new(start: WatcherStart) -> Self {
        Self {
            listeners: Mutex::default(),
            watcher: Mutex::default(),
            start,
        }
    }

    pub(super) fn listen(
        &'static self,
        folders: &[PathBuf],
        mode: RecursiveMode,
        keep: Option<PathFilter>,
        on_change: OnChange,
    ) -> Result<Subscription> {
        let there: Vec<PathBuf> = folders
            .iter()
            .filter(|f| f.is_dir())
            .map(|f| std::fs::canonicalize(f).unwrap_or_else(|_| f.clone()))
            .collect();
        let (id, changes) = self
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .add(there, mode, keep, on_change);
        let listening = Listening { shared: self, id };
        self.apply(changes)?;
        Ok(Subscription::new(listening))
    }

    pub(super) fn tell(&self, result: &DebounceEventResult) {
        let told = self
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .told(result);
        for on_change in told {
            on_change();
        }
    }

    fn apply(&self, changes: Vec<FolderWatch>) -> Result<()> {
        let mut held = self.watcher.lock().unwrap_or_else(PoisonError::into_inner);
        if held.is_none() && !changes.is_empty() {
            *held = Some((self.start)()?);
        }
        let Some(watcher) = held.as_mut() else {
            return Ok(());
        };
        for change in changes {
            match change {
                FolderWatch::Watch(folder, mode) => watcher.watch(&folder, mode)?,
                FolderWatch::Unwatch(folder) => watcher.unwatch(&folder),
            }
        }
        Ok(())
    }
}

struct Listening {
    shared: &'static SharedWatch,
    id: u64,
}

impl Drop for Listening {
    fn drop(&mut self) {
        let changes = self
            .shared
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(self.id);
        let _ = self.shared.apply(changes);
    }
}

#[cfg(test)]
mod tests;
