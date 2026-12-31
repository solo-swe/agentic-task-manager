use std::sync::{Arc, Mutex};

use atm_lib::{FakeRepository, ReviewMemoryStore};

use atm_lib::runtime::MemoryRuntime;

use super::super::test_support::{Answer, answer, having, plain, project_with, query};
use super::*;
use atm_common::test_dir::TestDir;
use serde_json::{Value, json};

const REVIEWS: &str = "/api/v2/workspaces/default/projects/p1/reviews";

fn repository() -> FakeRepository {
    FakeRepository::with_files(&[("a.txt", "one\ntwo\n"), ("docs/plan.md", "# Plan\n")])
}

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

fn fixture(dir: &TestDir) -> MemoryRuntime {
    reviewed(&repository()).with_state_dir(dir.path())
}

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
fn a_reviews_changes_are_its_version_once_other_than_since_and_nothing_when_the_wait_ends() {
    let dir = TestDir::new();
    let member = with_review(&dir).member("p1");
    let changes = |text: &str| answer(wait_for_review_change(&member, &r("CR-1"), &query(text)));
    let now = changes("");
    assert_eq!(now.status, StatusCode::OK);
    assert_eq!(now.json()["review"], "CR-1");
    let version = now.json()["version"].as_str().unwrap().to_owned();
    let page = answer(get_review(&member, &r("CR-1"), &query(""), &plain())).unstamped();
    assert_eq!(
        page["version"],
        version.as_str(),
        "the version its page shows"
    );
    let same = changes(&format!("since={version}"));
    assert_eq!(same.status, StatusCode::NO_CONTENT);
    assert_eq!(same.body, b"");
    let other = changes("since=0000000000000000");
    assert_eq!(other.status, StatusCode::OK);
    assert_eq!(other.json()["version"], version.as_str());
    for bad in ["since=x", "since=123", "since=00000000000000000"] {
        let refused = changes(bad);
        assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{bad}");
        assert!(refused.error().contains("a review's version"), "{bad}");
    }
    let unknown = answer(wait_for_review_change(&member, &r("CR-9"), &query("")));
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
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

#[test]
fn a_reviews_files_are_atm_libs_for_the_paths_asked_untagged() {
    let dir = TestDir::new();
    let member = with_review(&dir).member("p1");
    let got = answer(get_review_files(
        &member,
        &r("CR-1"),
        &query("path=a.txt&path=b.txt"),
    ));
    assert_eq!(got.status, StatusCode::OK);
    assert_eq!(got.tag(), "");
    let paths = vec!["a.txt".to_owned(), "b.txt".to_owned()];
    assert_eq!(
        got.json(),
        json!(
            member
                .review_files(&r("CR-1"), (None, None), &paths)
                .unwrap()
        )
    );
    assert_eq!(got.json()["files"][0]["path"], "a.txt");
    assert!(got.json()["files"][0]["patch"].is_string());
    for (review, text, status) in [
        ("CR-1", "", StatusCode::BAD_REQUEST),
        ("CR-1", "path=a.txt&round=x", StatusCode::BAD_REQUEST),
        ("CR-1", "path=a.txt&round=2", StatusCode::NOT_FOUND),
        ("CR-9", "path=a.txt", StatusCode::NOT_FOUND),
    ] {
        let refused = answer(get_review_files(&member, &r(review), &query(text)));
        assert_eq!(refused.status, status, "{review} {text}");
        assert_ne!(refused.error(), "", "{review} {text}");
    }
}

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

#[test]
fn an_unsaved_live_view_takes_no_comment_of_its_own() {
    let dir = TestDir::new();
    let fixture = fixture(&dir);
    let refused = send(
        &fixture,
        &Method::POST,
        "/live/comments",
        json!({"path": "a.txt", "lines": [1, 1], "body": "Why one?"}),
    );
    assert!(
        refused.status.is_client_error(),
        "{} {}",
        refused.status,
        refused.json()
    );
    assert_eq!(
        written(&fixture)["reviews"]["reviews"],
        json!([]),
        "nothing saved"
    );
    let opened = send(
        &fixture,
        &Method::POST,
        "",
        json!({"title": "Live review", "start": "live", "change": {}}),
    );
    assert_eq!(opened.status, StatusCode::CREATED, "{}", opened.json());
    let saved = send(
        &fixture,
        &Method::POST,
        "/CR-1/comments",
        json!({"path": "a.txt", "lines": [1, 1], "body": "Why one?"}),
    );
    assert_eq!(saved.status, StatusCode::CREATED, "{}", saved.json());
    let written = written(&fixture);
    assert_eq!(written["page"]["review"]["status"], "live");
    assert_eq!(
        written["page"]["chains"][0]["comments"][0]["body"],
        "Why one?"
    );
}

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
    let mut changed = repo.clone();
    changed.file("a.txt").data.extend_from_slice(b"three\n");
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

fn fake_commit(name: &str) -> atm_common::ObjectId {
    atm_common::ObjectId::parse(&atm_common::sha1::sha1_hex(name.as_bytes())).unwrap()
}

fn agents_round_at(head: &str) -> atm_lib::reviews::Increment {
    atm_lib::reviews::Increment {
        version: Box::new(atm_lib::reviews::CommitCodeVersion {
            commit: atm_lib::reviews::CommitId::new(fake_commit(head)),
        }),
        submodule: None,
        note: atm_lib::reviews::Markdown::new(""),
        by: "claude:a".into(),
    }
}

fn agents_review_from(title: &str, tasks: &[&str], base: &str) -> atm_lib::reviews::CodeReview {
    use atm_lib::reviews;
    let data = reviews::review_data(
        title,
        "",
        reviews::Status::Waiting,
        Some("claude:a".into()),
        Vec::new(),
    );
    let tasks = tasks
        .iter()
        .map(|t| atm_common::TaskHandle::parse(t).unwrap())
        .collect();
    reviews::new_code_review(data, tasks, reviews::baseline_at(Some(&fake_commit(base))))
}

#[test]
fn a_comment_whose_line_a_later_round_changed_is_answered_on_the_line_in_its_place_outdated_naming_the_commit()
 {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.txt", Some(b"one\ntwo\n"))]);
    repo.commit_on_head("c1", "c1", &[("a.txt", Some(b"one\nTWO\n"))]);
    repo.commit_on_head("c2", "c2", &[("a.txt", Some(b"one\nzwei\n"))]);
    let dir = TestDir::new();
    let fixture = reviewed(&repo).with_state_dir(dir.path());
    let member = fixture.member("p1");
    let mut user = member.project_as_user().unwrap();
    let review = agents_review_from("Upper case", &[], "base");
    let opened = atm_lib::reviews::create(&mut user, review, &agents_round_at("c1")).unwrap();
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
        .add_round(&opened.reference, &agents_round_at("c2"))
        .unwrap();
    let page = answer(get_review(&member, &opened.reference, &query(""), &plain()));
    assert_eq!(page.status, StatusCode::OK, "{}", page.json());
    let chain = &page.unstamped()["chains"][0];
    assert_eq!(chain["outdated_by"], fake_commit("c2").as_str());
    assert_eq!(
        (&chain["placed"], &chain["drifted"]),
        (&json!([2, 2]), &json!({"round": 1, "lines": [2, 2]}))
    );
}

#[test]
fn each_file_says_which_of_its_lines_the_reviews_tasks_wrote() {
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
    let mut user = member.project_as_user().unwrap();
    let review = agents_review_from("One", &["APP-1"], "base");
    let opened = atm_lib::reviews::create(&mut user, review, &agents_round_at("c2")).unwrap();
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
                json!({"in_review": true, "added": [2], "deleted": [2], "others": "nobody"})
            ),
            (
                json!("b.txt"),
                json!({"in_review": false, "added": [], "deleted": [], "others": "other_tasks"})
            ),
        ]
    );
}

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

