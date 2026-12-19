//! A store's working copy for one change (docs/layered-architecture.md §3.3):
//! what atm-lib reads and changes inside a store's `change`, and what the store then writes. Until the code that
//! still takes the whole project record has moved, the copy is the whole record.

use atm_common::inbox::Inbox;
use atm_common::{
    BranchName, CoordinationRecord, Error, ProjectRecord, Result, Task, WorktreePath,
};
use serde_json::Value;

/// Where a change runs: its working copy and the branch checked out there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkLocation {
    /// The working copy's folder, for a store that has them.
    pub worktree: Option<WorktreePath>,
    /// The branch checked out there (a detached `HEAD`'s short SHA), outside git none.
    pub branch: Option<BranchName>,
}

/// One of a clone's working copies (a git worktree, for the JSON-in-git store), served as `{path, branch, main}`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct WorkingCopy {
    /// Its folder.
    pub path: String,
    /// The branch checked out there (a detached `HEAD`'s short SHA); none when git's `HEAD` can't be read.
    pub branch: Option<BranchName>,
    /// Whether it is the clone's main working copy, whose task file is the project's.
    pub main: bool,
}

/// The data one change works on, to read and change in place.
pub struct ChangeData {
    /// The project's record: its settings and its working tasks.
    pub record: ProjectRecord,
    /// The coordination record the clone's working copies share, to read and change in place.
    pub coordination: CoordinationRecord,
    here: WorkLocation,
    size: atm_common::ByteCount,
    load_archive: Box<dyn Fn() -> Result<Value>>,
    archive: Option<ProjectRecord>,
    before_archive: Option<ProjectRecord>,
    coordination_before: CoordinationRecord,
    archive_first: bool,
    deferred: Option<Error>,
    /// The inbox and its archive (docs/inbox-design.md, ATM-759), each read on first use
    inbox: InboxCopy,
    inbox_archive: InboxCopy,
    inbox_archive_first: bool,
}

/// A change's copy of an inbox: read only if the change asks for it, and written by the store only if it changed.
struct InboxCopy {
    load: Box<dyn Fn() -> Result<Inbox>>,
    inbox: Option<Inbox>,
    before: Option<Inbox>,
}

impl InboxCopy {
    fn new(load: Box<dyn Fn() -> Result<Inbox>>) -> Self {
        Self {
            load,
            inbox: None,
            before: None,
        }
    }

    fn get(&mut self) -> Result<&mut Inbox> {
        if self.inbox.is_none() {
            let inbox = (self.load)()?;
            self.before = Some(inbox.clone());
            self.inbox = Some(inbox);
        }
        Ok(self.inbox.as_mut().expect("the inbox was read just above"))
    }

    fn changed(&self) -> Option<&Inbox> {
        self.inbox
            .as_ref()
            .filter(|v| Some(*v) != self.before.as_ref())
    }
}

/// An empty inbox, for a store that has none (the memory store, until it is given one)
fn no_inbox() -> Box<dyn Fn() -> Result<Inbox>> {
    Box::new(|| Ok(Inbox::empty()))
}

impl ChangeData {
    /// The working copy of a change: the record and coordination record as read, where it runs, the task data's size,
    /// and how to read the archive's record (only when the change asks for it).
    #[must_use]
    pub fn new(
        record: ProjectRecord,
        coordination: CoordinationRecord,
        here: WorkLocation,
        size: atm_common::ByteCount,
        archive: Box<dyn Fn() -> Result<Value>>,
    ) -> Self {
        let coordination_before = coordination.clone();
        Self {
            record,
            coordination,
            here,
            size,
            load_archive: archive,
            archive: None,
            before_archive: None,
            coordination_before,
            archive_first: false,
            deferred: None,
            inbox: InboxCopy::new(no_inbox()),
            inbox_archive: InboxCopy::new(no_inbox()),
            inbox_archive_first: false,
        }
    }

