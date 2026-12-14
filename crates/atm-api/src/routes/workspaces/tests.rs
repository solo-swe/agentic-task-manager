//! The workspaces' rules (an ID, a look, the order, who may join) are atm-lib's and its tests'. Here, on fixtures
//! (workspaces in memory listing memory projects): what each read answers and its `ETag`, what each change writes and
//! answers, and each class of refusal.

use atm_lib::runtime::MemoryRuntime;
use serde_json::{Value, json};

use super::super::test_support::{
    Answer, add_task, answer, folder_project, having, plain, project, project_with, query,
    workspace_named,
};
use super::super::{QueryString, serve};
use super::*;

/// `default` listing `p1` (the tasks `T-1` *Fix the needle* and `T-7` *Another needle*) and `p2` (`T-3` *A needle
/// too*, `T-4` *Nothing*), and the workspace `work` listing nothing.
fn two_projects() -> MemoryRuntime {
    let one = project_with(
        &json!([
            {"id": "T-1", "name": "Fix the needle", "status": "pending"},
            {"id": "T-7", "name": "Another needle", "status": "pending"},
        ]),
        &json!({"project": "One", "key": "T"}),
    );
    let two = project(&json!([
        {"id": "T-3", "name": "A needle too", "status": "pending"},
        {"id": "T-4", "name": "Nothing", "status": "pending"},
    ]));
    MemoryRuntime::default()
        .listing("default", "p1", one)
        .listing("default", "p2", two)
        .with_workspace("work")
}

fn change(projects: &Projects, method: &str, path: &str, body: Value) -> Answer {
    let method = Method::from_bytes(method.as_bytes()).expect("a method");
    answer(serve_workspace_change(
        projects,
        &method,
        path,
        &super::super::tests::body(body),
    ))
}

