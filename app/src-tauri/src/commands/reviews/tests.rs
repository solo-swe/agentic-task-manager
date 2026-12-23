//! The review and draft commands, each called as the page calls it from a mock app whose state is an atm of memory
//! parts (a project keyed `APP`, its reviews in memory, a fake repository whose files are reviewed whole, atm's state
//! folder, the drafts', the test's own): what each writes as the user, what it answers, and each class of refusal
//! as atm-lib's kind, nothing written. The review rules (who may decide, what a comment may say) are atm-lib's.

use std::sync::{Arc, Mutex};

use atm_common::test_dir::TestDir;
use atm_lib::reviews::ReviewRef;
use atm_lib::runtime::MemoryRuntime;
use atm_lib::workspaces::Member;
use atm_lib::{FakeRepository, ReviewMemoryStore};
use serde_json::{Value, json};
use tauri::Manager;
use tauri::async_runtime::block_on;
use tauri::test::MockRuntime;

use super::super::tests::{app_on, project_id, tasks_with, workspace_id};
use super::*;

/// An atm listing as `p1` a project keyed `APP` with the tasks `APP-1` and `APP-2`, its reviews in memory, on a working
/// copy of `a.txt` and `docs/plan.md`, atm's state folder in `dir`
fn fixture(dir: &TestDir) -> MemoryRuntime {
    let repo = FakeRepository::with_files(&[("a.txt", "one\ntwo\n"), ("docs/plan.md", "# Plan\n")]);
    MemoryRuntime::of(tasks_with(
        &json!([
            {"id": "APP-1", "name": "One", "status": "in_progress"},
            {"id": "APP-2", "name": "Two", "status": "pending"},
        ]),
        &json!({"project": "App", "key": "APP"}),
    ))
    .with_vcs("p1", repo.handle())
    .with_reviews("p1", Arc::new(Mutex::new(ReviewMemoryStore::new())))
    .with_state_dir(dir.path())
}

fn default() -> WorkspaceId {
    WorkspaceId::default_workspace()
}

fn p1() -> ProjectId {
    project_id("p1")
}

fn request<T: serde::de::DeserializeOwned>(body: Value) -> RequestBody<T> {
    RequestBody::from_json(body)
}

/// An answer as the page receives it: its JSON
fn sent(answer: &impl serde::Serialize) -> Value {
    serde_json::to_value(answer).expect("an answer is JSON")
}

/// `fixture`'s app with the review `CR-1` opened, of the working copy (its files, as `HEAD` has none), as the user
fn with_review(fixture: &MemoryRuntime) -> tauri::App<MockRuntime> {
    let app = app_on(fixture);
    let opened = block_on(create_review(
        app.state(),
        default(),
        p1(),
        request(json!({"title": "Look", "change": {"uncommitted": true}})),
    ))
    .expect("CR-1 opened");
    assert_eq!(sent(&opened)["reference"], "CR-1");
    app
}

fn member(atm: &MemoryRuntime) -> Member {
    atm.workspaces()
        .workspace(&default())
        .and_then(|w| w.member(&p1()))
        .expect("p1")
}

/// The project's reviews, `CR-1`'s page and the user's drafts on it, as atm-lib has them: what a change wrote
fn written(atm: &MemoryRuntime) -> Value {
    let member = member(atm);
    let cr1 = ReviewRef("CR-1".into());
    let reviews = member
        .reviews(&atm_lib::review_pages::ReviewQuery::default())
        .expect("its reviews");
    let page = member.review(&cr1, None, None).ok();
    let drafts = member
        .project_as_user()
        .and_then(|user| review_drafts::list_drafts(&user, &cr1))
        .unwrap_or_default();
    json!({"reviews": reviews, "page": page, "drafts": drafts})
}

/// `CR-1`'s page as JSON text, to look for what a change wrote
fn page(atm: &MemoryRuntime) -> String {
    json!(
        member(atm)
            .review(&ReviewRef("CR-1".into()), None, None)
            .expect("CR-1")
    )
    .to_string()
}

