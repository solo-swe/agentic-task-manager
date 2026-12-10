//! The workspaces, a workspace's projects with their summaries, and search across them (docs/multi-project-api.md
//! §2.4, §2.8, §3); and the workspaces' changes, for the webapp (ATM-841, docs/workspaces-sidebar-design.md §8), each
//! one atm-lib call as the user at the machine, the one the app's command and `atm workspace` make. `serve_request` has
//! checked a change first, as a review or inbox change: the Host, the server's own Origin, the session token, a JSON
//! body of at most 1 MB (I11).
//!
//! | Method | Resource | Body | Does |
//! |---|---|---|---|
//! | POST | `/api/v2/workspaces` | `{id, name?, icon?, color?}` | a workspace made |
//! | PATCH | `…/<w>` | `{name?, icon?, color?, order?: {before?}}` | its look, its place, or both |
//! | DELETE | `…/<w>` | `{}` | it deleted; its projects stay |
//! | POST | `…/<w>/projects` | `{workspace, project}` | a project atm knows joins it, by its ID in that workspace |
//! | DELETE | `…/<w>/projects/<p>` | `{}` | a project leaves it; its folder and tasks stay |
//!
//! A project joins by its ID only, never by a path: a folder is the app's alone (its picker).

use atm_common::py::to_json;
use atm_common::workspace_record::Registration;
use atm_lib::review_requests::request_from;
use atm_lib::workspaces::{KnownProject, NewWorkspace, WorkspaceChange};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::Response;
use serde::Serialize;
use serde_json::{Value, json};

use super::inbox::object;
use super::query::parameter;
use super::source::{ProjectList, WorkspaceSource};
use super::{Projects, error_response, etag, ok_json, stamped};
use crate::{send, send_conditional, send_error};

/// Whether `path` is one of the workspaces' change routes' resources (the table above), where a POST, PATCH or DELETE
/// may change something.
#[must_use]
pub fn is_workspaces_path(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    matches!(
        parts.as_slice(),
        ["", "api", "v2", "workspaces"]
            | ["", "api", "v2", "workspaces", _]
            | ["", "api", "v2", "workspaces", _, "projects"]
            | ["", "api", "v2", "workspaces", _, "projects", _]
    )
}

