//! What the review orchestration's tests share: a project on the in-memory task store and an in-memory review store,
//! at a fixed time, its actor switched as people and agents take turns.

use std::sync::{Arc, Mutex};

use atm_common::{Clock, Task};
use atm_review::memory::MemoryStore as Reviews;
use atm_vcs::Vcs;
use serde_json::{Value, json};

use super::{
    Actor, CodeReview, Increment, LiveReview, Patch, Review, ReviewRef, ReviewStore, Status,
    baseline_at, new_code_review, new_live_review, review_data, store,
};
use crate::project::Project;
use crate::runtime::MemoryRuntime;

/// The tests' now: 2026-05-01T08:00:00Z
pub(crate) const NOW: &str = "2026-05-01T08:00:00Z";

/// A lease that hasn't run out at [`NOW`]
pub(crate) const LATER: &str = "2026-05-01T12:00:00Z";

/// The agent whose work is reviewed, and the person reviewing it
pub(crate) const AGENT: &str = "claude:1";
pub(crate) const HAKAN: &str = "Hakan";

/// A task in progress, started by [`AGENT`]
pub(crate) fn in_progress(id: &str) -> Value {
    json!({"id": id, "name": id, "type": "feature", "status": "in_progress", "started_by": AGENT})
}

/// A task in `status`, started by no one
pub(crate) fn with_status(id: &str, status: &str) -> Value {
    json!({"id": id, "name": id, "type": "feature", "status": status})
}

/// A claim on `task` by `agent`, its lease running out at `until`
pub(crate) fn claim(task: &str, agent: &str, until: &str) -> Value {
    json!({"task": task, "agent": agent, "claimed_at": NOW, "lease_expires_at": until})
}

/// `runtime` listing as `p1` the project of `tasks` (reviewed `blocker`), its claims `claims` (by task ID), keeping its
/// reviews in memory, stamped by `runtime`'s clock
fn listing_project(tasks: &Value, claims: &Value, runtime: MemoryRuntime) -> MemoryRuntime {
    let list: Vec<Task> = tasks
        .as_array()
        .unwrap()
        .iter()
        .map(|t| serde_json::from_value::<atm_common::Task>(t.clone()).unwrap())
        .collect();
    let meta = json!({"project": "Reviews", "review": "blocker"});
    let store = atm_db::MemoryStore::new(list, Vec::new(), meta.as_object().unwrap()).unwrap();
    let clock: Arc<dyn Clock> = Arc::clone(runtime.clock()) as Arc<dyn Clock>;
    runtime
        .listing("default", "p1", store)
        .with_claims("p1", json!({"claims": claims}).as_object().unwrap())
        .with_reviews("p1", Arc::new(Mutex::new(Reviews::new().with_clock(clock))))
}

/// A project of `tasks` (reviewed `blocker`), its claims `claims` (by task ID), worked on by `actor`, opened as `p1` of
/// `runtime` (an atm in memory listing no project yet: its clock and environment the test's), keeping its reviews in
/// memory, stamped by the runtime's clock
pub(crate) fn project_at(
    tasks: &Value,
    claims: &Value,
    actor: &str,
    runtime: MemoryRuntime,
) -> Project {
    listing_project(tasks, claims, runtime)
        .open("p1")
        .with_actor(Some(actor.into()))
}

/// [`project_at`] at [`NOW`], with no claims
pub(crate) fn project(tasks: &Value, actor: &str) -> Project {
    project_at(
        tasks,
        &json!({}),
        actor,
        MemoryRuntime::default().at_iso(NOW),
    )
}

/// [`project`], keeping its reviews in `reviews`
pub(crate) fn project_keeping(
    tasks: &Value,
    actor: &str,
    reviews: Arc<Mutex<dyn ReviewStore + Send>>,
) -> Project {
    listing_project(tasks, &json!({}), MemoryRuntime::default().at_iso(NOW))
        .with_reviews("p1", reviews)
        .open("p1")
        .with_actor(Some(actor.into()))
}

/// [`project`], on version control `vcs`
pub(crate) fn project_on(tasks: &Value, actor: &str, vcs: Vcs) -> Project {
    project_on_in(tasks, actor, vcs, MemoryRuntime::default().at_iso(NOW))
}

/// [`project_on`], opened in `runtime` (its clock, environment and state folder the test's)
pub(crate) fn project_on_in(
    tasks: &Value,
    actor: &str,
    vcs: Vcs,
    runtime: MemoryRuntime,
) -> Project {
    listing_project(tasks, &json!({}), runtime)
        .with_vcs("p1", vcs)
        .open("p1")
        .with_actor(Some(actor.into()))
}

