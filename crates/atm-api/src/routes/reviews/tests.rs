//! The review rules (who may decide, what a comment may say) are atm-lib's and its tests'; the checks before a change
//! reaches a route (Host, Origin, session token, JSON) are `serve_request`'s. Here, on fixtures (a project with its
//! reviews in memory and a fake repository whose files are reviewed whole): which route each method and resource reach,
//! what each change writes and answers, the reads' answers and the live page's `ETag`, and each class of refusal.

use std::sync::{Arc, Mutex};

use atm_lib::{FakeRepository, ReviewMemoryStore};

use atm_lib::runtime::MemoryRuntime;

use super::super::test_support::{Answer, answer, having, plain, project_with, query};
use super::*;
use atm_common::test_dir::TestDir;
use serde_json::{Value, json};

const REVIEWS: &str = "/api/v2/workspaces/default/projects/p1/reviews";

/// A working copy of `a.txt` and `docs/plan.md`, each tracked.
fn repository() -> FakeRepository {
    FakeRepository::with_files(&[("a.txt", "one\ntwo\n"), ("docs/plan.md", "# Plan\n")])
}

/// An atm listing as `p1` a project keyed `APP` with the tasks `APP-1` and `APP-2`, its reviews in memory, on `repo`.
fn reviewed(repo: &FakeRepository) -> MemoryRuntime {
    MemoryRuntime::of(project_with(
        &json!([
            {"id": "APP-1", "name": "One", "status": "in_progress"},
            {"id": "APP-2", "name": "Two", "status": "pending"},
        ]),
        &json!({"project": "App", "key": "APP"}),
    ))
    .with_vcs("p1", repo.handle())
    .with_reviews("p1", Arc::new(Mutex::new(ReviewMemoryStore::new())))
}

/// The fixture: that project as `p1`, atm's state folder (the drafts) in `dir`.
fn fixture(dir: &TestDir) -> MemoryRuntime {
    reviewed(&repository()).with_state_dir(dir.path())
}

/// `fixture`'s project with the review `CR-1` opened, of the working copy (its files, as `HEAD` has none), as the user.
fn with_review(dir: &TestDir) -> MemoryRuntime {
    let fixture = fixture(dir);
    let opened = send(
        &fixture,
        &Method::POST,
        "",
        json!({"title": "Look", "change": {"uncommitted": true}}),
    );
    assert_eq!(opened.status, StatusCode::CREATED, "{}", opened.json());
    assert_eq!(opened.unstamped()["reference"], "CR-1");
    fixture
}

fn send(fixture: &MemoryRuntime, method: &Method, resource: &str, body: Value) -> Answer {
    answer(serve_review_change(
        &Projects::of(fixture.workspaces()),
        method,
        &format!("{REVIEWS}{resource}"),
        &super::super::tests::body(body),
    ))
}

fn r(cr: &str) -> ReviewRef {
    ReviewRef(cr.into())
}

/// The project's reviews and the user's drafts on `CR-1`, as atm-lib has them: what a change wrote.
fn written(fixture: &MemoryRuntime) -> Value {
    let member = fixture.member("p1");
    let reviews = member.reviews(&ReviewQuery::default()).unwrap();
    let page = member.review(&r("CR-1"), None, None).ok();
    let drafts = member
        .project_as_user()
        .and_then(|user| review_drafts::list_drafts(&user, &r("CR-1")))
        .unwrap_or_default();
    json!({"reviews": reviews, "page": page, "drafts": drafts})
}

#[test]
fn only_a_projects_reviews_take_changes() {
    for path in [
        "/api/v2/workspaces/w/projects/p/reviews",
        "/api/v2/workspaces/w/projects/p/reviews/",
        "/api/v2/workspaces/w/projects/p/reviews/CR-1/comments/c1/replies",
    ] {
        assert!(is_reviews_path(path), "{path}");
    }
    for path in [
        "/api/v2/workspaces/w/projects/p/tasks",
        "/api/v2/workspaces/w/projects/p/reviewsx",
        "/api/v2/workspaces//projects/p/reviews",
        "/api/v2/workspaces/w/projects//reviews",
        "/api/v2/workspaces/w/project/p/reviews",
        "/api/v1/projects/p/reviews",
        "/api/v2/workspaces/w/projects/p",
        "api/v2/workspaces/w/projects/p/reviews",
        "/x/api/v2/workspaces/w/projects/p/reviews",
        "",
    ] {
        assert!(!is_reviews_path(path), "{path}");
    }
}

