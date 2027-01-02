use std::cell::RefCell;
use std::sync::{Arc, Mutex};

use atm_common::Error;
use atm_common::sync_status::{SyncOutcome, SyncStatus, SyncUrgency, WriteQueue};
use atm_db::MemoryStore;
use serde_json::json;

use super::{SyncProgress, SyncStep, report_of, sync, sync_with_upstream};
use crate::runtime::MemoryRuntime;

fn empty() -> MemoryStore {
    MemoryStore::new(Vec::new(), Vec::new(), json!({}).as_object().unwrap()).unwrap()
}

#[test]
fn each_store_answers_what_it_did_now_or_when_due() {
    let project = MemoryRuntime::of(empty()).open("p1");
    for urgency in [SyncUrgency::Now, SyncUrgency::WhenDue] {
        let report = sync(&project, urgency, &()).unwrap();
        assert!(matches!(report.tasks, SyncOutcome::NothingToSync(_)));
        assert!(matches!(report.reviews, SyncOutcome::NothingToSync(_)));
        assert_eq!(
            serde_json::to_value(report).unwrap()["tasks"]["outcome"],
            json!("nothing_to_sync")
        );
    }
}

#[test]
fn reviews_failing_after_the_tasks_synced_should_be_synced_still_and_say_the_tasks_did() {
    let tasks = empty().with_sync_status(SyncStatus::of(None, None, WriteQueue::Empty));
    let mut reviews = atm_review::MockReviewStore::new();
    reviews
        .expect_sync()
        .times(1)
        .returning(|_| Err(Error::failed("the remote refused")));
    let project = MemoryRuntime::of(tasks)
        .with_reviews("p1", Arc::new(Mutex::new(reviews)))
        .open("p1");
    let steps = StepLog::default();
    let refused = sync(&project, SyncUrgency::Now, &steps).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "the tasks synced with the remote, but the reviews didn't: the remote refused"
    );
    assert_eq!(
        steps.0.into_inner(),
        [
            ("started", SyncStep::Tasks),
            ("finished", SyncStep::Tasks),
            ("started", SyncStep::Reviews),
            ("finished", SyncStep::Reviews),
        ]
    );
}

#[derive(Default)]
struct StepLog(RefCell<Vec<(&'static str, SyncStep)>>);

impl SyncProgress for StepLog {
    fn started(&self, step: SyncStep) {
        self.0.borrow_mut().push(("started", step));
    }
    fn finished(&self, step: SyncStep) {
        self.0.borrow_mut().push(("finished", step));
    }
}

#[test]
fn a_sync_with_the_upstream_should_tell_each_step_as_it_starts_and_ends_in_order() {
    let project = MemoryRuntime::of(empty()).open("p1");
    let steps = StepLog::default();
    sync_with_upstream(&project, &steps).unwrap();
    assert_eq!(
        steps.0.into_inner(),
        [
            ("started", SyncStep::Upstream),
            ("finished", SyncStep::Upstream),
            ("started", SyncStep::Tasks),
            ("finished", SyncStep::Tasks),
            ("started", SyncStep::Reviews),
            ("finished", SyncStep::Reviews),
        ]
    );
}

#[test]
fn outcomes_should_report_each_store_and_name_the_one_that_synced_when_the_other_failed() {
    let offline = || Err(Error::failed("offline"));
    let refused = || Err(Error::failed("refused"));
    let nothing = || Ok(SyncOutcome::NothingToSync("nothing kept"));
    let synced = || Ok(SyncOutcome::Synced);
    let report = report_of(synced(), nothing()).unwrap();
    assert_eq!(
        (report.tasks, report.reviews),
        (
            SyncOutcome::Synced,
            SyncOutcome::NothingToSync("nothing kept")
        )
    );
    for (tasks, reviews, said) in [
        (
            synced(),
            offline(),
            "the tasks synced with the remote, but the reviews didn't: offline",
        ),
        (
            offline(),
            synced(),
            "the reviews synced with the remote, but the tasks didn't: offline",
        ),
        (
            offline(),
            refused(),
            "neither the tasks nor the reviews synced: offline, and refused",
        ),
        (offline(), offline(), "offline"),
        (nothing(), offline(), "offline"),
        (offline(), nothing(), "offline"),
    ] {
        assert_eq!(report_of(tasks, reviews).unwrap_err().to_string(), said);
    }
}