/// An unsaved live view is no review: a comment on `live` is refused and saves nothing; on the live review the page
/// created, it is an ordinary comment
#[test]
fn a_comment_on_an_unsaved_live_view_is_refused_and_on_the_live_review_added() {
    let dir = TestDir::new();
    let atm = fixture(&dir);
    let app = app_on(&atm);
    let comment = |review: &str| {
        block_on(add_review_comment(
            app.state(),
            default(),
            p1(),
            review.into(),
            request(json!({"path": "a.txt", "lines": [1, 1], "body": "Why one?"})),
        ))
    };
    assert!(comment("live").is_err());
    assert!(written(&atm)["page"].is_null(), "nothing saved");
    block_on(create_review(
        app.state(),
        default(),
        p1(),
        request(json!({"title": "Live review", "start": "live", "change": {}})),
    ))
    .expect("the live review");
    let saved = sent(&comment("CR-1").expect("added"));
    assert_eq!(saved["comment"], json!("c1"));
    assert_eq!(saved["change"]["review"]["status"], "live");
    assert!(
        saved.get("reply_to").is_none(),
        "a chain answers no reply_to"
    );
    assert!(page(&atm).contains("Why one?"));
}

/// A review opened is its header; its tasks, comments, replies, pokes and a comment resolved are each written as the
/// user and answer what they made or changed
#[test]
fn each_change_writes_as_the_user_and_answers_what_it_made_or_changed() {
    let dir = TestDir::new();
    let atm = fixture(&dir);
    let app = with_review(&atm);
    let cr1 = || "CR-1".to_string();

    let tasks = block_on(set_review_tasks(
        app.state(),
        default(),
        p1(),
        cr1(),
        vec!["APP-1".into(), "APP-2".into()],
    ))
    .expect("its tasks");
    assert_eq!(sent(&tasks)["tasks"], json!(["APP-1", "APP-2"]));

    let made = sent(
        &block_on(add_review_comment(
            app.state(),
            default(),
            p1(),
            cr1(),
            request(json!({"path": "a.txt", "lines": [1, 2], "body": "Why?"})),
        ))
        .expect("a comment"),
    );
    assert_eq!(made["review"], "CR-1");
    let id = made["comment"].as_str().expect("its ID").to_owned();
    assert!(page(&atm).contains("Why?"));
    // Each answer carries what the change left the page showing (ATM-982): the chain it is in, for the page to apply
    let top = |answer: &Value| answer["change"]["chain"]["comments"][0].clone();
    assert_eq!(top(&made)["id"], json!(id));
    assert_eq!(made["change"]["review"]["reference"], "CR-1");
    assert!(made["change"]["can"].is_object());

    let edited = sent(
        &block_on(update_review_comment(
            app.state(),
            default(),
            p1(),
            cr1(),
            id.clone(),
            request(json!({"body": "Why, though?"})),
        ))
        .expect("edited"),
    );
    assert_eq!(
        (&edited["review"], &edited["comment"]),
        (&json!("CR-1"), &json!(id))
    );
    assert_eq!(top(&edited)["body"], "Why, though?");
    assert!(page(&atm).contains("Why, though?"));

    let reply = sent(
        &block_on(reply_to_review_comment(
            app.state(),
            default(),
            p1(),
            cr1(),
            id.clone(),
            "Because.".into(),
        ))
        .expect("a reply"),
    );
    assert_eq!(
        (&reply["review"], &reply["reply_to"]),
        (&json!("CR-1"), &json!(id))
    );
    assert!(reply["comment"].is_string());
    assert_eq!(top(&reply)["replies"][0]["body"], "Because.");
    assert!(page(&atm).contains("Because."));

    for body in [Some("Where are we?".to_string()), None] {
        let poke = sent(
            &block_on(poke_review(app.state(), default(), p1(), cr1(), body)).expect("a poke"),
        );
        assert_eq!(poke["review"], "CR-1");
        assert!(poke["poke"].is_string());
    }
    assert!(page(&atm).contains("Where are we?"));

    let resolved = sent(
        &block_on(update_review_comment(
            app.state(),
            default(),
            p1(),
            cr1(),
            id.clone(),
            request(json!({"resolved": true})),
        ))
        .expect("resolved"),
    );
    assert_eq!(resolved["comment"], json!(id));
    assert_eq!(top(&resolved)["resolved"], true);
}