/// The list is atm-lib's for the query's filters (`status` repeated, the others their first value, a blank one none),
/// stamped and never cached
#[test]
fn the_list_is_the_querys_reviews_stamped_and_never_cached() {
    let dir = TestDir::new();
    let fixture = with_review(&dir);
    let member = fixture.member("p1");
    for (text, wanted) in [
        ("", ReviewQuery::default()),
        ("unknown=x&&", ReviewQuery::default()),
        (
            "q=two+words&status=open&status=live&author=claude%3Aa&reviewer=Ana&task=ATM-1&branch=dev%2F1",
            ReviewQuery {
                q: "two words".into(),
                status: vec!["open".into(), "live".into()],
                author: Some("claude:a".into()),
                reviewer: Some("Ana".into()),
                task: Some("ATM-1".into()),
                branch: Some("dev/1".into()),
            },
        ),
        (
            "author=a&author=b&q=first&q=second",
            ReviewQuery {
                q: "first".into(),
                author: Some("a".into()),
                ..ReviewQuery::default()
            },
        ),
        ("author=&status=", ReviewQuery::default()),
        (
            "q=look",
            ReviewQuery {
                q: "look".into(),
                ..ReviewQuery::default()
            },
        ),
    ] {
        let got = answer(get_reviews(&member, &query(text)));
        assert_eq!(got.status, StatusCode::OK, "{text}");
        assert_eq!(
            got.unstamped(),
            json!(member.reviews(&wanted).unwrap()),
            "{text}"
        );
        assert_eq!(got.tag(), "", "{text}");
        assert_eq!(got.header("cache-control"), "no-store", "{text}");
    }
    let all = answer(get_reviews(&member, &query(""))).unstamped();
    assert_eq!(all["reviews"].as_array().map(Vec::len), Some(1));
    let none = answer(get_reviews(&member, &query("q=nothing+like+it"))).unstamped();
    assert_eq!(none["reviews"], json!([]));
}

/// A page is atm-lib's for the round and the round against, stamped; a review that isn't live is never cached
#[test]
fn a_page_is_the_round_asked_for_stamped_and_never_cached() {
    let dir = TestDir::new();
    let fixture = with_review(&dir);
    let member = fixture.member("p1");
    for (text, round, against) in [
        ("", None, None),
        ("round=1", Some(1), None),
        ("round=", None, None),
        ("round=1&round=9", Some(1), None),
    ] {
        let got = answer(get_review(&member, &r("CR-1"), &query(text), &plain()));
        assert_eq!(got.status, StatusCode::OK, "{text}");
        assert_eq!(
            got.unstamped(),
            json!(member.review(&r("CR-1"), round, against).unwrap()),
            "{text}"
        );
        assert_eq!(got.tag(), "", "{text}");
        assert_eq!(got.header("cache-control"), "no-store", "{text}");
    }
    let page = answer(get_review(&member, &r("CR-1"), &query(""), &plain())).unstamped();
    assert!(page.to_string().contains("a.txt"), "{page}");
}

#[test]
fn a_round_that_isnt_a_rounds_number_is_400() {
    let dir = TestDir::new();
    let member = with_review(&dir).member("p1");
    for text in [
        "round=0",
        "round=-1",
        "round=x",
        "round=1.5",
        "round=99999999999",
        "against=0",
        "against=y",
    ] {
        let refused = answer(get_review(&member, &r("CR-1"), &query(text), &plain()));
        assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{text}");
        assert!(refused.error().contains("a round's number"), "{text}");
    }
}

/// What atm-lib refuses of a page: no such review or round, a round against itself
#[test]
fn a_page_atm_lib_refuses_is_its_status() {
    let dir = TestDir::new();
    let member = with_review(&dir).member("p1");
    for (review, text, status) in [
        ("CR-9", "", StatusCode::NOT_FOUND),
        ("CR-1", "round=2", StatusCode::NOT_FOUND),
        ("CR-1", "round=1&against=1", StatusCode::BAD_REQUEST),
    ] {
        let refused = answer(get_review(&member, &r(review), &query(text), &plain()));
        assert_eq!(refused.status, status, "{review} {text}");
        assert_ne!(refused.error(), "", "{review} {text}");
        assert_eq!(refused.tag(), "", "{review} {text}");
    }
}

/// ATM-628: an unsaved live view's page is the working copy, tagged; asked again with the tag while the working copy is
/// the same, a 304; nothing is stored, and a base that isn't a commit is refused
#[test]
fn an_unsaved_live_view_is_served_tagged_and_stores_nothing() {
    let dir = TestDir::new();
    let fixture = fixture(&dir);
    let member = fixture.member("p1");
    let first = answer(get_unsaved_live(&member, &query(""), &plain()));
    assert_eq!(first.status, StatusCode::OK, "{}", first.json());
    let page = first.unstamped();
    assert_eq!(page["review"]["reference"], "live");
    assert_eq!(page["can"]["comment"]["ok"], true);
    assert_eq!(page["can"]["approve"]["ok"], false);
    let tag = first.tag();
    assert_ne!(tag, "", "tagged");
    let again = answer(get_unsaved_live(&member, &query(""), &having(&tag)));
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    let gone = answer(get_unsaved_live(&member, &query("base=nowhere"), &plain()));
    assert_eq!(gone.status, StatusCode::BAD_REQUEST, "{}", gone.json());
    assert_eq!(
        written(&fixture)["reviews"]["reviews"],
        json!([]),
        "nothing stored"
    );
}