fn check(got: &Answer, status: StatusCode) {
    assert_eq!(got.status, status, "{}", got.json());
    assert_eq!(got.header("cache-control"), "no-store");
    assert_eq!(got.tag(), "");
}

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

fn its_change_is_its_page(fixture: &MemoryRuntime, answer: &Answer) {
    let answer = answer.unstamped();
    let change = &answer["change"];
    let cr = answer["reference"].as_str().expect("a review's header");
    let page = json!(fixture.member("p1").review(&r(cr), None, None).unwrap());
    assert_eq!(change["review"], page["review"], "{answer}");
    assert_eq!(change["can"], page["can"], "{answer}");
    assert_eq!(change["needs_you"], page["needs_you"], "{answer}");
    assert_eq!(change["review"]["status"], answer["status"], "{answer}");
    assert!(change.get("chain").is_none_or(Value::is_null), "{answer}");
}

#[test]
fn a_decision_and_closing_answer_the_status_they_leave_and_the_review_as_its_page_shows_it_now() {
    let dir = TestDir::new();
    let fixture = with_review(&dir);
    let tasks = send(
        &fixture,
        &Method::PUT,
        "/CR-1/tasks",
        json!({"tasks": ["APP-1"]}),
    );
    its_change_is_its_page(&fixture, &tasks);
    let poke = send(&fixture, &Method::POST, "/CR-1/pokes", json!({}));
    assert_eq!(poke.unstamped()["change"]["review"]["reference"], "CR-1");
    assert!(poke.unstamped()["change"]["can"].is_object());
    let decided = send(
        &fixture,
        &Method::POST,
        "/CR-1/decisions",
        json!({"decision": "approve", "override_rules": {"reason": "On a call."}}),
    );
    check(&decided, StatusCode::CREATED);
    assert_eq!(decided.unstamped()["status"], "approved");
    assert_eq!(listed_status(&fixture, "CR-1"), Some(json!("approved")));
    its_change_is_its_page(&fixture, &decided);

    let opened = send(
        &fixture,
        &Method::POST,
        "",
        json!({"title": "Another", "change": {"uncommitted": true}}),
    );
    check(&opened, StatusCode::CREATED);
    assert_eq!(opened.unstamped()["reference"], "CR-2");
    its_change_is_its_page(&fixture, &opened);
    let closed = send(
        &fixture,
        &Method::PATCH,
        "/CR-2",
        json!({"status": "closed", "reason": "Not needed."}),
    );
    check(&closed, StatusCode::OK);
    assert_eq!(closed.unstamped()["status"], "closed");
    its_change_is_its_page(&fixture, &closed);
    assert_eq!(listed_status(&fixture, "CR-1"), Some(json!("approved")));
    assert_eq!(listed_status(&fixture, "CR-2"), Some(json!("closed")));

    let reopened = send(
        &fixture,
        &Method::POST,
        "/CR-2/reopenings",
        json!({"reason": "Needed after all."}),
    );
    check(&reopened, StatusCode::CREATED);
    assert_eq!(reopened.unstamped()["status"], "waiting");
    its_change_is_its_page(&fixture, &reopened);
    assert_eq!(listed_status(&fixture, "CR-2"), Some(json!("waiting")));
}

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

#[test]
fn a_body_that_isnt_the_routes_request_is_400_and_writes_nothing() {
    let dir = TestDir::new();
    let fixture = with_review(&dir);
    let before = written(&fixture);
    for (method, resource, body) in [
        (Method::POST, "", json!({"change": {"uncommitted": true}})),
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

#[test]
fn a_review_query_atm_lib_refuses_is_its_error() {
    let member =
        MemoryRuntime::of(project_with(&json!([]), &json!({"project": "App"}))).member("p1");
    let got = answer(get_reviews(&member, &query("status=nonsense")));
    assert_eq!(got.status, StatusCode::BAD_REQUEST);
    assert_ne!(got.error(), "");
}