/// [`project_on`], keeping its reviews in `reviews`
pub(crate) fn project_on_keeping(
    tasks: &Value,
    actor: &str,
    vcs: Vcs,
    reviews: Arc<Mutex<dyn ReviewStore + Send>>,
) -> Project {
    listing_project(tasks, &json!({}), MemoryRuntime::default().at_iso(NOW))
        .with_vcs("p1", vcs)
        .with_reviews("p1", reviews)
        .open("p1")
        .with_actor(Some(actor.into()))
}

/// The same project, worked on by `actor` now
pub(crate) fn as_actor(project: Project, actor: &str) -> Project {
    project.with_actor(Some(actor.into()))
}

/// Task `id` as stored now
pub(crate) fn task(project: &Project, id: &str) -> Value {
    serde_json::to_value(project.store().get_task(&tid(id)).unwrap().unwrap()).unwrap()
}

/// `id` as a task's ID
pub(crate) fn tid(id: &str) -> atm_common::TaskId {
    atm_common::TaskId::parse(id).unwrap()
}

/// `ids` as tasks' IDs
pub(crate) fn tids(ids: &[&str]) -> Vec<atm_common::TaskId> {
    ids.iter().map(|id| tid(id)).collect()
}

/// Task `id`'s notes' texts, in order
pub(crate) fn notes(project: &Project, id: &str) -> Vec<String> {
    task(project, id)["notes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| n["text"].as_str().map(String::from))
        .collect()
}

/// Review `reference` as atm serves it now
pub(crate) fn review(project: &Project, reference: &str) -> Review {
    crate::reviews::read(project, &ReviewRef(reference.into())).unwrap()
}

/// Review `reference` in the model, as the rules read it
pub(crate) fn model(project: &Project, reference: &str) -> atm_review::code_review::ReviewModel {
    store(project)
        .unwrap()
        .review(&ReviewRef(reference.into()))
        .unwrap()
}

/// The review `header` tells of, in the model, with no round or chain: what a mock store lists. A live one is the working
/// copy against its baseline, any other a code review of the tasks it names, from the baseline it names.
pub(crate) fn model_of(header: &super::ReviewHeader) -> atm_review::code_review::ReviewModel {
    use atm_review::code_review::{
        CodeReview, CommitId, LiveReview, Markdown, ReviewData, ReviewIdentity, ReviewModel,
        ReviewTitle,
    };
    let identity = ReviewIdentity {
        id: header.id.clone(),
        number: header.number,
        reference: header.reference.clone(),
    };
    let data = ReviewData {
        title: ReviewTitle::new(header.title.clone()),
        summary: Markdown::new(""),
        status: header.status,
        author: header.author.clone(),
        worker: header.worker.clone(),
        reviewers: header.reviewers.clone(),
        created: header.created,
        updated: header.updated,
    };
    let baseline = CommitId::new(
        header
            .baseline
            .clone()
            .unwrap_or_else(|| atm_common::ObjectId::parse(&"0".repeat(40)).unwrap()),
    );
    if header.status == Status::Live {
        ReviewModel::Live(LiveReview {
            identity,
            data,
            baseline,
            chains: Vec::new(),
        })
    } else {
        ReviewModel::Code(CodeReview::new(
            identity,
            data,
            header.tasks.clone(),
            baseline,
        ))
    }
}

/// A waiting code review, CR-1, of `tasks`, its work starting at `baseline`, its rounds `versions` in order, by
/// [`AGENT`], at [`NOW`]: the model as a store reads it back.
pub(crate) fn code_review(
    tasks: &[&str],
    baseline: Box<dyn atm_review::code_review::CodeVersion>,
    versions: Vec<Box<dyn atm_review::code_review::CodeVersion>>,
) -> atm_review::code_review::CodeReview {
    use atm_review::code_review::{
        CodeReview, Markdown, ReviewData, ReviewIdentity, ReviewTitle, Round, RoundContent,
    };
    let now = atm_common::Instant::parse(NOW).unwrap();
    let data = ReviewData {
        title: ReviewTitle::new("t"),
        summary: Markdown::new(""),
        status: Status::Waiting,
        author: None,
        worker: None,
        reviewers: Vec::new(),
        created: now,
        updated: now,
    };
    let covers = tasks
        .iter()
        .map(|t| atm_common::TaskHandle::parse(t).unwrap())
        .collect();
    let identity = ReviewIdentity::numbered(super::ReviewId("r".into()), 1);
    let mut review = CodeReview::starting_at(identity, data, covers, baseline);
    for version in versions {
        let number = review.next_round();
        let content = RoundContent {
            number,
            version,
            note: Markdown::new(""),
            by: Actor::from(AGENT),
        };
        review.restore_round(Round { content, at: now }).unwrap();
    }
    review
}

/// The code at the commit `commit`.
pub(crate) fn at_commit(
    commit: &atm_common::ObjectId,
) -> Box<dyn atm_review::code_review::CodeVersion> {
    Box::new(atm_review::code_review::CommitCodeVersion {
        commit: atm_review::code_review::CommitId::new(commit.clone()),
    })
}

/// A change `patch` stored on the commit `base`, or on no files (files reviewed whole).
pub(crate) fn stored(
    base: Option<&atm_common::ObjectId>,
    patch: &str,
) -> Box<dyn atm_review::code_review::CodeVersion> {
    Box::new(atm_review::code_review::DiffCodeVersion {
        base: base.cloned().map(atm_review::code_review::CommitId::new),
        patch: Patch(patch.into()),
    })
}

/// `review` kept in `store` as it is, its first round `first`, in any status, whatever the rules and the tasks say (a
/// review that came to it so): its header
pub(crate) fn open_in<S: ReviewStore + ?Sized>(
    store: &mut S,
    review: CodeReview,
    first: &Increment,
) -> super::ReviewHeader {
    atm_review::records::keep_opened(store, review, first).unwrap()
}

/// Opens `review` in `project`'s review store ([`open_in`]): its header
pub(crate) fn open(
    project: &Project,
    review: CodeReview,
    first: &Increment,
) -> super::ReviewHeader {
    open_in(&mut *store(project).unwrap(), review, first)
}

/// Review `reference` of `project` made `status`, whatever the rules say: a review that came to it so
pub(crate) fn set_status(project: &Project, reference: &ReviewRef, status: Status) {
    let mut reviews = store(project).unwrap();
    let review = reviews.review(reference).unwrap();
    atm_review::records::change_data(&mut *reviews, &review, |data| data.status = status).unwrap();
}

/// `by`'s remark `body` on the whole of review `reference` in `store`, a chain of its own: its first comment
pub(crate) fn remark_in<S: ReviewStore + ?Sized>(
    store: &mut S,
    reference: &ReviewRef,
    body: &str,
    by: &str,
) -> atm_review::store::ChainRevision {
    let review = store.review(reference).unwrap();
    atm_review::records::start_chain(
        store,
        &review,
        &atm_review::rules::on_the_review(&review),
        atm_review::code_review::CommentKind::Remark,
        body,
        &Actor::from(by),
    )
    .unwrap()
}

/// Whether the project has review `reference`
pub(crate) fn has_review(project: &Project, reference: &str) -> bool {
    store(project)
        .unwrap()
        .review(&ReviewRef(reference.into()))
        .is_ok()
}

/// `aaaa…`, where the fixtures' reviews start
fn base_commit() -> atm_common::ObjectId {
    atm_common::ObjectId::parse(&"a".repeat(40)).unwrap()
}

/// A round at the commit `bbbb…`, made by `by`
pub(crate) fn round(by: &str) -> Increment {
    Increment {
        version: at_commit(&atm_common::ObjectId::parse(&"b".repeat(40)).unwrap()),
        submodule: None,
        note: atm_review::code_review::Markdown::new(""),
        by: Actor::from(by),
    }
}

/// A round of the working copy's change on `aaaa…`, made by `by`: for a project in a folder, whose store would keep a
/// commit round's commit, which a fixture's isn't (ADR-018 §7)
pub(crate) fn round_of_changes(by: &str) -> Increment {
    Increment {
        version: stored(Some(&base_commit()), ""),
        ..round(by)
    }
}

/// [`round_of_changes`], changing a line of `path`: a round whose files are known with no version control
pub(crate) fn round_changing(path: &str, by: &str) -> Increment {
    let change =
        format!("diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -1 +1 @@\n-1\n+2\n");
    Increment {
        version: stored(Some(&base_commit()), &change),
        ..round(by)
    }
}

/// A review of `tasks` titled "The change", `status`, by `author` (none: not known yet), decided by Hakan, its work
/// starting at `aaaa…`
pub(crate) fn new_review(tasks: &[&str], status: Status, author: Option<&str>) -> CodeReview {
    let data = review_data(
        "The change",
        "",
        status,
        author.map(Actor::from),
        vec![Actor::from(HAKAN)],
    );
    let tasks = tasks
        .iter()
        .map(|t| atm_common::TaskHandle::parse(t).unwrap())
        .collect();
    new_code_review(data, tasks, baseline_at(Some(&base_commit())))
}

/// A live review titled "As it is", opened by `author`, of the working copy against `1111…` (ATM-1123): no round, no
/// task, no reviewer named
pub(crate) fn new_live(author: &str) -> LiveReview {
    new_live_review(
        "As it is",
        Some(Actor::from(author)),
        Vec::new(),
        atm_common::ObjectId::parse(&"1".repeat(40)).unwrap(),
    )
}

/// The tasks of a project, as a list `project` takes
pub(crate) fn tasks(list: &[Value]) -> Value {
    Value::Array(list.to_vec())
}