/// ATM-628: an unsaved live view's first comment saves it as CR-1 with that comment, answered with its reference; a
/// refused one saves nothing; only a POST is taken there
#[test]
fn an_unsaved_live_views_first_comment_saves_it() {
    let dir = TestDir::new();
    let fixture = fixture(&dir);
    let empty = send(
        &fixture,
        &Method::POST,
        "/live/comments",
        json!({"path": "a.txt", "lines": [1, 1], "body": " "}),
    );
    assert_eq!(empty.status, StatusCode::BAD_REQUEST, "{}", empty.json());
    assert_eq!(
        written(&fixture)["reviews"]["reviews"],
        json!([]),
        "nothing saved"
    );
    let saved = send(
        &fixture,
        &Method::POST,
        "/live/comments",
        json!({"path": "a.txt", "lines": [1, 1], "body": "Why one?"}),
    );
    assert_eq!(saved.status, StatusCode::CREATED, "{}", saved.json());
    let body = saved.unstamped();
    assert_eq!(
        (&body["review"], &body["comment"]),
        (&json!("CR-1"), &json!("c1"))
    );
    let written = written(&fixture);
    assert_eq!(written["page"]["review"]["status"], "live");
    assert_eq!(written["page"]["review"]["title"], "Live review");
    assert_eq!(
        written["page"]["chains"][0]["comments"][0]["body"],
        "Why one?"
    );
    let unknown = send(
        &fixture,
        &Method::POST,
        "/live/comments",
        json!({"body": "x", "round": 1}),
    );
    assert_eq!(
        unknown.status,
        StatusCode::BAD_REQUEST,
        "a live comment is on no round"
    );
}

/// ATM-607: a live review's page of its working copy now is tagged from what it is made of; asked again with the tag
/// while that is the same, a 304; once a file changes, the page and a new tag
#[test]
fn a_live_pages_poll_gets_a_304_while_its_working_copy_is_the_same() {
    let dir = TestDir::new();
    let repo = repository();
    let fixture = reviewed(&repo).with_state_dir(dir.path());
    let opened = send(
        &fixture,
        &Method::POST,
        "",
        json!({"title": "Live", "start": "live", "change": {"uncommitted": true}}),
    );
    assert_eq!(opened.status, StatusCode::CREATED, "{}", opened.json());
    let live = r(opened.unstamped()["reference"].as_str().unwrap());
    let first = answer(get_review(
        &fixture.member("p1"),
        &live,
        &query(""),
        &plain(),
    ));
    assert_eq!(first.status, StatusCode::OK, "{}", first.json());
    let tag = first.tag();
    assert_ne!(tag, "", "tagged");
    let again = answer(get_review(
        &fixture.member("p1"),
        &live,
        &query(""),
        &having(&tag),
    ));
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(again.tag(), tag);
    assert_eq!(again.body, b"");
    // A file written: another tag, and the page
    let mut changed = repo.clone();
    changed.file("a.txt").data.extend_from_slice(b"three\n");
    // The same project (its task data and reviews), on the changed working copy
    let moved = fixture.clone().with_vcs("p1", changed.handle());
    let after = answer(get_review(
        &moved.member("p1"),
        &live,
        &query(""),
        &having(&tag),
    ));
    assert_eq!(after.status, StatusCode::OK);
    assert_ne!(after.tag(), tag);
}

/// ATM-1123: a live review's baseline set by the user is answered as its header, and its page's tag moves; one that
/// isn't a commit is refused and leaves it, and a review of commits has none to set
#[test]
fn a_live_reviews_baseline_is_set_its_header_answered_and_its_page_tag_moved() {
    let dir = TestDir::new();
    let mut repo = repository();
    let first = repo.commit_on_head("first", "first", &[("a.txt", Some(b"one\n"))]);
    repo.commit_on_head("second", "second", &[("a.txt", Some(b"one\ntwo\n"))]);
    let fixture = reviewed(&repo).with_state_dir(dir.path());
    let opened = send(
        &fixture,
        &Method::POST,
        "",
        json!({"title": "Live", "start": "live", "change": {}}),
    );
    assert_eq!(opened.status, StatusCode::CREATED, "{}", opened.json());
    let live = r(opened.unstamped()["reference"].as_str().unwrap());
    let tag = || {
        answer(get_review(
            &fixture.member("p1"),
            &live,
            &query(""),
            &plain(),
        ))
        .tag()
    };
    let before = tag();
    let set = send(
        &fixture,
        &Method::PUT,
        &format!("/{}/baseline", live.0),
        json!({"baseline": "first"}),
    );
    check(&set, StatusCode::OK);
    assert_eq!(set.unstamped()["baseline"], json!(first.as_str()));
    assert_ne!(tag(), before, "the page's tag moves with its baseline");
    let gone = send(
        &fixture,
        &Method::PUT,
        &format!("/{}/baseline", live.0),
        json!({"baseline": "nowhere"}),
    );
    assert_ne!(gone.status, StatusCode::OK, "{}", gone.json());
    let header = fixture.member("p1").review(&live, None, None).unwrap();
    assert_eq!(json!(header)["review"]["baseline"], json!(first.as_str()));
    let of_commits = send(
        &fixture,
        &Method::POST,
        "",
        json!({"title": "Look", "change": {"uncommitted": true}}),
    );
    let reference = of_commits.unstamped()["reference"]
        .as_str()
        .unwrap()
        .to_owned();
    let refused = send(
        &fixture,
        &Method::PUT,
        &format!("/{reference}/baseline"),
        json!({"baseline": "first"}),
    );
    assert_ne!(refused.status, StatusCode::OK);
    assert!(
        refused.json()["error"]
            .as_str()
            .unwrap()
            .contains("only a live review has one"),
        "{}",
        refused.json()
    );
}

