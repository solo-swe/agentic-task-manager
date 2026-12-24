//! What the routes share (the `ETag`, the stamp, a 304, an error's status) and the dispatch by path, on fixtures: each
//! path answers what its read answers for the project or workspace it names, v2's in any workspace and v1's in
//! `default`; anything else is 404.

use atm_lib::runtime::MemoryRuntime;
use atm_lib::{FakeRepository, MemoryStore};

use super::test_support::{
    Answer, answer, having, plain, project_named, project_with, query, refusals, workspace_named,
};
use super::*;
use serde_json::{Value, json};

#[test]
fn an_etag_is_a_quoted_hash_that_changes_with_what_it_depends_on() {
    let tag = etag(&json!(["claims", 1]));
    assert_eq!(tag.len(), 18);
    assert!(tag.starts_with('"') && tag.ends_with('"'));
    assert!(tag[1..17].bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(tag, etag(&json!(["claims", 1])), "the same for the same");
    for other in [
        json!(["claims", 2]),
        json!(["claims"]),
        json!(["tasks", 1]),
        Value::Null,
    ] {
        assert_ne!(tag, etag(&other), "{other}");
    }
}

#[test]
fn a_json_answer_starts_with_when_it_was_made_then_the_body_in_its_order() {
    let body = serde_json::to_value(stamped(
        json!({"tasks": [], "meta": {}, "a": 1}),
        atm_common::Instant::from_unix_seconds(1_777_622_400),
    ))
    .unwrap();
    let keys: Vec<&str> = body
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, ["generated_at", "tasks", "meta", "a"]);
    assert_eq!(body["generated_at"], json!("2026-05-01T08:00:00Z"));
}

/// A request's body as the page sends it
pub(super) fn body(value: impl serde::Serialize) -> RequestBody {
    RequestBody::parse(serde_json::to_vec(&value).expect("JSON")).expect("JSON")
}

#[test]
fn a_body_is_json_read_as_its_request_and_an_object_request_only_from_an_object() {
    #[derive(Debug, PartialEq, serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct NameRequest {
        name: String,
    }
    for not_json in ["", "{", "{\"a\": 1} x", "nope"] {
        assert!(
            RequestBody::parse(not_json.as_bytes().to_vec()).is_none(),
            "{not_json}"
        );
    }
    let named = body(json!({"name": "x"}));
    assert_eq!(
        named.object_request::<NameRequest>().unwrap(),
        NameRequest { name: "x".into() }
    );
    // A list would fill the fields in order: read as a request, refused as an object request
    let listed = body(json!(["x"]));
    assert_eq!(listed.request::<NameRequest>().unwrap().name, "x");
    assert_eq!(
        listed
            .object_request::<NameRequest>()
            .unwrap_err()
            .to_string(),
        "not this request: the body is an object"
    );
    let unknown = body(json!({"name": "x", "other": 1}))
        .object_request::<NameRequest>()
        .unwrap_err();
    assert!(
        unknown
            .to_string()
            .starts_with("not this request: unknown field `other`"),
        "{unknown}"
    );
    // An object of any fields, counted
    for (value, fields) in [(json!({}), 0), (json!({"a": [1], "b": {"c": null}}), 2)] {
        assert_eq!(body(value).request::<JsonObject>().unwrap().fields, fields);
    }
    assert!(body(json!([])).request::<JsonObject>().is_err());
}

#[test]
fn a_request_is_unchanged_only_with_the_same_strong_tag() {
    assert!(unchanged(&having("\"a\""), "\"a\""));
    for (has, why) in [
        (having("\"b\""), "another version"),
        (having("W/\"a\""), "a weak tag"),
        (having("\"a\", \"b\""), "a list of tags"),
        (having("a"), "unquoted"),
        (plain(), "none"),
    ] {
        assert!(!unchanged(&has, "\"a\""), "{why}");
    }
}