/// A decision and closing answer the review's header with the status they leave
#[test]
fn a_decision_and_closing_answer_the_status_they_leave() {
    let dir = TestDir::new();
    let atm = fixture(&dir);
    let app = with_review(&atm);
    let decided = block_on(submit_review_decision(
        app.state(),
        default(),
        p1(),
        "CR-1".into(),
        request(json!({"decision": "approve", "override_rules": {"reason": "On a call."}})),
    ))
    .expect("decided");
    assert_eq!(sent(&decided)["status"], "approved");
    let another = block_on(create_review(
        app.state(),
        default(),
        p1(),
        request(json!({"title": "Another", "change": {"uncommitted": true}})),
    ))
    .expect("CR-2 opened");
    assert_eq!(sent(&another)["reference"], "CR-2");
    let closed = block_on(close_review(
        app.state(),
        default(),
        p1(),
        "CR-2".into(),
        request(json!({"status": "closed", "reason": "Not needed."})),
    ))
    .expect("closed");
    assert_eq!(sent(&closed)["status"], "closed");
    // ATM-1111: reopened, with why
    let reopened = block_on(reopen_review(
        app.state(),
        default(),
        p1(),
        "CR-2".into(),
        "Needed after all.".into(),
    ))
    .expect("reopened");
    assert_eq!(sent(&reopened)["status"], "waiting");
}

/// The user's drafts: none, then one made, changed and thrown away, each answered as atm-lib has it
#[test]
fn the_drafts_are_the_users_each_made_changed_and_thrown_away() {
    let dir = TestDir::new();
    let atm = fixture(&dir);
    let app = with_review(&atm);
    let drafts = || {
        sent(
            &block_on(list_review_drafts(
                app.state(),
                default(),
                p1(),
                "CR-1".into(),
            ))
            .expect("the drafts"),
        )
    };
    assert_eq!(drafts(), json!({"review": "CR-1", "drafts": []}));
    let made = sent(
        &block_on(add_review_draft(
            app.state(),
            default(),
            p1(),
            "CR-1".into(),
            request(json!({"path": "a.txt", "lines": [1, 2], "body": "Why?"})),
        ))
        .expect("a draft"),
    );
    assert_eq!(
        (&made["body"], &made["path"]),
        (&json!("Why?"), &json!("a.txt"))
    );
    let id = made["id"].as_str().expect("its ID").to_owned();
    assert_eq!(drafts()["drafts"], json!([made]));
    let changed = block_on(update_review_draft(
        app.state(),
        default(),
        p1(),
        "CR-1".into(),
        id.clone(),
        "Why not?".into(),
    ))
    .expect("changed");
    assert_eq!(sent(&changed)["body"], "Why not?");
    assert_eq!(drafts()["drafts"][0]["body"], "Why not?");
    let removed = block_on(remove_review_draft(
        app.state(),
        default(),
        p1(),
        "CR-1".into(),
        id.clone(),
    ))
    .expect("removed");
    assert_eq!(
        sent(&removed),
        json!({"review": "CR-1", "draft": id, "removed": true})
    );
    assert_eq!(drafts()["drafts"], json!([]));
}

