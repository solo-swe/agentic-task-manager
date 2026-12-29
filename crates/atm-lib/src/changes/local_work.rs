use atm_common::{ByteCount, CoordinationRecord, Error, ProjectRecord, Task};
use atm_db::working::WorkLocation;

pub(crate) struct LocalWork {
    pub(crate) record: ProjectRecord,
    pub(crate) coordination: CoordinationRecord,
    here: WorkLocation,
    size: ByteCount,
    archived: Vec<Task>,
    deferred: Option<Error>,
}

impl LocalWork {
    pub(crate) fn new(
        record: ProjectRecord,
        coordination: CoordinationRecord,
        here: WorkLocation,
        size: ByteCount,
        archived: Vec<Task>,
    ) -> Self {
        Self {
            record,
            coordination,
            here,
            size,
            archived,
            deferred: None,
        }
    }

    pub(crate) fn tasks(&mut self) -> &mut Vec<Task> {
        self.record.tasks_mut()
    }

    pub(crate) fn here(&self) -> &WorkLocation {
        &self.here
    }

    pub(crate) fn size(&self) -> ByteCount {
        self.size
    }

    pub(crate) fn archived(&self) -> &[Task] {
        &self.archived
    }

    pub(crate) fn defer(&mut self, error: Error) {
        self.deferred = Some(error);
    }

    pub(crate) fn take_deferred(&mut self) -> Option<Error> {
        self.deferred.take()
    }
}