/// ATM-1130: the page places a comment by its line's blame origin; one whose line a later round's commit changed is
/// answered outdated, naming that commit, where it was made kept
#[test]
fn a_comment_whose_line_a_later_round_changed_is_answered_outdated_naming_the_commit() {
    use atm_lib::reviews::{FileStatus, NewReview, NewRound, Patch, RoundKind, Status};
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.txt", Some(b"one\ntwo\n"))]);
    repo.commit_on_head("c1", "c1", &[("a.txt", Some(b"one\nTWO\n"))]);
    repo.commit_on_head("c2", "c2", &[("a.txt", Some(b"one\nzwei\n"))]);
    let dir = TestDir::new();
    let fixture = reviewed(&repo).with_state_dir(dir.path());
    let member = fixture.member("p1");
    // The fake repository's commit named `name`: its name's SHA-1
    let id = |name: &str| atm_common::sha1::sha1_hex(name.as_bytes());
    let range = |base: &str, head: &str| NewRound {
        kind: RoundKind::Range {
            base: id(base),
            head: id(head),
        },
        submodule: None,
        files: vec![atm_common::review::FileChange {
            path: "a.txt".into(),
            status: FileStatus::Modified,
            binary: false,
        }],
        patch: Patch(String::new()),
        by: "claude:a".into(),
        note: None,
    };
    let mut user = member.project_as_user().unwrap();
    let opened = atm_lib::reviews::create(
        &mut user,
        NewReview {
            title: "Upper case".into(),
            summary: String::new(),
            tasks: Vec::new(),
            author: Some("claude:a".into()),
            reviewers: Vec::new(),
            baseline: None,
            status: Status::Waiting,
            first: range("base", "c1"),
        },
    )
    .unwrap();
    let on_two = atm_lib::review_requests::NewComment {
        path: Some("a.txt".into()),
        lines: Some((2, 2)),
        side: atm_lib::reviews::Side::New,
        quote: Some("TWO".into()),
        round: None,
        body: "Why upper case?".into(),
    };
    atm_lib::review_requests::add_comment(&user, &opened.reference, on_two).unwrap();
    let mut store = atm_lib::reviews::store(&user).unwrap();
    atm_lib::reviews::Reviews::new(&mut store)
        .add_round(&opened.reference, &range("c1", "c2"))
        .unwrap();
    let page = answer(get_review(&member, &opened.reference, &query(""), &plain()));
    assert_eq!(page.status, StatusCode::OK, "{}", page.json());
    let chain = &page.unstamped()["chains"][0];
    assert_eq!(chain["outdated_by"], id("c2"));
    assert_eq!(
        (&chain["placed"], &chain["drifted"]),
        (&Value::Null, &json!({"round": 1, "lines": [2, 2]}))
    );
}