#[test]
fn a_304_has_its_tag_and_the_headers_asked_for_and_no_body() {
    for headers in [&[][..], &IMAGE_HEADERS[..]] {
        let answer = answer(not_modified("\"a\"", headers));
        assert_eq!(answer.status, StatusCode::NOT_MODIFIED);
        assert_eq!(answer.tag(), "\"a\"");
        assert_eq!(answer.body, b"");
        assert_eq!(answer.header("content-type"), "");
        let cache = if headers.is_empty() {
            "no-store"
        } else {
            "no-cache"
        };
        assert_eq!(answer.header("cache-control"), cache);
    }
}

#[test]
fn a_json_answer_is_200_json_with_its_tag_if_any() {
    let tagged = answer(ok_json(&json!({"a": 1}), Some("\"t\"")));
    assert_eq!(tagged.status, StatusCode::OK);
    assert_eq!(tagged.header("content-type"), "application/json");
    assert_eq!(tagged.tag(), "\"t\"");
    assert_eq!(tagged.json(), json!({"a": 1}));
    let untagged = answer(ok_json(&json!({"a": 1}), None));
    assert_eq!(untagged.tag(), "");
    assert_eq!(untagged.header("cache-control"), "no-store");
}

#[test]
fn each_refusal_of_atm_lib_is_its_http_status_with_its_message() {
    for (error, status) in refusals() {
        let answer = answer(error_response(&error));
        assert_eq!(answer.status, status, "{error}");
        assert_eq!(answer.json(), json!({"error": error.to_string()}));
    }
}

/// ATM-664: what the audit found reaching the dashboard as 500, as atm builds it: a note too long is the request's
/// fault (400), an unknown task none (404), a task another agent holds a conflict (409), each with the CLI's exit code
/// beside it
#[test]
fn a_usage_error_is_400_an_unknown_task_404_and_a_claim_held_by_another_409() {
    let too_long = atm_common::task::NoteText::try_from("x".repeat(atm_common::task::MAX_NOTE + 1))
        .unwrap_err();
    let record = serde_json::from_value::<atm_common::ProjectRecord>(
        json!({"meta": {}, "tasks": [{"id": "T-1"}]}),
    )
    .unwrap();
    let unknown = atm_common::keys::resolve::<atm_common::Task>(&record, &[], "T-9").unwrap_err();
    let held =
        atm_common::Error::Conflict("can't done T-1: it is claimed by claude:B until …".into());
    for (error, status, code) in [
        (too_long, StatusCode::BAD_REQUEST, 2),
        (unknown, StatusCode::NOT_FOUND, 1),
        (held, StatusCode::CONFLICT, 4),
    ] {
        assert_eq!(answer(error_response(&error)).status, status, "{error}");
        assert_eq!(error.code(), code, "{error}");
    }
}

/// The task data of a project with a task
fn full(name: &str) -> MemoryStore {
    project_with(
        &json!([{"id": "T-1", "name": format!("{name}'s task"), "status": "pending"}]),
        &json!({"project": name, "key": "T"}),
    )
}

/// `workspace` of `atm` listing as `p1` a project with a task, its reviews in memory (its own) and a working copy of
/// `a.md`: every read has something to answer
fn listing_full(atm: MemoryRuntime, workspace: &str, name: &str) -> MemoryRuntime {
    atm.listing(workspace, "p1", full(name)).with_vcs_in(
        workspace,
        "p1",
        FakeRepository::with_files(&[("a.md", "# A\n")]).handle(),
    )
}

/// `work` and `default` each listing their own `p1`, called `Work` and `Default`.
fn two_workspaces(dir: &atm_common::test_dir::TestDir) -> MemoryRuntime {
    let atm = listing_full(MemoryRuntime::default(), "default", "Default");
    listing_full(atm, "work", "Work").with_state_dir(dir.path())
}

fn served(projects: &Projects, path: &str, text: &str, request: &HeaderMap) -> Answer {
    answer(serve(projects, path, QueryString(text), request))
}