/// One of the change routes of the table above.
enum Route<'a> {
    Create,
    Change(&'a str),
    Delete(&'a str),
    AddProject(&'a str),
    RemoveProject(&'a str, &'a str),
}

/// The route for `method` on `resource` (past `workspaces`): a resource no route has is 404, one the method isn't for
/// 405.
fn route<'a>(
    method: &Method,
    resource: &[&'a str],
) -> Result<Route<'a>, (StatusCode, &'static str)> {
    Ok(match (method.as_str(), resource) {
        ("POST", []) => Route::Create,
        ("PATCH", [w]) => Route::Change(w),
        ("DELETE", [w]) => Route::Delete(w),
        ("POST", [w, "projects"]) => Route::AddProject(w),
        ("DELETE", [w, "projects", p]) => Route::RemoveProject(w, p),
        (_, [] | [_] | [_, "projects"] | [_, "projects", _]) => {
            return Err((StatusCode::METHOD_NOT_ALLOWED, "not with this method"));
        }
        _ => return Err((StatusCode::NOT_FOUND, "not found")),
    })
}

/// The answer to a change: `status` with what atm-lib answered, stamped `now`; or its refusal.
fn answer<T: Serialize>(status: StatusCode, result: atm_common::Result<T>, now: i64) -> Response {
    match result {
        Ok(value) => send(
            status,
            to_json(&stamped(json!(value), now)).into_bytes(),
            "application/json",
            None,
            &[],
        ),
        Err(e) => error_response(&e),
    }
}

/// A workspaces' change, to its route by method and resource.
#[must_use]
pub fn serve_workspace_change(
    projects: &Projects,
    method: &Method,
    path: &str,
    body: Value,
) -> Response {
    let resource: Vec<&str> = match path.strip_prefix("/api/v2/workspaces") {
        Some("") => Vec::new(),
        Some(rest) => match rest.strip_prefix('/') {
            Some(rest) => rest.split('/').collect(),
            None => return send_error(StatusCode::NOT_FOUND, "not found"),
        },
        None => return send_error(StatusCode::NOT_FOUND, "not found"),
    };
    if resource.iter().any(|part| part.is_empty()) {
        return send_error(StatusCode::NOT_FOUND, "not found");
    }
    let route = match route(method, &resource) {
        Ok(route) => route,
        Err((status, why)) => return send_error(status, why),
    };
    let changes = projects.source.changes();
    let now = projects.source.now();
    let body = object(body);
    match route {
        Route::Create => answer(
            StatusCode::CREATED,
            body.and_then(request_from::<NewWorkspace>)
                .and_then(|new| changes.create_workspace(&new)),
            now,
        ),
        Route::Change(w) => answer(
            StatusCode::OK,
            body.and_then(request_from::<WorkspaceChange>)
                .and_then(|change| changes.change_workspace(w, &change)),
            now,
        ),
        Route::Delete(w) => answer(
            StatusCode::OK,
            body.and_then(|_| changes.delete_workspace(w))
                .map(|()| json!({"workspace": w, "deleted": true})),
            now,
        ),
        Route::AddProject(w) => {
            let added = body
                .and_then(request_from::<KnownProject>)
                .and_then(|known| changes.add_known_project(w, &known));
            // Made when it joined; already there, as it was
            let status = match &added {
                Ok(added) if added.result == Registration::Added => StatusCode::CREATED,
                _ => StatusCode::OK,
            };
            answer(status, added, now)
        }
        Route::RemoveProject(w, p) => answer(
            StatusCode::OK,
            body.and_then(|_| changes.remove_project(w, p)),
            now,
        ),
    }
}

/// `GET /api/v2/workspaces`: the workspaces, with how many projects each lists, and the one opened last.
pub(super) fn get_workspaces(projects: &Projects) -> Response {
    ok_json(
        &stamped(json!(projects.source.summary()), projects.source.now()),
        None,
    )
}

/// `GET …/<w>/projects` (`/api/projects` for `default`): a workspace's projects, with their summaries. The `ETag`
/// changes with its file, and with each project's task data, claims, worktrees, logo and the day; the list is made
/// only when it changed.
pub(super) fn get_projects(workspace: &dyn WorkspaceSource, request: &HeaderMap) -> Response {
    let now = workspace.now();
    let ProjectList { stamp, projects } = workspace.projects();
    let body = move || to_json(&stamped(json!({"projects": projects()}), now)).into_bytes();
    send_conditional(request, &etag(&json!(stamp)), body, "application/json", &[])
}

/// `GET …/<w>/members` (ATM-844): a workspace's projects as its file lists them, `{members: [{id, name, path,
/// missing, …}]}`, for the Workspaces screen, which lists any workspace's projects. Unlike `…/<w>/projects` it doesn't
/// open the workspace and reads no project's tasks; tagged by the list, so a poll of it unchanged is a 304.
pub(super) fn get_members(workspace: &dyn WorkspaceSource, request: &HeaderMap) -> Response {
    let members = workspace.members();
    let body = json!({ "members": members });
    let tag = etag(&json!(["members", &body]));
    send_conditional(
        request,
        &tag,
        || to_json(&stamped(body, workspace.now())).into_bytes(),
        "application/json",
        &[],
    )
}

/// `GET …/<w>/search?q=` (`/api/search`): per project, the IDs of the working tasks (not the archive) in which every
/// word of the query appears, case-insensitively, as the dashboard's own search finds them; the project's name counts
/// as part of every task's text. `{}` for an empty query.
pub(super) fn get_search(workspace: &dyn WorkspaceSource, query: &str) -> Response {
    // Stamped as every JSON answer is (ATM-672, audit H13); a reader takes the project entries, lists, beside it
    ok_json(
        &stamped(
            json!(workspace.search(&parameter(query, "q"))),
            workspace.now(),
        ),
        None,
    )
}

#[cfg(test)]
mod tests {
    use atm_common::WorkspaceLook;
    use atm_lib::workspaces::{ProjectListEntry, SearchResults, WorkspaceList, WorkspaceOverview};
    use axum::http::StatusCode;
    use serde_json::Value;

    use super::super::test_support::{
        Answer, Call, Fake, FakeProject, FakeWorkspace, answer, having, listed, listing_at, plain,
        refusals,
    };
    use super::*;
    use atm_lib::workspaces::ListingStamp;

    fn fake(stamp: ListingStamp, projects: Vec<ProjectListEntry>, search: SearchResults) -> Fake {
        let mut fake = Fake::with(FakeProject::default());
        fake.workspaces[1].1 = FakeWorkspace {
            stamp,
            projects,
            search,
            ..FakeWorkspace::default()
        };
        fake
    }

    #[test]
    fn the_workspaces_are_atm_libs_summary_stamped_and_never_cached() {
        let mut fake = Fake::with(FakeProject::default());
        let overview = |id: &str, projects: usize| WorkspaceOverview {
            id: id.into(),
            projects,
            look: WorkspaceLook::default(),
        };
        fake.summary = WorkspaceList {
            workspaces: vec![overview("default", 3), overview("work", 0)],
            recent: "work".into(),
        };
        let (projects, calls) = fake.projects();
        let answer = answer(get_workspaces(&projects));
        assert_eq!(answer.status, StatusCode::OK);
        assert_eq!(
            answer.unstamped(),
            json!({"workspaces": [{"id": "default", "projects": 3}, {"id": "work", "projects": 0}],
                   "recent": "work"})
        );
        assert_eq!(
            answer
                .json()
                .as_object()
                .and_then(|o| o.keys().next().cloned())
                .as_deref(),
            Some("generated_at")
        );
        assert_eq!(answer.tag(), "");
        assert_eq!(answer.header("cache-control"), "no-store");
        assert_eq!(calls.taken(), []);
    }

    #[test]
    fn a_workspaces_projects_none_or_several_are_listed_as_atm_lib_lists_them() {
        for list in [
            Vec::new(),
            vec![listed("a", "/a", false)],
            vec![listed("b", "/b", false), listed("a", "/a", true)],
        ] {
            let (projects, calls) =
                fake(listing_at(1), list.clone(), SearchResults::default()).projects();
            let work = projects.source.workspace("work").expect("work");
            let answer = answer(get_projects(work.as_ref(), &plain()));
            assert_eq!(answer.status, StatusCode::OK);
            assert_eq!(answer.unstamped(), json!({"projects": list}));
            assert_ne!(answer.tag(), "");
            assert_eq!(calls.taken(), [Call::ListedProjects("work".into())]);
        }
    }

    #[test]
    fn a_workspaces_projects_are_a_304_without_being_listed_until_its_stamp_changes() {
        let one = || vec![listed("a", "/a", false)];
        let (projects, calls) = fake(listing_at(1), one(), SearchResults::default()).projects();
        let work = projects.source.workspace("work").expect("work");
        let tag = answer(get_projects(work.as_ref(), &plain())).tag();
        calls.taken();
        let again = answer(get_projects(work.as_ref(), &having(&tag)));
        assert_eq!(again.status, StatusCode::NOT_MODIFIED);
        assert_eq!(again.body, b"");
        assert_eq!(calls.taken(), [], "the list isn't made for a 304");
        let (changed, _) = fake(listing_at(2), one(), SearchResults::default()).projects();
        let work = changed.source.workspace("work").expect("work");
        assert_eq!(
            answer(get_projects(work.as_ref(), &having(&tag))).status,
            StatusCode::OK
        );
    }

    #[test]
    fn search_asks_atm_lib_for_the_q_parameter_decoded_and_answers_what_it_finds() {
        let found = SearchResults(vec![
            ("p1".into(), vec!["T-1".into(), "T-7".into()]),
            ("p2".into(), vec!["T-3".into()]),
        ]);
        for (query, asked) in [
            ("q=needle", "needle"),
            ("q=two+words", "two words"),
            ("q=%C3%BCber%21", "über!"),
            ("other=x&q=late", "late"),
            ("q=first&q=second", "first"),
            ("q=", ""),
            ("", ""),
        ] {
            let (projects, calls) =
                fake(ListingStamp::default(), Vec::new(), found.clone()).projects();
            let work = projects.source.workspace("work").expect("work");
            let answer = answer(get_search(work.as_ref(), query));
            assert_eq!(answer.status, StatusCode::OK, "{query}");
            // Stamped as every JSON answer is (ATM-672)
            assert!(answer.json()["generated_at"].is_string(), "{query}");
            assert_eq!(
                answer.unstamped(),
                json!({"p1": ["T-1", "T-7"], "p2": ["T-3"]}),
                "{query}"
            );
            assert_eq!(answer.tag(), "", "{query}: a search isn't cached");
            assert_eq!(
                calls.taken(),
                [Call::Searched("work".into(), asked.into())],
                "{query}"
            );
        }
    }

    /// ATM-844: a workspace's members, as its file lists them, read without opening it; a 304 until they change; an
    /// unknown workspace is a 404
    #[test]
    fn a_workspaces_members_are_listed_without_opening_it() {
        let members = json!([
            {"id": "a", "name": "A", "path": "/a", "missing": false},
            {"id": "b", "name": "B", "path": "/b", "missing": true},
        ]);
        let listing = vec![listed("a", "/a", false), listed("b", "/b", true)];
        let (projects, calls) = fake(listing_at(1), listing, SearchResults::default()).projects();
        let got = answer(super::super::serve(
            &projects,
            "/api/v2/workspaces/work/members",
            "",
            &plain(),
        ));
        assert_eq!(got.status, StatusCode::OK);
        assert_eq!(got.unstamped(), json!({"members": members}));
        assert_eq!(calls.taken(), [Call::Members("work".into())], "not opened");
        let tag = got.tag();
        assert_ne!(tag, "");
        let again = answer(super::super::serve(
            &projects,
            "/api/v2/workspaces/work/members",
            "",
            &having(&tag),
        ));
        assert_eq!(again.status, StatusCode::NOT_MODIFIED);
        let none = answer(super::super::serve(
            &projects,
            "/api/v2/workspaces/nope/members",
            "",
            &plain(),
        ));
        assert_eq!(none.status, StatusCode::NOT_FOUND);
    }

    // ATM-841: the workspaces' changes

    use atm_lib::workspaces::WorkspaceOrder;

    fn change(fake: Fake, method: &str, path: &str, body: Value) -> (Answer, Vec<Call>) {
        let (projects, calls) = fake.projects();
        let method = Method::from_bytes(method.as_bytes()).expect("a method");
        let answered = answer(serve_workspace_change(&projects, &method, path, body));
        (answered, calls.taken())
    }

    fn known(workspace: &str, project: &str) -> KnownProject {
        KnownProject {
            workspace: workspace.into(),
            project: project.into(),
        }
    }

    #[test]
    fn each_change_asks_atm_lib_once_with_its_body_and_answers_its_status_and_body() {
        let new = NewWorkspace {
            id: "home".into(),
            name: Some("Home".into()),
            icon: Some("house".into()),
            color: None,
        };
        let moved = WorkspaceChange {
            color: Some(String::new()),
            order: Some(WorkspaceOrder {
                before: Some("default".into()),
            }),
            ..WorkspaceChange::default()
        };
        for (method, path, body, status, answered, call) in [
            (
                "POST",
                "/api/v2/workspaces",
                json!({"id": "home", "name": "Home", "icon": "house"}),
                StatusCode::CREATED,
                json!({"workspace": "home", "created": true}),
                Call::CreateWorkspace(new),
            ),
            (
                "PATCH",
                "/api/v2/workspaces/work",
                json!({"color": "", "order": {"before": "default"}}),
                StatusCode::OK,
                json!({"workspace": "work", "name": "Changed"}),
                Call::ChangeWorkspace("work".into(), moved),
            ),
            (
                "DELETE",
                "/api/v2/workspaces/work",
                json!({}),
                StatusCode::OK,
                json!({"workspace": "work", "deleted": true}),
                Call::DeleteWorkspace("work".into()),
            ),
            (
                "POST",
                "/api/v2/workspaces/work/projects",
                json!({"workspace": "default", "project": "p1"}),
                StatusCode::CREATED,
                json!({"result": "added", "project": {"id": "p1", "path": "/p1"}, "damaged": null}),
                Call::AddKnownProject("work".into(), known("default", "p1")),
            ),
            (
                "DELETE",
                "/api/v2/workspaces/work/projects/p1",
                json!({}),
                StatusCode::OK,
                json!({"removed": {"id": "p1", "path": "/p1"}, "damaged": null}),
                Call::RemoveProject("work".into(), "p1".into()),
            ),
        ] {
            let (got, calls) = change(Fake::with(FakeProject::default()), method, path, body);
            assert_eq!(got.status, status, "{method} {path}");
            assert_eq!(got.unstamped(), answered, "{method} {path}");
            assert!(got.json()["generated_at"].is_string(), "{method} {path}");
            assert_eq!(got.header("cache-control"), "no-store");
            assert_eq!(calls, [call], "{method} {path}");
        }
    }

    #[test]
    fn a_project_already_in_the_workspace_is_a_200_not_a_201() {
        let mut fake = Fake::with(FakeProject::default());
        fake.already_there = true;
        let (got, _) = change(
            fake,
            "POST",
            "/api/v2/workspaces/work/projects",
            json!({"workspace": "default", "project": "p1"}),
        );
        assert_eq!(got.status, StatusCode::OK);
        assert_eq!(got.unstamped()["result"], json!("unchanged"));
    }

    #[test]
    fn each_refusal_of_atm_libs_is_its_status_for_every_change() {
        for (refusal, status) in refusals() {
            for (method, path, body) in [
                ("POST", "/api/v2/workspaces", json!({"id": "home"})),
                ("PATCH", "/api/v2/workspaces/work", json!({"name": "W"})),
                ("DELETE", "/api/v2/workspaces/work", json!({})),
                (
                    "POST",
                    "/api/v2/workspaces/work/projects",
                    json!({"workspace": "default", "project": "p1"}),
                ),
                ("DELETE", "/api/v2/workspaces/work/projects/p1", json!({})),
            ] {
                let mut fake = Fake::with(FakeProject::default());
                fake.refuse = Some(refusal.clone());
                let (got, calls) = change(fake, method, path, body);
                assert_eq!(got.status, status, "{method} {path}: {refusal}");
                assert_eq!(got.json()["error"], json!(refusal.to_string()));
                assert_eq!(calls.len(), 1, "{method} {path}");
            }
        }
    }

    #[test]
    fn a_body_that_isnt_the_request_is_a_400_and_atm_lib_isnt_asked() {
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
        ] {
            let (got, calls) = change(
                Fake::with(FakeProject::default()),
                method,
                path,
                body.clone(),
            );
            assert_eq!(
                got.status,
                StatusCode::BAD_REQUEST,
                "{method} {path} {body}"
            );
            assert_eq!(calls, [], "{method} {path} {body}");
        }
    }

    #[test]
    fn a_method_a_resource_hasnt_is_a_405_and_a_resource_there_isnt_a_404() {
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
            let (got, calls) = change(Fake::with(FakeProject::default()), method, path, json!({}));
            assert_eq!(got.status, status, "{method} {path}");
            assert_eq!(calls, [], "{method} {path}");
        }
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

    #[test]
    fn a_search_that_finds_nothing_is_an_empty_object() {
        let (projects, _) = fake(
            ListingStamp::default(),
            Vec::new(),
            SearchResults::default(),
        )
        .projects();
        let work = projects.source.workspace("work").expect("work");
        assert_eq!(
            answer(get_search(work.as_ref(), "q=x")).unstamped(),
            json!({})
        );
    }
}