/// ATM-1129: each file of the page's view says which of its lines the review's tasks wrote; a file only another task
/// changed is not the review's
#[test]
fn each_file_says_which_of_its_lines_the_reviews_tasks_wrote() {
    use atm_lib::reviews::{NewReview, NewRound, Patch, RoundKind, Status};
    let mut repo = FakeRepository::default();
    repo.commit_on_head(
        "base",
        "base",
        &[("a.txt", Some(b"one\ntwo\n")), ("b.txt", Some(b"x\n"))],
    );
    repo.commit_on_head("c1", "feat(APP-1): one", &[("a.txt", Some(b"one\nTWO\n"))]);
    repo.commit_on_head("c2", "feat(APP-2): two", &[("b.txt", Some(b"y\n"))]);
    let dir = TestDir::new();
    let fixture = reviewed(&repo).with_state_dir(dir.path());
    let member = fixture.member("p1");
    let id = |name: &str| atm_common::sha1::sha1_hex(name.as_bytes());
    let mut user = member.project_as_user().unwrap();
    let opened = atm_lib::reviews::create(
        &mut user,
        NewReview {
            title: "One".into(),
            summary: String::new(),
            tasks: vec![atm_common::TaskHandle::parse("APP-1").unwrap()],
            author: Some("claude:a".into()),
            reviewers: Vec::new(),
            baseline: None,
            status: Status::Waiting,
            first: NewRound {
                kind: RoundKind::Range {
                    base: id("base"),
                    head: id("c2"),
                },
                submodule: None,
                files: Vec::new(),
                patch: Patch(String::new()),
                by: "claude:a".into(),
                note: None,
            },
        },
    )
    .unwrap();
    let page = answer(get_review(&member, &opened.reference, &query(""), &plain()));
    assert_eq!(page.status, StatusCode::OK, "{}", page.json());
    let lines: Vec<(Value, Value)> = page.unstamped()["view"]["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["path"].clone(), f["review_lines"].clone()))
        .collect();
    assert_eq!(
        lines,
        [
            (
                json!("a.txt"),
                json!({"in_review": true, "added": [2], "deleted": [2]})
            ),
            (
                json!("b.txt"),
                json!({"in_review": false, "added": [], "deleted": []})
            ),
        ]
    );
}

/// ATM-612: the user's drafts, read as the user, never cached: none, then each one made, changed, thrown away
#[test]
fn the_drafts_are_the_users_each_made_changed_and_thrown_away() {
    let dir = TestDir::new();
    let fixture = with_review(&dir);
    let drafts = || answer(get_drafts(&fixture.member("p1"), &r("CR-1")));
    let none = drafts();
    assert_eq!(none.status, StatusCode::OK);
    assert_eq!(none.unstamped(), json!({"review": "CR-1", "drafts": []}));
    assert_eq!(none.header("cache-control"), "no-store");
    let made = send(
        &fixture,
        &Method::POST,
        "/CR-1/drafts",
        json!({"path": "a.txt", "lines": [1, 2], "body": "Why?"}),
    );
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.json());
    let draft = made.unstamped();
    assert_eq!(draft["body"], "Why?");
    assert_eq!(draft["path"], "a.txt");
    let id = draft["id"].as_str().unwrap().to_owned();
    assert_eq!(drafts().unstamped()["drafts"], json!([draft]));
    let changed = send(
        &fixture,
        &Method::PATCH,
        &format!("/CR-1/drafts/{id}"),
        json!({"body": "Why not?"}),
    );
    assert_eq!(changed.status, StatusCode::OK);
    assert_eq!(changed.unstamped()["body"], "Why not?");
    assert_eq!(drafts().unstamped()["drafts"][0]["body"], "Why not?");
    // Thrown away only with an empty body
    for body in [json!({"id": "d2"}), json!([]), Value::Null, json!("d1")] {
        let refused = send(
            &fixture,
            &Method::DELETE,
            &format!("/CR-1/drafts/{id}"),
            body.clone(),
        );
        assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(
            drafts().unstamped()["drafts"].as_array().map(Vec::len),
            Some(1)
        );
    }
    let removed = send(
        &fixture,
        &Method::DELETE,
        &format!("/CR-1/drafts/{id}"),
        json!({}),
    );
    assert_eq!(removed.status, StatusCode::OK);
    assert_eq!(
        removed.unstamped(),
        json!({"review": "CR-1", "draft": id, "removed": true})
    );
    assert_eq!(drafts().unstamped()["drafts"], json!([]));
}

/// A change's answer: `status`, never kept, untagged.
fn check(got: &Answer, status: StatusCode) {
    assert_eq!(got.status, status, "{}", got.json());
    assert_eq!(got.header("cache-control"), "no-store");
    assert_eq!(got.tag(), "");
}

/// Review `cr`'s status, as atm-lib lists it now.
fn listed_status(fixture: &MemoryRuntime, cr: &str) -> Option<Value> {
    let listed = json!(
        fixture
            .member("p1")
            .reviews(&ReviewQuery::default())
            .unwrap()
    );
    listed["reviews"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["review"]["reference"] == cr)
        .map(|e| e["review"]["status"].clone())
}