/// The same answer: status, body, `ETag` and type.
fn assert_same(got: &Answer, expected: &Answer, what: &str) {
    assert_eq!(got.status, expected.status, "{what}");
    assert_eq!(got.json(), expected.json(), "{what}");
    assert_eq!(got.body, expected.body, "{what}");
    assert_eq!(got.tag(), expected.tag(), "{what}");
    assert_eq!(
        got.header("content-type"),
        expected.header("content-type"),
        "{what}"
    );
}

/// Every project read reaches its route with the query, the same in v2 (any workspace) and v1 (`default`'s): the
/// answer is the one the route gives for that workspace's project
#[test]
fn each_project_path_answers_its_read_of_its_workspaces_project() {
    type ReadRoute = fn(&Member, &Query, &HeaderMap) -> Response;
    let dir = atm_common::test_dir::TestDir::new();
    let fixture = two_workspaces(&dir);
    let projects = Projects::of(fixture.workspaces());
    let reads: [(&str, &str, &str, ReadRoute); 21] = [
        ("graph", "graph", "", |p, _, _| graph::get_graph(p)),
        ("sprints", "sprints", "", |p, _, r| plan::get_sprints(p, r)),
        ("releases", "releases", "", |p, _, r| {
            plan::get_releases(p, r)
        }),
        ("history", "history", "", |p, _, _| history::get_history(p)),
        ("clashes", "clashes", "", |p, _, _| clashes::get_clashes(p)),
        ("work", "work", "", |p, _, _| work::get_work(p)),
        ("tasks", "tasks", "status=pending", tasks::get_tasks),
        ("tasks/T-1", "tasks/T-1", "", |p, q, _| {
            task::get_task(p, "T-1", q)
        }),
        ("stats", "stats", "", |p, q, _| stats::get_stats(p, q)),
        ("sync", "sync", "", |p, _, _| sync::get_sync(p)),
        ("tally", "tally", "collection=inbox", |p, q, _| {
            tally::get_tally(p, q)
        }),
        (
            "documents",
            "documents",
            "path=a.md",
            documents::get_document,
        ),
        ("documents", "documents", "", documents::get_document),
        ("files", "files", "path=a.md", documents::get_file),
        ("claims", "claims.json", "", |p, _, r| {
            claims::get_claims(p, r)
        }),
        ("worktrees", "worktrees.json", "", |p, _, r| {
            claims::get_worktrees(p, r)
        }),
        ("logo", "logo", "", |p, _, r| logo::get_logo(p, r)),
        ("reviews", "reviews", "q=x", |p, q, _| {
            reviews::get_reviews(p, q)
        }),
        ("reviews/CR-7", "reviews/CR-7", "round=2", |p, q, r| {
            reviews::get_review(p, &ReviewRef("CR-7".into()), q, r)
        }),
        ("inbox/asked", "inbox/asked", "", |p, _, r| {
            inbox::get_asked(p, r)
        }),
        ("timeline", "timeline", "bucket=day", timeline::get_timeline),
    ];
    for (v2, v1, text, read) in reads {
        for workspace in ["work", "default"] {
            let member = projects
                .workspaces
                .get(&workspace_named(workspace))
                .unwrap()
                .member(&project_named("p1"))
                .unwrap();
            let expected = answer(read(&member, &query(text), &plain()));
            let path = format!("/api/v2/workspaces/{workspace}/projects/p1/{v2}");
            assert_same(&served(&projects, &path, text, &plain()), &expected, &path);
        }
        let default = projects
            .workspaces
            .default_workspace()
            .member(&project_named("p1"))
            .unwrap();
        let expected = answer(read(&default, &query(text), &plain()));
        let v1 = if v1 == "claims.json" || v1 == "worktrees.json" || v1 == "logo" {
            format!("/p/p1/{v1}")
        } else {
            format!("/api/v1/projects/p1/{v1}")
        };
        assert_same(&served(&projects, &v1, text, &plain()), &expected, &v1);
    }
    // A review's drafts: v2's only
    let work = projects
        .workspaces
        .get(&workspace_named("work"))
        .unwrap()
        .member(&project_named("p1"))
        .unwrap();
    let expected = answer(reviews::get_drafts(&work, &ReviewRef("CR-1".into())));
    let path = "/api/v2/workspaces/work/projects/p1/reviews/CR-1/drafts";
    assert_same(&served(&projects, path, "", &plain()), &expected, path);
    // What is behind its lines (ATM-1133): v2's only
    let expected = answer(annotations::get_annotations(&work, &query("path=a.md")));
    let path = "/api/v2/workspaces/work/projects/p1/annotations";
    assert_same(
        &served(&projects, path, "path=a.md", &plain()),
        &expected,
        path,
    );
    let v1 = "/api/v1/projects/p1/annotations";
    assert_eq!(
        served(&projects, v1, "path=a.md", &plain()).status,
        StatusCode::NOT_FOUND
    );
}