/// The IDs of the projects `workspace` lists.
fn listed_in(projects: &Projects, workspace: &str) -> Vec<String> {
    projects
        .workspaces
        .get(&workspace_named(workspace))
        .map(|w| {
            w.members()
                .iter()
                .filter_map(|m| m.entry.id().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// The workspaces there are, as their summary lists them.
fn workspace_ids(projects: &Projects) -> Vec<String> {
    projects
        .workspaces
        .summary()
        .workspaces
        .into_iter()
        .map(|w| w.id.to_string())
        .collect()
}

#[test]
fn the_workspaces_are_atm_libs_summary_stamped_and_never_cached() {
    let fixture = two_projects();
    let projects = Projects::of(fixture.workspaces());
    let got = answer(get_workspaces(&projects));
    assert_eq!(got.status, StatusCode::OK);
    assert_eq!(got.unstamped(), json!(projects.workspaces.summary()));
    assert_eq!(got.unstamped()["workspaces"][0]["id"], "default");
    assert_eq!(got.unstamped()["workspaces"][0]["projects"], 2);
    assert_eq!(got.tag(), "");
    assert_eq!(got.header("cache-control"), "no-store");
}

#[test]
fn a_workspaces_projects_none_or_several_are_listed_as_atm_lib_lists_them() {
    let fixture = two_projects();
    let workspaces = fixture.workspaces();
    for (id, ids) in [("work", vec![]), ("default", vec!["p1", "p2"])] {
        let workspace = workspaces.get(&workspace_named(id)).expect("the workspace");
        let got = answer(get_projects(&workspace, &plain()));
        assert_eq!(got.status, StatusCode::OK, "{id}");
        assert_eq!(
            got.unstamped(),
            json!({"projects": workspace.listing().projects(), "remote": []}),
            "{id}"
        );
        let body = got.unstamped();
        let listed: Vec<&str> = body["projects"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|p| p["id"].as_str())
            .collect();
        assert_eq!(listed, ids, "{id}");
        assert_ne!(got.tag(), "", "{id}");
    }
}

/// A 304 until the listing's stamp changes: a project's task data here
#[test]
fn a_workspaces_projects_are_a_304_until_one_changes() {
    let fixture = two_projects();
    let workspaces = fixture.workspaces();
    let default = workspaces.default_workspace();
    let tag = answer(get_projects(&default, &plain())).tag();
    let again = answer(get_projects(&default, &having(&tag)));
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(again.body, b"");
    add_task(
        &fixture,
        &json!({"id": "T-8", "name": "New", "status": "pending"}),
    );
    let changed = answer(get_projects(
        &fixture.workspaces().default_workspace(),
        &having(&tag),
    ));
    assert_eq!(changed.status, StatusCode::OK);
    assert_ne!(changed.tag(), tag);
}

/// ATM-1043: a workspace's remote projects are listed beside its own, with their machine's name, and adding one moves
/// the `ETag` (this server reaches no machine: they are only listed)
#[test]
fn a_workspaces_remote_projects_are_listed_and_move_its_etag() {
    let fixture = two_projects();
    let workspaces = fixture.workspaces();
    let default = workspaces.default_workspace();
    let tag = answer(get_projects(&default, &plain())).tag();
    let runtime = workspaces.runtime();
    let address = atm_lib::machines::MachineAddress {
        host: atm_common::MachineHost::parse("box.lan").unwrap(),
        user: None,
        port: None,
    };
    let added = runtime
        .machines()
        .keep(&address, Some("Build box"))
        .unwrap();
    let entry = atm_common::RemoteEntry::project(
        workspace_named("default"),
        atm_common::ProjectId::parse("atm").unwrap(),
        "ATM",
        "/src/atm",
        MemoryRuntime::NOW,
    );
    runtime
        .machines()
        .add_to_workspace(default.id(), added.id(), &entry)
        .unwrap();
    let got = answer(get_projects(&default, &having(&tag)));
    assert_eq!(got.status, StatusCode::OK);
    assert_ne!(got.tag(), tag);
    assert_eq!(
        got.unstamped()["remote"],
        json!([{"machine": "box", "machine_name": "Build box", "workspace": "default", "all": false, "id": "atm", "name": "ATM"}])
    );
    assert_eq!(got.unstamped()["projects"].as_array().unwrap().len(), 2);
}

/// ATM-1053: a workspace's members list its remote projects too, with their machine's name, and adding one moves the
/// members' `ETag`
#[test]
fn a_workspaces_members_list_its_remote_projects_and_one_added_moves_the_etag() {
    let fixture = two_projects();
    let workspaces = fixture.workspaces();
    let default = workspaces.default_workspace();
    let tag = answer(get_members(&default, &plain())).tag();
    let runtime = workspaces.runtime();
    let address = atm_lib::machines::MachineAddress {
        host: atm_common::MachineHost::parse("box.lan").unwrap(),
        user: None,
        port: None,
    };
    let added = runtime
        .machines()
        .keep(&address, Some("Build box"))
        .unwrap();
    let all = atm_common::RemoteEntry::all(workspace_named("default"), MemoryRuntime::NOW);
    runtime
        .machines()
        .add_to_workspace(default.id(), added.id(), &all)
        .unwrap();
    let got = answer(get_members(&default, &having(&tag)));
    assert_eq!(got.status, StatusCode::OK);
    assert_ne!(got.tag(), tag);
    assert_eq!(
        got.unstamped()["remote"],
        json!([{"machine": "box", "machine_name": "Build box", "workspace": "default", "all": true, "id": null, "name": null}])
    );
    assert_eq!(got.unstamped()["members"].as_array().unwrap().len(), 2);
}

/// Per project, the working tasks every word of `q` (decoded, the first) is in; nothing for an empty query
#[test]
fn search_is_the_q_parameters_matches_per_project_never_cached() {
    let fixture = two_projects();
    let default = fixture.workspaces().default_workspace();
    for (text, found) in [
        ("q=needle", json!({"p1": ["T-1", "T-7"], "p2": ["T-3"]})),
        ("q=fix+needle", json!({"p1": ["T-1"]})),
        (
            "q=NEEDLE&q=nothing",
            json!({"p1": ["T-1", "T-7"], "p2": ["T-3"]}),
        ),
        ("other=x&q=nothing", json!({"p2": ["T-4"]})),
        ("q=%C3%BCber%21", json!({})),
        ("q=", json!({})),
        ("", json!({})),
    ] {
        let got = answer(get_search(&default, &query(text)));
        assert_eq!(got.status, StatusCode::OK, "{text}");
        assert_eq!(got.unstamped(), found, "{text}");
        assert_eq!(
            got.unstamped(),
            json!(default.search(query(text).parameter("q"))),
            "{text}"
        );
        assert_eq!(got.tag(), "", "{text}");
    }
}

/// ATM-844: a workspace's members, as it lists them; a 304 until they change; an unknown workspace is a 404
#[test]
fn a_workspaces_members_are_listed_a_304_until_they_change() {
    let fixture = two_projects();
    let projects = Projects::of(fixture.workspaces());
    let members = |request: &HeaderMap| {
        answer(serve(
            &projects,
            "/api/v2/workspaces/default/members",
            QueryString(""),
            request,
        ))
    };
    let got = members(&plain());
    assert_eq!(got.status, StatusCode::OK);
    assert_eq!(
        got.unstamped(),
        json!({"members": projects.workspaces.default_workspace().members(), "remote": []})
    );
    assert_eq!(listed_in(&projects, "default"), ["p1", "p2"]);
    let tag = got.tag();
    assert_ne!(tag, "");
    assert_eq!(members(&having(&tag)).status, StatusCode::NOT_MODIFIED);
    let left = change(
        &projects,
        "DELETE",
        "/api/v2/workspaces/default/projects/p2",
        json!({}),
    );
    assert_eq!(left.status, StatusCode::OK, "{}", left.json());
    assert_eq!(members(&having(&tag)).status, StatusCode::OK);
    let none = answer(serve(
        &projects,
        "/api/v2/workspaces/nope/members",
        QueryString(""),
        &plain(),
    ));
    assert_eq!(none.status, StatusCode::NOT_FOUND);
}

// ATM-841: the workspaces' changes

/// Each change: what it wrote, and its answer (atm-lib's, stamped, never kept)
#[test]
fn each_change_writes_and_answers_its_status_and_body() {
    // A project joins another workspace by its folder, read again: `default` lists one in a folder as `app` too
    let dir = atm_common::test_dir::TestDir::new();
    let app = folder_project(&dir, "app", &json!({"project": "App", "id": "app"}));
    let fixture = two_projects();
    let fixture = fixture.listing_folder("default", "app", &app);
    let projects = Projects::of(fixture.workspaces());
    let check = |got: &Answer, status: StatusCode| {
        assert_eq!(got.status, status, "{}", got.json());
        assert!(got.json()["generated_at"].is_string());
        assert_eq!(got.header("cache-control"), "no-store");
    };

    let made = change(
        &projects,
        "POST",
        "/api/v2/workspaces",
        json!({"id": "home", "name": "Home", "icon": "house"}),
    );
    check(&made, StatusCode::CREATED);
    assert_eq!(made.unstamped()["workspace"], "home");
    assert_eq!(made.unstamped()["created"], true);
    assert_eq!(made.unstamped()["name"], "Home");
    assert!(workspace_ids(&projects).contains(&"home".to_owned()));

    let moved = change(
        &projects,
        "PATCH",
        "/api/v2/workspaces/home",
        json!({"color": "", "order": {"before": "default"}}),
    );
    check(&moved, StatusCode::OK);
    assert_eq!(moved.unstamped()["order"][0], "home");
    assert_eq!(moved.unstamped()["order"], json!(workspace_ids(&projects)));

    let joined = change(
        &projects,
        "POST",
        "/api/v2/workspaces/work/projects",
        json!({"workspace": "default", "project": "app"}),
    );
    check(&joined, StatusCode::CREATED);
    assert_eq!(joined.unstamped()["result"], "added");
    let id = joined.unstamped()["project"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(listed_in(&projects, "work"), [id.as_str()]);
    // Already there: as it was, a 200
    let again = change(
        &projects,
        "POST",
        "/api/v2/workspaces/work/projects",
        json!({"workspace": "default", "project": "app"}),
    );
    check(&again, StatusCode::OK);
    assert_eq!(again.unstamped()["result"], "unchanged");
    assert_eq!(listed_in(&projects, "work"), [id.as_str()]);

    let left = change(
        &projects,
        "DELETE",
        &format!("/api/v2/workspaces/work/projects/{id}"),
        json!({}),
    );
    check(&left, StatusCode::OK);
    assert_eq!(left.unstamped()["removed"]["id"], id.as_str());
    assert_eq!(listed_in(&projects, "work"), Vec::<String>::new());
    assert_eq!(
        listed_in(&projects, "default"),
        ["p1", "p2", "app"],
        "the project stays"
    );

    // ATM-904: a project moves in its workspace's order, the order after answered
    let first = change(
        &projects,
        "PATCH",
        "/api/v2/workspaces/default/projects/app",
        json!({"before": "p1"}),
    );
    check(&first, StatusCode::OK);
    assert_eq!(
        first.unstamped(),
        json!({"workspace": "default", "projects": ["app", "p1", "p2"]})
    );
    assert_eq!(listed_in(&projects, "default"), ["app", "p1", "p2"]);
    let last = change(
        &projects,
        "PATCH",
        "/api/v2/workspaces/default/projects/app",
        json!({"before": null}),
    );
    check(&last, StatusCode::OK);
    assert_eq!(listed_in(&projects, "default"), ["p1", "p2", "app"]);

    let deleted = change(&projects, "DELETE", "/api/v2/workspaces/home", json!({}));
    check(&deleted, StatusCode::OK);
    assert_eq!(
        deleted.unstamped(),
        json!({"workspace": "home", "deleted": true})
    );
    assert_eq!(workspace_ids(&projects), ["default", "work"]);
}

/// What atm-lib refuses: its status and message, nothing written
#[test]
fn a_change_atm_lib_refuses_is_its_status_and_writes_nothing() {
    let fixture = two_projects();
    let projects = Projects::of(fixture.workspaces());
    let state = |p: &Projects| {
        json!([
            p.workspaces.summary(),
            listed_in(p, "default"),
            listed_in(p, "work")
        ])
    };
    let before = state(&projects);
    for (method, path, body, status) in [
        (
            "POST",
            "/api/v2/workspaces",
            json!({"id": "work"}),
            StatusCode::CONFLICT,
        ),
        (
            "POST",
            "/api/v2/workspaces",
            json!({"id": "Not an ID!"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            "POST",
            "/api/v2/workspaces",
            json!({"id": "home", "color": "not a color"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            "PATCH",
            "/api/v2/workspaces/nope",
            json!({"name": "W"}),
            StatusCode::NOT_FOUND,
        ),
        (
            "PATCH",
            "/api/v2/workspaces/work",
            json!({}),
            StatusCode::BAD_REQUEST,
        ),
        (
            "DELETE",
            "/api/v2/workspaces/nope",
            json!({}),
            StatusCode::NOT_FOUND,
        ),
        (
            "POST",
            "/api/v2/workspaces/work/projects",
            json!({"workspace": "default", "project": "nope"}),
            StatusCode::NOT_FOUND,
        ),
        (
            "POST",
            "/api/v2/workspaces/work/projects",
            json!({"workspace": "default", "project": "../p1"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            "POST",
            "/api/v2/workspaces/nope/projects",
            json!({"workspace": "default", "project": "p1"}),
            StatusCode::NOT_FOUND,
        ),
        (
            "DELETE",
            "/api/v2/workspaces/work/projects/p1",
            json!({}),
            StatusCode::NOT_FOUND,
        ),
        (
            "PATCH",
            "/api/v2/workspaces/default/projects/p1",
            json!({"before": "nope"}),
            StatusCode::NOT_FOUND,
        ),
        (
            "PATCH",
            "/api/v2/workspaces/default/projects/p1",
            json!({"before": "p1"}),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let got = change(&projects, method, path, body.clone());
        assert_eq!(got.status, status, "{method} {path} {body}: {}", got.json());
        assert_ne!(got.error(), "", "{method} {path} {body}");
        assert_eq!(state(&projects), before, "{method} {path} {body}");
    }
}

#[test]
fn a_body_that_isnt_the_request_is_a_400_and_writes_nothing() {
    let fixture = two_projects();
    let projects = Projects::of(fixture.workspaces());
    let before = json!([projects.workspaces.summary(), listed_in(&projects, "work")]);
    for (method, path, body) in [
        // A list, which would fill a request's fields in order
        ("POST", "/api/v2/workspaces", json!(["home"])),
        ("DELETE", "/api/v2/workspaces/work", json!([])),
        // No ID, an unknown field
        ("POST", "/api/v2/workspaces", json!({"name": "Home"})),
        (
            "POST",
            "/api/v2/workspaces",
            json!({"id": "home", "path": "/tmp"}),
        ),
        (
            "PATCH",
            "/api/v2/workspaces/work",
            json!({"order": {"after": "default"}}),
        ),
        // A path for a project: never taken
        (
            "POST",
            "/api/v2/workspaces/work/projects",
            json!({"path": "/Users/ana/app"}),
        ),
        (
            "POST",
            "/api/v2/workspaces/work/projects",
            json!({"workspace": "default", "project": "p1", "path": "/x"}),
        ),
        (
            "POST",
            "/api/v2/workspaces/work/projects",
            json!({"project": "p1"}),
        ),
        (
            "PATCH",
            "/api/v2/workspaces/default/projects/p1",
            json!({"before": "p2", "after": "p2"}),
        ),
    ] {
        let got = change(&projects, method, path, body.clone());
        assert_eq!(
            got.status,
            StatusCode::BAD_REQUEST,
            "{method} {path} {body}"
        );
        assert_eq!(
            json!([projects.workspaces.summary(), listed_in(&projects, "work")]),
            before,
            "{method} {path} {body}"
        );
    }
}

#[test]
fn a_method_a_resource_hasnt_is_a_405_and_a_resource_there_isnt_a_404() {
    let fixture = two_projects();
    let projects = Projects::of(fixture.workspaces());
    for (method, path, status) in [
        ("PUT", "/api/v2/workspaces", StatusCode::METHOD_NOT_ALLOWED),
        (
            "DELETE",
            "/api/v2/workspaces",
            StatusCode::METHOD_NOT_ALLOWED,
        ),
        (
            "POST",
            "/api/v2/workspaces/work",
            StatusCode::METHOD_NOT_ALLOWED,
        ),
        (
            "PUT",
            "/api/v2/workspaces/work",
            StatusCode::METHOD_NOT_ALLOWED,
        ),
        (
            "PATCH",
            "/api/v2/workspaces/work/projects",
            StatusCode::METHOD_NOT_ALLOWED,
        ),
        (
            "POST",
            "/api/v2/workspaces/work/projects/p1",
            StatusCode::METHOD_NOT_ALLOWED,
        ),
        (
            "POST",
            "/api/v2/workspaces/work/search",
            StatusCode::NOT_FOUND,
        ),
        (
            "POST",
            "/api/v2/workspaces//projects",
            StatusCode::NOT_FOUND,
        ),
        (
            "DELETE",
            "/api/v2/workspaces/work/projects/",
            StatusCode::NOT_FOUND,
        ),
        ("POST", "/api/v2/workspacesx", StatusCode::NOT_FOUND),
        ("POST", "/api/v1/workspaces", StatusCode::NOT_FOUND),
    ] {
        let got = change(&projects, method, path, json!({"id": "x"}));
        assert_eq!(got.status, status, "{method} {path}");
    }
    assert_eq!(workspace_ids(&projects), ["default", "work"]);
}

#[test]
fn only_the_workspaces_resources_are_their_change_paths() {
    for (path, theirs) in [
        ("/api/v2/workspaces", true),
        ("/api/v2/workspaces/work", true),
        ("/api/v2/workspaces/work/projects", true),
        ("/api/v2/workspaces/work/projects/p1", true),
        // A project's own resources are their routes'
        ("/api/v2/workspaces/work/projects/p1/inbox", false),
        ("/api/v2/workspaces/work/projects/p1/reviews", false),
        ("/api/v2/workspaces/work/projects/p1/tasks", false),
        ("/api/v2/workspaces/work/search", false),
        ("/api/projects", false),
        ("/api/v2", false),
    ] {
        assert_eq!(is_workspaces_path(path), theirs, "{path}");
    }
}