    /// The same, reading the inbox and its archive with `inbox` and `archive` (only when the change asks for them).
    #[must_use]
    pub fn with_inbox(
        mut self,
        inbox: Box<dyn Fn() -> Result<Inbox>>,
        archive: Box<dyn Fn() -> Result<Inbox>>,
    ) -> Self {
        self.inbox = InboxCopy::new(inbox);
        self.inbox_archive = InboxCopy::new(archive);
        self
    }

    /// The inbox, to read and change in place; read on first use.
    ///
    /// # Errors
    /// When the inbox exists but can't be read.
    pub fn inbox(&mut self) -> Result<&mut Inbox> {
        self.inbox.get()
    }

    /// The inbox's archive, the same way.
    ///
    /// # Errors
    /// When it exists but can't be read.
    pub fn inbox_archive(&mut self) -> Result<&mut Inbox> {
        self.inbox_archive.get()
    }

    /// This change moves items into the inbox's archive: it is written first, so a crash between the two writes
    /// leaves an item in both, never in neither (as the tasks' archive, DM-5.2).
    pub fn moving_into_inbox_archive(&mut self) {
        self.inbox_archive_first = true;
    }

    /// Whether the inbox's archive goes first.
    #[must_use]
    pub fn inbox_archive_first(&self) -> bool {
        self.inbox_archive_first
    }

    /// The inbox, when it was asked for and changed: the store writes it then, and only then.
    #[must_use]
    pub fn changed_inbox(&self) -> Option<&Inbox> {
        self.inbox.changed()
    }

    /// The inbox's archive, the same way.
    #[must_use]
    pub fn changed_inbox_archive(&self) -> Option<&Inbox> {
        self.inbox_archive.changed()
    }

    /// The working tasks, to read and change in place.
    pub fn tasks(&mut self) -> &mut Vec<Task> {
        self.record.tasks_mut()
    }

    /// Where the change runs.
    #[must_use]
    pub fn here(&self) -> &WorkLocation {
        &self.here
    }

    /// How big the working task data was when it was read (the archive hint).
    #[must_use]
    pub fn size(&self) -> atm_common::ByteCount {
        self.size
    }

    /// The archive (its settings and the archived tasks), to read and change in place; read on first use.
    ///
    /// # Errors
    /// When the archive exists but can't be read.
    pub fn archive(&mut self) -> Result<&mut ProjectRecord> {
        let archive = if let Some(archive) = self.archive.take() {
            archive
        } else {
            let archive: ProjectRecord =
                serde_json::from_value((self.load_archive)()?).map_err(|_| {
                    Error::failed(
                        "the archive is not valid (expected an object with a 'tasks' list)",
                    )
                })?;
            self.before_archive = Some(archive.clone());
            archive
        };
        Ok(self.archive.insert(archive))
    }

    /// This change moves tasks from the working tasks into the archive: the archive is written first, so a crash
    /// between the two writes leaves a task in both, never in neither (DM-5.2).
    pub fn moving_into_archive(&mut self) {
        self.archive_first = true;
    }

    /// Whether the archive goes first.
    #[must_use]
    pub fn archive_first(&self) -> bool {
        self.archive_first
    }

    /// The archive, when it was asked for and changed: the store writes it then, and only then.
    #[must_use]
    pub fn changed_archive(&self) -> Option<&ProjectRecord> {
        self.archive
            .as_ref()
            .filter(|a| Some(*a) != self.before_archive.as_ref())
    }

    /// Whether the coordination record changed (keys in another order are no change).
    #[must_use]
    pub fn coordination_changed(&self) -> bool {
        self.coordination != self.coordination_before
    }

    /// Report `error` once the change is written (a lease that expired is written as expired, then reported).
    pub fn defer(&mut self, error: Error) {
        self.deferred = Some(error);
    }