/// The workspaces' reads: v2's in any workspace, v1's `default`'s
#[test]
fn each_workspace_path_answers_its_read_of_that_workspace() {
    let dir = atm_common::test_dir::TestDir::new();
    let fixture = two_workspaces(&dir);
    let projects = Projects::of(fixture.workspaces());
    let workspace = |id: &str| projects.workspaces.get(&workspace_named(id)).unwrap();
    for (path, text, expected) in [
        (
            "/api/v2/workspaces",
            "",
            answer(workspaces::get_workspaces(&projects)),
        ),
        (
            "/api/v2/workspaces/work/projects",
            "",
            answer(workspaces::get_projects(&workspace("work"), &plain())),
        ),
        (
            "/api/projects",
            "",
            answer(workspaces::get_projects(&workspace("default"), &plain())),
        ),
        (
            "/api/v2/workspaces/work/search",
            "q=task",
            answer(workspaces::get_search(&workspace("work"), &query("q=task"))),
        ),
        (
            "/api/search",
            "q=task",
            answer(workspaces::get_search(
                &workspace("default"),
                &query("q=task"),
            )),
        ),
        (
            "/api/v2/workspaces/work/members",
            "",
            answer(workspaces::get_members(&workspace("work"), &plain())),
        ),
        (
            "/api/v2/workspaces/work/timeline",
            "from=2026-04-01",
            answer(timeline::get_all_timeline(
                &workspace("work"),
                &query("from=2026-04-01"),
                &plain(),
            )),
        ),
        (
            "/api/timeline",
            "",
            answer(timeline::get_all_timeline(
                &workspace("default"),
                &query(""),
                &plain(),
            )),
        ),
    ] {
        assert_same(&served(&projects, path, text, &plain()), &expected, path);
    }
    // Each workspace's own project
    let work = served(
        &projects,
        "/api/v2/workspaces/work/projects/p1/tasks",
        "",
        &plain(),
    );
    let default = served(&projects, "/api/v1/projects/p1/tasks", "", &plain());
    assert!(work.body.windows(11).any(|w| w == b"Work's task"));
    assert!(default.body.windows(14).any(|w| w == b"Default's task"));
}

/// Opening a workspace's list (v2's or v1's) is opening the workspace: the last opened; no other read opens one
#[test]
fn only_listing_a_workspaces_projects_opens_it() {
    let dir = atm_common::test_dir::TestDir::new();
    let fixture = two_workspaces(&dir);
    let projects = Projects::of(fixture.workspaces());
    let recent = || projects.workspaces.summary().recent;
    served(&projects, "/api/v2/workspaces/work/projects", "", &plain());
    assert_eq!(recent(), "work");
    for (path, text) in [
        ("/api/v2/workspaces", ""),
        ("/api/search", "q=x"),
        ("/api/v1/projects/p1/tasks", ""),
        ("/api/v2/workspaces/default/search", "q=x"),
        ("/api/v2/workspaces/default/members", ""),
        ("/api/v2/workspaces/default/projects/p1/claims", ""),
        ("/api/timeline", ""),
    ] {
        served(&projects, path, text, &plain());
        assert_eq!(recent(), "work", "{path}");
    }
    served(&projects, "/api/projects", "", &plain());
    assert_eq!(recent(), "default");
}

