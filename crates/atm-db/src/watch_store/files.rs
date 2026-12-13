//! What the watches keep, in files of the state folder's `watches/`, named after the key's hash (no folder or agent
//! shows in a name), as atm has always kept them: the watch's cursor `<key>.json`, the inbox's `<key>.inbox`, each
//! watch's lease `<key>.<process>.live` (an older atm's one shared lease `<key>.live`), the reminder `<key>.reminded`,
//! and a project's commits `<project>.commits.json`. Each written atomically, readable by its owner only; a cursor
//! changed under the folder's lock.

use std::path::{Path, PathBuf};

use atm_common::Instant;
use atm_common::home::{keyed_file_name, write_private_atomic};
use atm_common::review_watch::{WatchCursor, WatchReader, WatchReminder};

use super::{CommitFiles, CursorChange, WatchKey, WatchStore, holds, project_text};
use crate::jsongit::lock::lock;

/// The watches' folder in the state folder.
pub const WATCHES_FOLDER: &str = "watches";

/// What the watches of a state folder keep.
#[derive(Debug, Clone)]
pub struct FileWatchStore {
    dir: PathBuf,
}

impl FileWatchStore {
    /// What the watches of the state folder `home` keep.
    #[must_use]
    pub fn at(home: &Path) -> Self {
        Self {
            dir: home.join(WATCHES_FOLDER),
        }
    }

    /// The watch's cursor's file for `key`: the others are named after it.
    fn cursor_file(&self, key: &WatchKey) -> PathBuf {
        self.dir.join(keyed_file_name(&key.text(), ".json"))
    }

    fn reader_file(&self, key: &WatchKey, reader: WatchReader) -> PathBuf {
        let cursor = self.cursor_file(key);
        match reader {
            WatchReader::Watch => cursor,
            WatchReader::Inbox => cursor.with_extension("inbox"),
        }
    }

    fn lease_file(&self, key: &WatchKey, holder: u32) -> PathBuf {
        self.cursor_file(key)
            .with_extension(format!("{holder}.live"))
    }

    fn commits_file(&self, project: Option<&Path>) -> PathBuf {
        self.dir
            .join(keyed_file_name(&project_text(project), ".commits.json"))
    }

    /// `text` written to `file`, its folder made first; a file that can't be written is let be (see the module).
    fn write(&self, file: &Path, text: &str) {
        let _ = std::fs::create_dir_all(&self.dir);
        let _ = write_private_atomic(file, text);
    }

    fn read_cursor(file: &Path) -> Option<WatchCursor> {
        let mut cursor: WatchCursor =
            serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
        if cursor.written.is_none() {
            // An older atm's: written when its file was
            cursor.written = std::fs::metadata(file)
                .and_then(|m| m.modified())
                .ok()
                .map(Instant::from);
        }
        Some(cursor)
    }
}

impl WatchStore for FileWatchStore {
    fn cursor(&self, key: &WatchKey, reader: WatchReader) -> Option<WatchCursor> {
        Self::read_cursor(&self.reader_file(key, reader))
    }

    fn keep_cursor(&self, key: &WatchKey, reader: WatchReader, change: CursorChange<'_>) {
        let _ = std::fs::create_dir_all(&self.dir);
        let _lock = lock(&self.dir, Some(2.0));
        let file = self.reader_file(key, reader);
        let kept = change(Self::read_cursor(&file));
        if let Ok(text) = serde_json::to_string(&kept) {
            self.write(&file, &text);
        }
    }

    fn renew_lease(&self, key: &WatchKey, holder: u32, until: Instant) {
        self.write(
            &self.lease_file(key, holder),
            &until.unix_seconds().to_string(),
        );
    }

    fn release_lease(&self, key: &WatchKey, holder: u32) {
        let _ = std::fs::remove_file(self.lease_file(key, holder));
    }

    fn any_lease_holds(&self, key: &WatchKey, now: Instant) -> bool {
        let cursor = self.cursor_file(key);
        let stem = cursor
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let prefix = format!("{stem}.");
        let mut holding = false;
        for entry in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let lease = Path::new(&name).extension().is_some_and(|e| e == "live");
            if !(lease && name.starts_with(&prefix)) {
                continue;
            }
            if holds(std::fs::read_to_string(entry.path()).ok().as_deref(), now) {
                holding = true;
            } else {
                let _ = std::fs::remove_file(entry.path());
            }
        }
        holding
    }

    fn reminder(&self, key: &WatchKey) -> Option<WatchReminder> {
        let file = self.cursor_file(key).with_extension("reminded");
        serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()
    }

    fn keep_reminder(&self, key: &WatchKey, reminder: &WatchReminder) {
        if let Ok(text) = serde_json::to_string(reminder) {
            self.write(&self.cursor_file(key).with_extension("reminded"), &text);
        }
    }

    fn commit_files(&self, project: Option<&Path>) -> CommitFiles {
        std::fs::read_to_string(self.commits_file(project))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    fn keep_commit_files(&self, project: Option<&Path>, files: &CommitFiles) {
        if let Ok(text) = serde_json::to_string(files) {
            self.write(&self.commits_file(project), &text);
        }
    }
}

#[cfg(test)]
mod tests;