    /// The error a change deferred, if any.
    #[must_use]
    pub fn take_deferred(&mut self) -> Option<Error> {
        self.deferred.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn working() -> ChangeData {
        ChangeData::new(
            serde_json::from_value(json!({"meta": {}, "tasks": [{"id": "T-1"}]})).unwrap(),
            CoordinationRecord::default(),
            WorkLocation {
                worktree: None,
                branch: None,
            },
            atm_common::ByteCount::new(10),
            Box::new(|| Ok(json!({"meta": {}, "tasks": []}))),
        )
    }

    #[test]
    fn what_changed_in_the_coordination_is_known() {
        let mut w = working();
        assert!(!w.coordination_changed());
        w.coordination.set_hint("archive", "2026-05-01");
        assert!(w.coordination_changed());
        w.coordination = CoordinationRecord::default();
        assert!(!w.coordination_changed(), "changed back");
        w.coordination.set_claim(
            &atm_common::TaskId::parse("T-1").unwrap(),
            &atm_common::Claim::default(),
        );
        assert!(w.coordination_changed());
    }

    #[test]
    fn the_archive_is_read_only_when_asked_and_written_only_when_changed() {
        let mut w = working();
        assert!(w.changed_archive().is_none());
        w.archive().unwrap();
        assert!(w.changed_archive().is_none());
        w.archive()
            .unwrap()
            .tasks_mut()
            .push(serde_json::from_value::<Task>(json!({"id": "T-0"})).unwrap());
        w.moving_into_archive();
        assert!(w.changed_archive().is_some() && w.archive_first());
        // An archive that isn't task data, or can't be read, is refused
        let mut refused = working();
        refused.load_archive = Box::new(|| Ok(json!([1])));
        assert!(
            refused
                .archive()
                .unwrap_err()
                .to_string()
                .contains("the archive is not valid")
        );
        refused.load_archive = Box::new(|| Err(Error::failed("unreadable")));
        assert_eq!(refused.archive().unwrap_err(), Error::failed("unreadable"));
    }

    #[test]
    fn the_inbox_and_its_archive_are_read_only_when_asked_and_written_only_when_changed() {
        let reads = std::rc::Rc::new(std::cell::Cell::new(0));
        let counted = std::rc::Rc::clone(&reads);
        let mut w = working().with_inbox(
            Box::new(move || {
                counted.set(counted.get() + 1);
                Inbox::read(
                    json!({"version": 1, "next": 2, "items": [{"id": "IN-1", "state": "created"}]}),
                )
            }),
            Box::new(|| Err(Error::failed("unreadable"))),
        );
        assert!(w.changed_inbox().is_none() && w.changed_inbox_archive().is_none());
        assert_eq!(reads.get(), 0, "nothing read until asked");
        w.inbox().unwrap();
        w.inbox().unwrap();
        assert_eq!(reads.get(), 1, "read once");
        assert!(w.changed_inbox().is_none(), "read, not changed");
        w.inbox().unwrap().set_next_number(3);
        assert_eq!(w.changed_inbox().unwrap().next_number(), 3);
        assert!(
            w.inbox_archive().is_err(),
            "an archive that can't be read is an error"
        );
        assert!(!w.inbox_archive_first());
        w.moving_into_inbox_archive();
        assert!(w.inbox_archive_first());
        // Without one given, an empty inbox
        let mut plain = working();
        assert_eq!(plain.inbox().unwrap(), &Inbox::empty());
    }

    #[test]
    fn tasks_are_changed_in_place_and_errors_wait_for_the_write() {
        let mut w = working();
        w.tasks()
            .push(serde_json::from_value::<Task>(json!({"id": "T-2"})).unwrap());
        assert_eq!(w.record.tasks().len(), 2);
        w.defer(Error::failed("later"));
        assert_eq!(w.take_deferred(), Some(Error::failed("later")));
        assert_eq!(
            (w.size(), w.here().branch.clone()),
            (atm_common::ByteCount::new(10), None)
        );
    }
}