/// Anything that isn't a read is 404
#[test]
fn a_path_no_read_has_is_not_found() {
    let dir = atm_common::test_dir::TestDir::new();
    let fixture = two_workspaces(&dir);
    let projects = Projects::of(fixture.workspaces());
    for (path, error) in [
        ("/api/v2/workspaces/", "unknown workspace"),
        ("/api/v2/workspaces/nope/projects", "unknown workspace"),
        ("/api/v2/workspaces//projects", "unknown workspace"),
        ("/api/v2/workspaces/work", "not found"),
        ("/api/v2/workspaces/work/", "not found"),
        ("/api/v2/workspaces/work/other", "not found"),
        ("/api/v2/workspaces/work/projects/", "not found"),
        ("/api/v2/workspaces/work/projects/p1", "not found"),
        ("/api/v2/workspaces/work/projects/p1/reviews/", "not found"),
        (
            "/api/v2/workspaces/work/projects/p1/reviews/CR-1/comments",
            "not found",
        ),
        ("/api/v2/workspaces/work/projects/p1/tasks/", "not found"),
        (
            "/api/v2/workspaces/work/projects/p1/tasks/T-1/comments",
            "not found",
        ),
        ("/api/v1/projects/p1/reviews/", "not found"),
        ("/api/v1/projects/p1/reviews/CR-1/x", "not found"),
        ("/api/v1/projects/p1/reviews/CR-1/drafts", "not found"),
        ("/p/p1/reviews", "not found"),
        ("/api/v2/workspaces/work/projects//tasks", "not found"),
        ("/api/v1/projects/p1/claims", "not found"),
        ("/api/v1/projects/p1/logo", "not found"),
        ("/api/v1/projects//tasks", "not found"),
        ("/api/v1/projects/p1", "not found"),
        ("/p/p1/tasks.json", "not found"),
        ("/p/p1/claims", "not found"),
        ("/p//claims.json", "not found"),
        ("/api/v3/workspaces", "not found"),
        ("/elsewhere", "not found"),
        ("", "not found"),
    ] {
        let got = served(&projects, path, "", &plain());
        assert_eq!(got.status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(got.json(), json!({"error": error}), "{path}");
    }
}

/// A project the workspace doesn't list, or one listed whose address no scheme opens: its refusal
#[test]
fn an_unknown_or_unopenable_project_is_atm_libs_refusal() {
    let dir = atm_common::test_dir::TestDir::new();
    let fixture = two_workspaces(&dir).listing_folder("work", "gone", &dir.path().join("gone"));
    let projects = Projects::of(fixture.workspaces());
    for path in [
        "/api/v2/workspaces/work/projects/nope/tasks",
        "/api/v2/workspaces/default/projects/gone/claims",
        "/api/v1/projects/nope/tasks",
        "/p/nope/claims.json",
    ] {
        let got = served(&projects, path, "", &plain());
        assert_eq!(got.status, StatusCode::NOT_FOUND, "{path}");
        assert_ne!(got.error(), "", "{path}");
    }
    let gone = served(
        &projects,
        "/api/v2/workspaces/work/projects/gone/tasks",
        "",
        &plain(),
    );
    assert!(gone.status.is_client_error(), "{}", gone.json());
    assert_ne!(gone.error(), "");
}

/// A project in one workspace isn't found through another
#[test]
fn a_read_looks_in_its_own_workspace_only() {
    let dir = atm_common::test_dir::TestDir::new();
    let fixture = MemoryRuntime::default()
        .listing("work", "p1", full("Work"))
        .with_state_dir(dir.path());
    let projects = Projects::of(fixture.workspaces());
    for path in [
        "/api/v1/projects/p1/tasks",
        "/api/v2/workspaces/default/projects/p1/tasks",
    ] {
        assert_eq!(
            served(&projects, path, "", &plain()).status,
            StatusCode::NOT_FOUND,
            "{path}"
        );
    }
    assert_eq!(
        served(
            &projects,
            "/api/v2/workspaces/work/projects/p1/tasks",
            "",
            &plain()
        )
        .status,
        StatusCode::OK
    );
}
