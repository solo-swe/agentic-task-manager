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

pub(crate) const NOW: &str = "2026-05-01T08:00:00Z";

pub(crate) const LATER: &str = "2026-05-01T12:00:00Z";

pub(crate) const AGENT: &str = "claude:1";
pub(crate) const HAKAN: &str = "Hakan";

pub(crate) fn in_progress(id: &str) -> Value {
    json!({"id": id, "name": id, "type": "feature", "status": "in_progress", "started_by": AGENT})
}

pub(crate) fn with_status(id: &str, status: &str) -> Value {
    json!({"id": id, "name": id, "type": "feature", "status": status})
}

pub(crate) fn claim(task: &str, agent: &str, until: &str) -> Value {
    json!({"task": task, "agent": agent, "claimed_at": NOW, "lease_expires_at": until})
}

fn task_store(tasks: &Value) -> atm_db::MemoryStore {
    let list: Vec<Task> = tasks
        .as_array()
        .unwrap()
        .iter()
        .map(|t| serde_json::from_value::<atm_common::Task>(t.clone()).unwrap())
        .collect();
    let meta = json!({"project": "Reviews", "review": "blocker"});
    atm_db::MemoryStore::new(list, Vec::new(), meta.as_object().unwrap()).unwrap()
}

fn listing_project(tasks: &Value, claims: &Value, runtime: MemoryRuntime) -> MemoryRuntime {
    listing_store(task_store(tasks), claims, runtime)
}

fn listing_store(
    store: atm_db::MemoryStore,
    claims: &Value,
    runtime: MemoryRuntime,
) -> MemoryRuntime {
    let clock: Arc<dyn Clock> = Arc::clone(runtime.clock()) as Arc<dyn Clock>;
    runtime
        .listing("default", "p1", store)
        .with_claims("p1", json!({"claims": claims}).as_object().unwrap())
        .with_reviews("p1", Arc::new(Mutex::new(Reviews::new().with_clock(clock))))
}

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

pub(crate) fn project(tasks: &Value, actor: &str) -> Project {
    project_at(
        tasks,
        &json!({}),
        actor,
        MemoryRuntime::default().at_iso(NOW),
    )
}

pub(crate) fn project_read_by_name(tasks: &Value, actor: &str) -> Project {
    listing_store(
        task_store(tasks).reading_lazily(),
        &json!({}),
        MemoryRuntime::default().at_iso(NOW),
    )
    .open("p1")
    .with_actor(Some(actor.into()))
}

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

pub(crate) fn project_on(tasks: &Value, actor: &str, vcs: Vcs) -> Project {
    project_on_in(tasks, actor, vcs, MemoryRuntime::default().at_iso(NOW))
}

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

pub(crate) fn as_actor(project: Project, actor: &str) -> Project {
    project.with_actor(Some(actor.into()))
}

pub(crate) fn task(project: &Project, id: &str) -> Value {
    serde_json::to_value(project.store().get_task(&tid(id)).unwrap().unwrap()).unwrap()
}

pub(crate) fn tid(id: &str) -> atm_common::TaskId {
    atm_common::TaskId::parse(id).unwrap()
}

pub(crate) fn tids(ids: &[&str]) -> Vec<atm_common::TaskId> {
    ids.iter().map(|id| tid(id)).collect()
}

pub(crate) fn notes(project: &Project, id: &str) -> Vec<String> {
    task(project, id)["notes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| n["text"].as_str().map(String::from))
        .collect()
}

pub(crate) fn review(project: &Project, reference: &str) -> Review {
    crate::reviews::read(project, &ReviewRef(reference.into())).unwrap()
}

pub(crate) fn model(project: &Project, reference: &str) -> atm_review::code_review::ReviewModel {
    store(project)
        .unwrap()
        .review(&ReviewRef(reference.into()))
        .unwrap()
}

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

pub(crate) fn at_commit(
    commit: &atm_common::ObjectId,
) -> Box<dyn atm_review::code_review::CodeVersion> {
    Box::new(atm_review::code_review::CommitCodeVersion {
        commit: atm_review::code_review::CommitId::new(commit.clone()),
    })
}

pub(crate) fn stored(
    base: Option<&atm_common::ObjectId>,
    patch: &str,
) -> Box<dyn atm_review::code_review::CodeVersion> {
    Box::new(atm_review::code_review::DiffCodeVersion {
        base: base.cloned().map(atm_review::code_review::CommitId::new),
        patch: Patch(patch.into()),
    })
}

pub(crate) fn open_in<S: ReviewStore + ?Sized>(
    store: &mut S,
    review: CodeReview,
    first: &Increment,
) -> super::ReviewHeader {
    atm_review::records::keep_opened(store, review, first).unwrap()
}

pub(crate) fn open(
    project: &Project,
    review: CodeReview,
    first: &Increment,
) -> super::ReviewHeader {
    open_in(&mut *store(project).unwrap(), review, first)
}

pub(crate) fn set_status(project: &Project, reference: &ReviewRef, status: Status) {
    let mut reviews = store(project).unwrap();
    let review = reviews.review(reference).unwrap();
    atm_review::records::change_data(&mut *reviews, &review, |data| data.status = status).unwrap();
}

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

pub(crate) fn has_review(project: &Project, reference: &str) -> bool {
    store(project)
        .unwrap()
        .review(&ReviewRef(reference.into()))
        .is_ok()
}

fn base_commit() -> atm_common::ObjectId {
    atm_common::ObjectId::parse(&"a".repeat(40)).unwrap()
}

pub(crate) fn round(by: &str) -> Increment {
    Increment {
        version: at_commit(&atm_common::ObjectId::parse(&"b".repeat(40)).unwrap()),
        submodule: None,
        note: atm_review::code_review::Markdown::new(""),
        by: Actor::from(by),
    }
}

pub(crate) fn round_of_changes(by: &str) -> Increment {
    Increment {
        version: stored(Some(&base_commit()), ""),
        ..round(by)
    }
}

pub(crate) fn round_changing(path: &str, by: &str) -> Increment {
    let change =
        format!("diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -1 +1 @@\n-1\n+2\n");
    Increment {
        version: stored(Some(&base_commit()), &change),
        ..round(by)
    }
}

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

pub(crate) fn new_live(author: &str) -> LiveReview {
    new_live_review(
        "As it is",
        Some(Actor::from(author)),
        Vec::new(),
        atm_common::ObjectId::parse(&"1".repeat(40)).unwrap(),
    )
}

pub(crate) fn tasks(list: &[Value]) -> Value {
    Value::Array(list.to_vec())
}