/// Each change to a review's tasks and comments, as the user: what it wrote, and its answer (201 with what it made,
/// 200 with what it changed)
#[test]
fn each_change_writes_as_the_user_and_answers_what_it_made_or_changed() {
    let dir = TestDir::new();
    let fixture = with_review(&dir);
    let reviews = || {
        json!(
            fixture
                .member("p1")
                .reviews(&ReviewQuery::default())
                .unwrap()
        )
    };
    let page = || json!(fixture.member("p1").review(&r("CR-1"), None, None).unwrap()).to_string();

    let tasks = send(
        &fixture,
        &Method::PUT,
        "/CR-1/tasks",
        json!({"tasks": ["APP-1", "APP-2"]}),
    );
    check(&tasks, StatusCode::OK);
    assert_eq!(
        tasks.unstamped()["tasks"],
        json!(["APP-1", "APP-2"]),
        "{}",
        tasks.json()
    );
    assert_eq!(
        reviews()["reviews"][0]["review"]["tasks"],
        json!(["APP-1", "APP-2"])
    );

    let comment = send(
        &fixture,
        &Method::POST,
        "/CR-1/comments",
        json!({"path": "a.txt", "lines": [1, 2], "body": "Why?"}),
    );
    check(&comment, StatusCode::CREATED);
    let made = comment.unstamped();
    assert_eq!(made["review"], "CR-1");
    let id = made["comment"].as_str().unwrap().to_owned();
    assert!(page().contains("Why?"));
    // Each answer carries what the change left the page showing (ATM-982): the chain it is in, its header and what the
    // reader may do, for the page to apply without reading the review again
    let top = |answer: &Value| answer["change"]["chain"]["comments"][0].clone();
    let without_change = |mut answer: Value| {
        answer.as_object_mut().unwrap().remove("change");
        answer
    };
    assert_eq!(top(&made)["id"], json!(id));
    assert_eq!(made["change"]["review"]["reference"], "CR-1");
    assert!(made["change"]["can"].is_object());

    let edited = send(
        &fixture,
        &Method::PATCH,
        &format!("/CR-1/comments/{id}"),
        json!({"body": "Why, though?"}),
    );
    check(&edited, StatusCode::OK);
    assert_eq!(top(&edited.unstamped())["body"], "Why, though?");
    assert_eq!(
        without_change(edited.unstamped()),
        json!({"review": "CR-1", "comment": id})
    );
    assert!(page().contains("Why, though?"));

    let reply = send(
        &fixture,
        &Method::POST,
        &format!("/CR-1/comments/{id}/replies"),
        json!({"body": "Because."}),
    );
    check(&reply, StatusCode::CREATED);
    assert_eq!(reply.unstamped()["reply_to"], id.as_str());
    assert_eq!(top(&reply.unstamped())["replies"][0]["body"], "Because.");
    assert!(page().contains("Because."));

    for body in [json!({"body": "Where are we?"}), json!({})] {
        let poke = send(&fixture, &Method::POST, "/CR-1/pokes", body.clone());
        check(&poke, StatusCode::CREATED);
        assert_eq!(poke.unstamped()["review"], "CR-1", "{body}");
        assert!(poke.unstamped()["poke"].is_string(), "{body}");
    }
    assert!(page().contains("Where are we?"));

    let resolved = send(
        &fixture,
        &Method::PATCH,
        &format!("/CR-1/comments/{id}"),
        json!({"resolved": true}),
    );
    check(&resolved, StatusCode::OK);
    assert_eq!(top(&resolved.unstamped())["resolved"], true);
    assert_eq!(
        without_change(resolved.unstamped()),
        json!({"review": "CR-1", "comment": id})
    );
    assert!(!page().contains(r#""resolved":false"#), "{}", page());
}

/// A decision, and closing: their answers, and the status they leave
#[test]
fn a_decision_and_closing_answer_the_status_they_leave() {
    let dir = TestDir::new();
    let fixture = with_review(&dir);
    // The author decides their own review only overriding who decides
    let decided = send(
        &fixture,
        &Method::POST,
        "/CR-1/decisions",
        json!({"decision": "approve", "override_rules": {"reason": "On a call."}}),
    );
    check(&decided, StatusCode::CREATED);
    assert_eq!(decided.unstamped()["status"], "approved");
    assert_eq!(listed_status(&fixture, "CR-1"), Some(json!("approved")));

    // An approved review has ended: another is closed
    let opened = send(
        &fixture,
        &Method::POST,
        "",
        json!({"title": "Another", "change": {"uncommitted": true}}),
    );
    check(&opened, StatusCode::CREATED);
    assert_eq!(opened.unstamped()["reference"], "CR-2");
    let closed = send(
        &fixture,
        &Method::PATCH,
        "/CR-2",
        json!({"status": "closed", "reason": "Not needed."}),
    );
    check(&closed, StatusCode::OK);
    assert_eq!(closed.unstamped()["status"], "closed");
    assert_eq!(listed_status(&fixture, "CR-1"), Some(json!("approved")));
    assert_eq!(listed_status(&fixture, "CR-2"), Some(json!("closed")));

    // Reopened, with why (ATM-1111): it waits again
    let reopened = send(
        &fixture,
        &Method::POST,
        "/CR-2/reopenings",
        json!({"reason": "Needed after all."}),
    );
    check(&reopened, StatusCode::CREATED);
    assert_eq!(reopened.unstamped()["status"], "waiting");
    assert_eq!(listed_status(&fixture, "CR-2"), Some(json!("waiting")));
}

/// What atm-lib refuses (the rules, a malformed text, no such review or comment, nothing to review): its status and
/// message, and nothing written
#[test]
fn a_change_atm_lib_refuses_is_its_status_and_writes_nothing() {
    let dir = TestDir::new();
    let fixture = with_review(&dir);
    let before = written(&fixture);
    for (method, resource, body, status) in refused_closings().into_iter().chain(refused_changes())
    {
        let got = send(&fixture, &method, resource, body.clone());
        assert_eq!(
            got.status,
            status,
            "{method} {resource} {body}: {}",
            got.json()
        );
        assert_ne!(got.error(), "", "{method} {resource} {body}");
        assert_eq!(written(&fixture), before, "{method} {resource} {body}");
    }
}

/// The closings atm-lib refuses on [`with_review`]'s project, each with the status it maps to
fn refused_closings() -> [(Method, &'static str, Value, StatusCode); 4] {
    [
        (
            Method::PATCH,
            "/CR-1",
            json!({"status": "closed", "reason": " "}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::PATCH,
            "/CR-1",
            json!({"status": "approved", "reason": "x"}),
            StatusCode::BAD_REQUEST,
        ),
        // Skip task (ATM-1111): a review of files has no task in review to skip; rejected or skipped, not both
        (
            Method::PATCH,
            "/CR-1",
            json!({"status": "closed", "reason": "x", "skip_tasks": true}),
            StatusCode::FORBIDDEN,
        ),
        (
            Method::PATCH,
            "/CR-1",
            json!({"status": "closed", "reason": "x", "skip_tasks": true, "reject_tasks": true}),
            StatusCode::BAD_REQUEST,
        ),
    ]
}

/// The other changes atm-lib refuses on [`with_review`]'s project, each with the status it maps to
fn refused_changes() -> [(Method, &'static str, Value, StatusCode); 14] {
    [
        (
            Method::POST,
            "",
            json!({"title": "x", "change": {}}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::POST,
            "",
            json!({"title": "x", "change": {"range": "nope..HEAD"}}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::POST,
            "",
            json!({"title": " ", "change": {"uncommitted": true}}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::POST,
            "/CR-1/decisions",
            json!({"decision": "approve"}),
            StatusCode::FORBIDDEN,
        ),
        (
            Method::POST,
            "/CR-9/comments",
            json!({"body": "x"}),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::POST,
            "/CR-1/comments",
            json!({"body": " "}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::PATCH,
            "/CR-1/comments/c9",
            json!({"body": "y"}),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::POST,
            "/CR-1/comments/c9/replies",
            json!({"body": "z"}),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::PATCH,
            "/CR-1/drafts/d9",
            json!({"body": "y"}),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::DELETE,
            "/CR-1/drafts/d9",
            json!({}),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::PUT,
            "/CR-9/tasks",
            json!({"tasks": []}),
            StatusCode::NOT_FOUND,
        ),
        // Waiting: nothing to reopen (the review table's "not now", as every route answers it); no reason; no such
        // review
        (
            Method::POST,
            "/CR-1/reopenings",
            json!({"reason": "Again."}),
            StatusCode::INTERNAL_SERVER_ERROR,
        ),
        (
            Method::POST,
            "/CR-1/reopenings",
            json!({"reason": " "}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::POST,
            "/CR-9/reopenings",
            json!({"reason": "Again."}),
            StatusCode::NOT_FOUND,
        ),
    ]
}

/// A body that isn't its route's request (a field it doesn't take, one missing, a wrong type, not an object) is 400,
/// and writes nothing
#[test]
fn a_body_that_isnt_the_routes_request_is_400_and_writes_nothing() {
    let dir = TestDir::new();
    let fixture = with_review(&dir);
    let before = written(&fixture);
    for (method, resource, body) in [
        (Method::POST, "", json!({"change": {"uncommitted": true}})),
        // Files as they are are no longer reviewed (CR-471)
        (
            Method::POST,
            "",
            json!({"title": "x", "change": {"files": ["a.txt"]}}),
        ),
        (
            Method::POST,
            "",
            json!({"title": "x", "author": "claude:x"}),
        ),
        (Method::POST, "", json!({"title": "x", "start": "later"})),
        (Method::POST, "", json!("a text")),
        (Method::POST, "", Value::Null),
        (
            Method::PATCH,
            "/CR-1",
            json!({"status": "shut", "reason": "x"}),
        ),
        (Method::PATCH, "/CR-1", json!({"status": "closed"})),
        (Method::PUT, "/CR-1/tasks", json!({"tasks": "T-1"})),
        (Method::PUT, "/CR-1/tasks", json!([])),
        (Method::PUT, "/CR-1/baseline", json!({"baseline": 1})),
        (
            Method::POST,
            "/CR-1/decisions",
            json!({"decision": "merge"}),
        ),
        (
            Method::POST,
            "/CR-1/decisions",
            json!({"decision": "approve", "override_rules": {}}),
        ),
        (
            Method::POST,
            "/CR-1/comments",
            json!({"path": "a", "lines": [1]}),
        ),
        (
            Method::POST,
            "/CR-1/comments",
            json!({"body": "x", "lines": "1-2"}),
        ),
        (
            Method::PATCH,
            "/CR-1/comments/c1",
            json!({"resolved": "yes"}),
        ),
        (
            Method::PATCH,
            "/CR-1/comments/c1",
            json!({"body": "x", "author": "y"}),
        ),
        (Method::POST, "/CR-1/comments/c1/replies", json!({})),
        (
            Method::POST,
            "/CR-1/comments/c1/replies",
            json!({"body": "x", "author": "claude:x"}),
        ),
        (Method::POST, "/CR-1/pokes", json!({"body": 3})),
        (Method::POST, "/CR-1/reopenings", json!({})),
        (
            Method::POST,
            "/CR-1/reopenings",
            json!({"reason": "x", "by": "claude:x"}),
        ),
        (Method::POST, "/CR-1/drafts", json!({"path": "a"})),
        (
            Method::POST,
            "/CR-1/drafts",
            json!({"body": "x", "author": "claude:x"}),
        ),
        (Method::PATCH, "/CR-1/drafts/d1", json!({})),
        (
            Method::PATCH,
            "/CR-1/drafts/d1",
            json!({"body": "x", "path": "b"}),
        ),
    ] {
        let got = send(&fixture, &method, resource, body.clone());
        assert_eq!(
            got.status,
            StatusCode::BAD_REQUEST,
            "{method} {resource} {body}"
        );
        assert!(
            got.error().starts_with("not this request"),
            "{method} {resource} {body}: {}",
            got.json()
        );
        assert_eq!(written(&fixture), before, "{method} {resource} {body}");
    }
}

/// A resource no route has is 404, one the method isn't for 405: nothing written
#[test]
fn a_method_or_resource_no_route_has_is_405_or_404() {
    let dir = TestDir::new();
    let fixture = with_review(&dir);
    let before = written(&fixture);
    for (method, resource) in [
        (Method::GET, ""),
        (Method::PUT, ""),
        (Method::PATCH, ""),
        (Method::DELETE, "/CR-1"),
        (Method::POST, "/CR-1"),
        (Method::PUT, "/CR-1"),
        (Method::POST, "/CR-1/tasks"),
        (Method::PATCH, "/CR-1/tasks"),
        (Method::PUT, "/CR-1/decisions"),
        (Method::PATCH, "/CR-1/decisions"),
        (Method::PUT, "/CR-1/comments"),
        (Method::PATCH, "/CR-1/comments"),
        (Method::POST, "/CR-1/comments/c1"),
        (Method::PUT, "/CR-1/comments/c1"),
        (Method::PATCH, "/CR-1/comments/c1/replies"),
        (Method::DELETE, "/CR-1/comments/c1"),
        (Method::GET, "/CR-1/pokes"),
        (Method::PATCH, "/CR-1/reopenings"),
        (Method::PUT, "/CR-1/drafts"),
        (Method::DELETE, "/CR-1/drafts"),
        (Method::POST, "/CR-1/drafts/d1"),
        (Method::PUT, "/CR-1/drafts/d1"),
    ] {
        let got = send(&fixture, &method, resource, json!({}));
        assert_eq!(
            got.status,
            StatusCode::METHOD_NOT_ALLOWED,
            "{method} {resource}"
        );
        assert_eq!(got.json(), json!({"error": "not with this method"}));
    }
    for (method, resource) in [
        (Method::POST, "/CR-1/votes"),
        (Method::POST, "/CR-1/comments/c1/replies/r1"),
        (Method::POST, "/CR-1/tasks/T-1"),
        (Method::POST, "//comments"),
        (Method::POST, "/"),
        (Method::POST, "/CR-1/"),
    ] {
        let got = send(&fixture, &method, resource, json!({}));
        assert_eq!(got.status, StatusCode::NOT_FOUND, "{method} {resource}");
        assert_eq!(got.json(), json!({"error": "not found"}));
    }
    assert_eq!(written(&fixture), before);
}

#[test]
fn a_path_outside_a_projects_reviews_is_not_found() {
    let dir = TestDir::new();
    let fixture = fixture(&dir);
    for path in [
        "/elsewhere",
        "/api/v2/workspaces",
        "/api/v2/workspaces/default/projects/p1",
        "/api/v2/workspaces/default/projects/p1/tasks",
        "/api/v2/workspaces/default/p1/reviews",
    ] {
        let got = answer(serve_review_change(
            &Projects::of(fixture.workspaces()),
            &Method::POST,
            path,
            &super::super::tests::body(json!({"title": "x", "change": {"uncommitted": true}})),
        ));
        assert_eq!(got.status, StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(written(&fixture)["reviews"]["reviews"], json!([]));
}

/// An unknown workspace or project, or a project without version control: refused, nothing written
#[test]
fn an_unknown_workspace_or_project_or_one_outside_git_is_refused() {
    let dir = TestDir::new();
    let fixture = fixture(&dir).listing(
        "default",
        "plain",
        project_with(&json!([]), &json!({"project": "Plain", "key": "PL"})),
    );
    let open = |path: &str| {
        answer(serve_review_change(
            &Projects::of(fixture.workspaces()),
            &Method::POST,
            path,
            &super::super::tests::body(json!({"title": "x", "change": {"uncommitted": true}})),
        ))
    };
    let unknown = open("/api/v2/workspaces/nope/projects/p1/reviews");
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert_eq!(unknown.error(), "unknown workspace");
    let unknown = open("/api/v2/workspaces/default/projects/nope/reviews");
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert_ne!(unknown.error(), "");
    let outside = open("/api/v2/workspaces/default/projects/plain/reviews");
    assert_eq!(outside.status, StatusCode::FORBIDDEN);
    assert_eq!(
        outside.error(),
        "reviews are of changes in git: this project isn't in a git repository"
    );
    assert_eq!(written(&fixture)["reviews"]["reviews"], json!([]));
}

/// A query atm-lib refuses (a status no review has) is its status
#[test]
fn a_review_query_atm_lib_refuses_is_its_error() {
    let member =
        MemoryRuntime::of(project_with(&json!([]), &json!({"project": "App"}))).member("p1");
    let got = answer(get_reviews(&member, &query("status=nonsense")));
    assert_eq!(got.status, StatusCode::BAD_REQUEST);
    assert_ne!(got.error(), "");
}
