use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};

use atm_lib::reviews::{CodeReview, Increment, ReviewRef, ReviewStore, Status};
use atm_lib::{AtmConfig, AtmRuntime, Project};

pub const LATER: &str = "2999-01-01T00:00:00Z";

pub const LAPSED: &str = "2000-01-01T00:00:00Z";

pub const PROVISIONAL: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8012";

pub struct Dir(pub std::path::PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn dir() -> Dir {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let count = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("atm-lib-reviews-{}-{count}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    Dir(atm_common::pathtext::canonical(&path).unwrap())
}

pub fn git(args: &[&str], cwd: &Path) {
    let mut all = vec!["-c", "user.name=t", "-c", "user.email=t@example.com"];
    all.extend_from_slice(args);
    assert!(
        atm_db::git::Git::system().ask(&all, cwd).is_some(),
        "git {args:?}"
    );
}

/// A project in git with tasks T-1 and T-2 (in progress, `blocker`), as `actor`.
pub fn project(root: &Path, actor: &str) -> Project {
    let tasks = json!({
        "meta": { "project": "Reviews", "review": "blocker" },
        "tasks": [
            { "id": "T-1", "name": "One", "type": "feature", "status": "in_progress", "started_by": "claude:1" },
            { "id": "T-2", "name": "Two", "type": "feature", "status": "in_progress" },
        ]
    });
    std::fs::create_dir_all(root.join(".agentic-task-manager")).unwrap();
    std::fs::write(
        root.join(".agentic-task-manager/tasks.json"),
        tasks.to_string(),
    )
    .unwrap();
    reopen(root, actor)
}

/// The project in `root`, opened by an atm of its own (its workspaces in memory, its state folder in `root`'s git
/// folder, in an empty environment), as `actor`.
pub fn reopen(root: &Path, actor: &str) -> Project {
    let state = root.join(".git").join("atm-state");
    let atm = AtmRuntime::new(
        AtmConfig::new(state),
        Arc::new(atm_db::MemoryWorkspaceStore::new()),
    )
    .with_environment(Arc::new(atm_common::FakeEnvironment::default()));
    let stores = atm_lib::register_known_stores(
        atm_lib::StoreRegistry::default(),
        atm_lib::ProjectRuntime::git(&atm),
    );
    atm.with_stores(stores)
        .open_project(&atm_common::ProjectAddress::of_folder(root))
        .unwrap()
        .with_actor(Some(actor.into()))
}

fn base() -> atm_common::ObjectId {
    atm_common::ObjectId::parse(&"a".repeat(40)).unwrap()
}

/// A first round by the agent: a change stored on [`base`] (a commit round's commit would have to be one the repository
/// has, to be kept, ADR-018 §7)
pub fn round() -> Increment {
    Increment {
        version: Box::new(atm_review::code_review::DiffCodeVersion {
            base: Some(atm_lib::reviews::CommitId::new(base())),
            patch: atm_lib::reviews::Patch(String::new()),
        }),
        submodule: None,
        note: atm_review::code_review::Markdown::new(""),
        by: "claude:1".into(),
    }
}

/// A review `title` of `tasks`, `status`, by the agent, decided by Hakan, its work starting at [`base`]
pub fn opening(title: &str, tasks: &[&str], status: Status) -> CodeReview {
    let data = atm_lib::reviews::review_data(
        title,
        "",
        status,
        Some("claude:1".into()),
        vec!["Hakan".into()],
    );
    let tasks = tasks
        .iter()
        .map(|t| atm_lib::reviews::task_handle(t).unwrap())
        .collect();
    atm_lib::reviews::new_code_review(data, tasks, atm_lib::reviews::baseline_at(Some(&base())))
}

/// `id` as a task's ID.
pub fn tid(id: &str) -> atm_common::TaskId {
    atm_common::TaskId::parse(id).unwrap()
}

pub fn task(project: &Project, id: &str) -> Value {
    json!(project.data().task(&tid(id)).unwrap().unwrap())
}

/// The page of one view of `review`, as it is served
pub fn review_page(
    project: &Project,
    review: &ReviewRef,
    round: Option<u32>,
    against: Option<u32>,
) -> atm_common::Result<Value> {
    atm_lib::review_pages::review_page(project, review, round, against).map(|page| json!(page))
}

/// A project of `tasks`, its claims `claims` (by task ID), as `actor`.
pub fn project_of(root: &Path, actor: &str, tasks: &Value, claims: &Value) -> Project {
    let folder = root.join(".agentic-task-manager");
    std::fs::create_dir_all(&folder).unwrap();
    let document = json!({ "meta": { "project": "Reviews", "review": "blocker" }, "tasks": tasks });
    std::fs::write(folder.join("tasks.json"), document.to_string()).unwrap();
    std::fs::write(
        folder.join("claims-store.json"),
        json!({ "claims": claims }).to_string(),
    )
    .unwrap();
    reopen(root, actor)
}

/// The claim on task `id` runs out (§3.3 of docs/task-review-state-machine.md): its lease is put in the past, as two
/// hours with no renewal leave it, and the next atm command applies the lapse (here `atm claim list`'s): the task back
/// in to do, with its "lease expired" note.
pub fn lapse(project: &mut Project, id: &str) {
    let task = tid(id);
    if let Some(held) = project.local_record().read().claim(&task) {
        let mut stored = json!(held);
        stored["lease_expires_at"] = LAPSED.into();
        let lapsed = serde_json::from_value(stored).expect("a claim");
        project
            .write_records(&[], &[atm_lib::changes::ClaimChange::Set(task, lapsed)])
            .unwrap();
    }
    atm_lib::claims::expire_claims(project).unwrap();
}

/// Task `id`'s number moved to `to` at a merge (ADR-009): its old key kept as an alias, as the merge driver leaves it.
pub fn renumber(project: &mut Project, id: &str, to: u64) {
    let id = tid(id);
    let before = project.data().task(&id).unwrap().unwrap();
    let key = project.task_key(&before);
    let mut stored = json!(before);
    stored["number"] = to.into();
    stored["aliases"] = json!([key]);
    let after: atm_common::Task = serde_json::from_value(stored).expect("a task");
    let update = atm_lib::changes::RecordWrite::UpdateTask(
        atm_lib::TaskPlace::Working,
        id,
        atm_lib::changes::FieldChanges::between(&before, &after),
    );
    project.write_records(&[update], &[]).unwrap();
}

/// Task `id` gone from the project's task file, as another branch's merge or a hand edit can leave it.
pub fn whole_record(project: &Project) -> atm_common::ProjectRecord {
    let data = project.data();
    data.working_record(
        &data.project_settings().unwrap(),
        data.tasks(&atm_db::Query::new()).unwrap(),
    )
    .unwrap()
}

pub fn drop_task(project: &mut Project, id: &str) {
    let before = whole_record(project);
    let id = tid(id);
    let after = before.with_tasks(
        before
            .tasks()
            .iter()
            .filter(|t| t.id() != Some(&id))
            .cloned()
            .collect(),
    );
    let writes =
        atm_lib::changes::record_writes(&before, &after, atm_common::Collection::Tasks).unwrap();
    project.write_records(&writes, &[]).unwrap();
}

pub fn claim(task: &str, agent: &str, until: &str) -> Value {
    json!({ "task": task, "agent": agent, "lease_expires_at": until, "claimed_at": "2026-11-19T10:00:00Z" })
}

pub fn waiting(
    project: &mut Project,
    tasks: &[&str],
) -> atm_common::Result<atm_lib::reviews::ReviewHeader> {
    atm_lib::reviews::create(
        project,
        opening("The change", tasks, Status::Waiting),
        &round(),
    )
}

pub fn no_review(project: &Project) -> bool {
    atm_lib::reviews::store(project)
        .unwrap()
        .review(&ReviewRef("CR-1".into()))
        .is_err()
}

pub fn task_of(project: &Project, id: &str) -> Value {
    task(&reopen(project.root().unwrap(), "claude:1"), id)
}

/// `project`'s review `header`, its data changed by `change` whatever the rules say: a review that came to it
pub fn change_review(
    project: &Project,
    header: &atm_lib::reviews::ReviewHeader,
    change: impl FnOnce(&mut atm_review::code_review::ReviewData),
) {
    let mut store = atm_lib::reviews::store(project).unwrap();
    let review = store.review(&header.reference).unwrap();
    atm_review::records::change_data(&mut *store, &review, change).unwrap();
}

pub fn open_review(project: &mut Project, tasks: &[&str]) -> atm_lib::reviews::ReviewHeader {
    atm_lib::reviews::create(project, opening("Both", tasks, Status::Waiting), &round()).unwrap()
}

/// A live review opened by Hakan on the agent's change to `a.txt` (one line added), committed `one`
pub fn live(dir: &Path) -> (Project, ReviewRef) {
    git(&["init", "-q"], dir);
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    let project = project(dir, "claude:1");
    git(&["add", "-A"], dir);
    git(&["commit", "-q", "-m", "base"], dir);
    std::fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
    let baseline = atm_lib::reviews::rounds::baseline(&project.vcs().unwrap(), "HEAD").unwrap();
    let mut hakan = reopen(dir, "Hakan");
    let live =
        atm_lib::reviews::new_live_review("Live", Some("Hakan".into()), Vec::new(), baseline);
    let header = atm_lib::reviews::create_live(&mut hakan, live).unwrap();
    (hakan, ReviewRef(header.reference.0))
}

/// A project in task keys' format: ATM-11 final, ATM-12 provisional, both in progress (`blocker`), as `actor`.
pub fn keyed(root: &Path, actor: &str) -> Project {
    let tasks = json!({
        "meta": { "project": "Keyed", "format": 2, "key": "ATM", "next_number": 13, "review": "blocker" },
        "tasks": [
            { "id": "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8011", "number": 11, "key_final": true, "name": "Final",
              "type": "feature", "status": "in_progress", "started_by": "claude:1" },
            { "id": PROVISIONAL, "number": 12, "key_final": false, "name": "Provisional",
              "type": "feature", "status": "in_progress", "started_by": "claude:1" },
        ]
    });
    std::fs::create_dir_all(root.join(".agentic-task-manager")).unwrap();
    std::fs::write(
        root.join(".agentic-task-manager/tasks.json"),
        tasks.to_string(),
    )
    .unwrap();
    reopen(root, actor)
}