/// What isn't a request, a review or comment that isn't there, a workspace or project that isn't: each refused as
/// atm-lib's kind, and nothing written
#[test]
#[allow(clippy::too_many_lines)] // reason: one table, a row per case
fn a_change_atm_lib_refuses_is_its_kind_and_writes_nothing() {
    fn kind(result: Result<impl serde::Serialize, AppError>) -> &'static str {
        match result {
            Ok(answer) => panic!("not refused: {}", sent(&answer)),
            Err(AppError::NotFound(_)) => "not_found",
            Err(AppError::Invalid(_)) => "invalid",
            Err(AppError::Refused(_)) => "refused",
            Err(AppError::Conflict(_)) => "conflict",
            Err(AppError::TooLarge(_)) => "too_large",
            Err(AppError::Failed(_)) => "failed",
        }
    }
    let dir = TestDir::new();
    let atm = fixture(&dir);
    let app = with_review(&atm);
    let before = written(&atm);
    let state = || app.state::<AppState>();
    let (cr1, cr9) = (|| "CR-1".to_string(), || "CR-9".to_string());
    for (what, refused, expected) in [
        (
            "a review that isn't a request",
            kind(block_on(create_review(
                state(),
                default(),
                p1(),
                request(json!([])),
            ))),
            "invalid",
        ),
        (
            "a comment that isn't one",
            kind(block_on(add_review_comment(
                state(),
                default(),
                p1(),
                cr1(),
                request(json!({"body": 3})),
            ))),
            "invalid",
        ),
        (
            "a comment on no such review",
            kind(block_on(add_review_comment(
                state(),
                default(),
                p1(),
                cr9(),
                request(json!({"body": "Hi"})),
            ))),
            "not_found",
        ),
        (
            "an edit of no such comment",
            kind(block_on(update_review_comment(
                state(),
                default(),
                p1(),
                cr1(),
                "c99".into(),
                request(json!({"body": "Hi"})),
            ))),
            "not_found",
        ),
        (
            "a reply to no such comment",
            kind(block_on(reply_to_review_comment(
                state(),
                default(),
                p1(),
                cr1(),
                "c99".into(),
                "Hi".into(),
            ))),
            "not_found",
        ),
        (
            "a poke of no such review",
            kind(block_on(poke_review(state(), default(), p1(), cr9(), None))),
            "not_found",
        ),
        (
            "a reopening of no such review",
            kind(block_on(reopen_review(
                state(),
                default(),
                p1(),
                cr9(),
                "Again.".into(),
            ))),
            "not_found",
        ),
        (
            "a reopening without a reason",
            kind(block_on(reopen_review(
                state(),
                default(),
                p1(),
                cr1(),
                " ".into(),
            ))),
            "invalid",
        ),
        (
            "a decision that isn't one",
            kind(block_on(submit_review_decision(
                state(),
                default(),
                p1(),
                cr1(),
                request(json!({"decision": "maybe"})),
            ))),
            "invalid",
        ),
        (
            "a removal of no such draft",
            kind(block_on(remove_review_draft(
                state(),
                default(),
                p1(),
                cr1(),
                "d99".into(),
            ))),
            "not_found",
        ),
        (
            "a decision on no such review",
            kind(block_on(submit_review_decision(
                state(),
                default(),
                p1(),
                cr9(),
                request(json!({"decision": "approve"})),
            ))),
            "not_found",
        ),
        (
            "a closing of no such review",
            kind(block_on(close_review(
                state(),
                default(),
                p1(),
                cr9(),
                request(json!({"status": "closed", "reason": "Not now"})),
            ))),
            "not_found",
        ),
        (
            "tasks of no such review",
            kind(block_on(set_review_tasks(
                state(),
                default(),
                p1(),
                cr9(),
                Vec::new(),
            ))),
            "not_found",
        ),
        (
            "a closing that isn't one",
            kind(block_on(close_review(
                state(),
                default(),
                p1(),
                cr1(),
                request(json!("closed")),
            ))),
            "invalid",
        ),
        (
            "a draft that isn't one",
            kind(block_on(add_review_draft(
                state(),
                default(),
                p1(),
                cr1(),
                request(json!(7)),
            ))),
            "invalid",
        ),
        (
            "an edit of no such draft",
            kind(block_on(update_review_draft(
                state(),
                default(),
                p1(),
                cr1(),
                "d99".into(),
                "Hi".into(),
            ))),
            "not_found",
        ),
        (
            "no such workspace",
            kind(block_on(list_review_drafts(
                state(),
                workspace_id("gone"),
                p1(),
                cr1(),
            ))),
            "not_found",
        ),
        (
            "no such project",
            kind(block_on(remove_review_draft(
                state(),
                default(),
                project_id("p9"),
                cr1(),
                "d1".into(),
            ))),
            "not_found",
        ),
    ] {
        assert_eq!(refused, expected, "{what}");
    }
    assert_eq!(written(&atm), before);
}
