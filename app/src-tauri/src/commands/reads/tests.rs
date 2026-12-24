//! The read commands, each called as the page calls it from a mock app whose state is an atm of memory parts: that
//! each answers atm-lib's answer for what it was asked (the REST route's body), a reload nothing while its tag still
//! holds, and each refusal as atm-lib's kind. What atm-lib answers (which documents, which tasks a filter keeps) is
//! atm-lib's and its tests'.

use atm_common::test_dir::TestDir;
use atm_common::{Collection, DocumentPath, ObjectId, TASK_DIR};
use atm_lib::FakeRepository;
use atm_lib::query::Filters;
use atm_lib::runtime::MemoryRuntime;
use atm_lib::workspaces::Member;
use serde_json::json;
use tauri::Manager;
use tauri::async_runtime::block_on;

use super::super::tests::{app_on, as_json, project_id, tasks_with, workspace_id};
use super::*;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

/// The project `p1` of `default`, keyed `APP`, with the tasks `APP-1` (in the sprint `S1`) and `APP-2`
fn tasks() -> atm_lib::MemoryStore {
    tasks_with(
        &json!([
            {"id": "APP-1", "name": "One", "status": "todo", "sprint": "S1"},
            {"id": "APP-2", "name": "Two", "status": "done"},
        ]),
        &json!({"project": "App", "key": "APP", "sprints": [{"id": "S1"}]}),
    )
}

/// A working copy of `docs/a.md` and the image `pixel.png`, with the commit `r1` holding `docs/a.md` as it was and
/// `docs/pic.gif`
fn repository() -> FakeRepository {
    let mut repo = FakeRepository::with_files(&[("docs/a.md", "# A\n\nNow.\n")]);
    repo.file("pixel.png").data = PNG.to_vec();
    repo.file("pixel.png").tracked = true;
    repo.commit(
        "r1",
        &[
            ("docs/a.md", b"# A at r1\n"),
            ("docs/pic.gif", b"GIF89a-rest"),
        ],
    );
    repo
}

/// An atm listing `p1`, outside version control
fn atm() -> MemoryRuntime {
    MemoryRuntime::of(tasks())
}

/// An atm listing `p1`, its version control `repo`
fn in_git(repo: &FakeRepository) -> MemoryRuntime {
    atm().with_vcs("p1", repo.handle())
}

/// `atm`'s project `p1`, as atm-lib has it
fn member(atm: &MemoryRuntime) -> Member {
    atm.workspaces()
        .workspace(&WorkspaceId::default_workspace())
        .and_then(|w| w.member(&project_id("p1")))
        .expect("p1")
}

fn default() -> WorkspaceId {
    WorkspaceId::default_workspace()
}

fn p1() -> ProjectId {
    project_id("p1")
}

/// A reload's answer had a body
fn body<T>(answer: ReloadAnswer<T>) -> T {
    answer.body.expect("a body")
}

#[test]
fn the_workspaces_are_atm_libs_summary() {
    let atm = atm().with_workspace("work");
    let app = app_on(&atm);
    assert_eq!(
        block_on(list_workspaces(app.state())),
        Ok(atm.workspaces().summary())
    );
}

/// A workspace's projects are its listing's; a reload with their tag has no body until the listing changes
#[test]
fn a_workspaces_projects_are_its_listing_and_a_reload_nothing_until_it_changes() {
    let atm = atm();
    let app = app_on(&atm);
    let first = block_on(list_projects(app.state(), default(), None)).expect("its projects");
    let listing = atm
        .workspaces()
        .workspace(&default())
        .expect("default")
        .listing()
        .projects();
    // Its remote projects beside them (ATM-1043): none here
    assert_eq!(
        first.body,
        Some(WorkspaceProjects {
            projects: listing,
            remote: vec![]
        })
    );
    let again = block_on(list_projects(
        app.state(),
        default(),
        Some(first.tag.clone()),
    ))
    .expect("its projects");
    assert_eq!((again.tag.as_str(), again.body), (first.tag.as_str(), None));
    // Another project listed is another tag
    let more = atm.listing("default", "p2", tasks());
    let other = app_on(&more);
    let changed = block_on(list_projects(
        other.state(),
        default(),
        Some(first.tag.clone()),
    ))
    .expect("its projects");
    assert_ne!(changed.tag, first.tag);
    assert!(changed.body.is_some());
}

#[test]
fn a_workspaces_members_are_its_files_list() {
    let atm = atm();
    let app = app_on(&atm);
    let members = atm
        .workspaces()
        .workspace(&default())
        .expect("default")
        .members();
    assert_eq!(
        block_on(workspace_members(app.state(), default())),
        Ok(WorkspaceMembers {
            members,
            remote: vec![]
        })
    );
}

/// A search is the workspace's, for the words given
#[test]
fn a_search_is_the_workspaces() {
    let atm = atm();
    let app = app_on(&atm);
    let found = atm
        .workspaces()
        .workspace(&default())
        .expect("default")
        .search("One");
    let answer = block_on(search(app.state(), default(), "One".into())).expect("found");
    assert_eq!(as_json(&answer), as_json(&found));
}

/// Each read of a workspace that isn't there, or of a project it doesn't list, is atm-lib's refusal
#[test]
fn a_workspace_or_project_that_isnt_there_is_not_found() {
    let atm = atm();
    let app = app_on(&atm);
    let gone = workspace_id("gone");
    let not_found = |result: Result<(), AppError>| matches!(result, Err(AppError::NotFound(_)));
    let state = || app.state::<AppState>();
    assert!(not_found(
        block_on(list_projects(state(), gone.clone(), None)).map(drop)
    ));
    assert!(not_found(
        block_on(workspace_members(state(), gone.clone())).map(drop)
    ));
    assert!(not_found(
        block_on(search(state(), gone, "x".into())).map(drop)
    ));
    let p9 = project_id("p9");
    assert!(not_found(
        block_on(project_tasks(
            state(),
            default(),
            p9.clone(),
            TaskFilters::default(),
            None
        ))
        .map(drop)
    ));
    assert!(not_found(
        block_on(project_stats(
            state(),
            default(),
            p9.clone(),
            None,
            None,
            None
        ))
        .map(drop)
    ));
    assert!(not_found(
        block_on(project_sync(state(), default(), p9.clone())).map(drop)
    ));
    assert!(not_found(
        block_on(project_tally(
            state(),
            default(),
            p9.clone(),
            TaskFilters::default()
        ))
        .map(drop)
    ));
    assert!(not_found(
        block_on(project_graph(state(), default(), p9.clone())).map(drop)
    ));
    assert!(not_found(
        block_on(project_sprints(state(), default(), p9.clone())).map(drop)
    ));
    assert!(not_found(
        block_on(project_releases(state(), default(), p9.clone())).map(drop)
    ));
    assert!(not_found(
        block_on(project_work(state(), default(), p9.clone())).map(drop)
    ));
    assert!(not_found(
        block_on(project_clashes(state(), default(), p9.clone())).map(drop)
    ));
    assert!(not_found(
        block_on(project_history(state(), default(), p9.clone())).map(drop)
    ));
    assert!(not_found(
        block_on(project_task(
            state(),
            default(),
            p9.clone(),
            "APP-1".into(),
            None
        ))
        .map(drop)
    ));
    assert!(not_found(
        block_on(claims(state(), default(), p9.clone(), None)).map(drop)
    ));
    assert!(not_found(
        block_on(worktrees(state(), default(), p9.clone(), None)).map(drop)
    ));
    assert!(not_found(
        block_on(project_documents(state(), default(), p9.clone(), None)).map(drop)
    ));
    assert!(not_found(
        block_on(project_reviews(
            state(),
            default(),
            p9.clone(),
            ReviewFilters::default()
        ))
        .map(drop)
    ));
    assert!(not_found(block_on(logo(state(), default(), p9)).map(drop)));
}

/// A project's tasks are atm-lib's for the filters; a reload nothing until the task data or the filters change
#[test]
fn a_projects_tasks_are_atm_libs_for_the_filters_and_a_reload_nothing_until_they_change() {
    let atm = atm();
    let app = app_on(&atm);
    let first = block_on(project_tasks(
        app.state(),
        default(),
        p1(),
        TaskFilters::default(),
        None,
    ))
    .expect("its tasks");
    let lib = member(&atm)
        .tasks(Collection::Tasks, &Filters::default())
        .expect("its tasks");
    assert_eq!(as_json(&first.body), as_json(&Some(lib)));
    let again = block_on(project_tasks(
        app.state(),
        default(),
        p1(),
        TaskFilters::default(),
        Some(first.tag.clone()),
    ))
    .expect("its tasks");
    assert!(again.body.is_none());
    // Other filters are another answer, under another tag
    let sprint = TaskFilters {
        sprint: vec!["S1".into()],
        ..TaskFilters::default()
    };
    let filtered = block_on(project_tasks(
        app.state(),
        default(),
        p1(),
        sprint.clone(),
        Some(first.tag.clone()),
    ))
    .expect("its tasks");
    assert_ne!(filtered.tag, first.tag);
    assert_eq!(
        as_json(&body(filtered)),
        as_json(
            &member(&atm)
                .tasks(Collection::Tasks, &sprint.try_into().expect("no search"))
                .expect("its tasks")
        )
    );
    // The inbox's items: another collection, under another tag
    let inbox = TaskFilters {
        collection: Collection::Inbox,
        ..TaskFilters::default()
    };
    let items = block_on(project_tasks(
        app.state(),
        default(),
        p1(),
        inbox.clone(),
        Some(first.tag.clone()),
    ))
    .expect("its items");
    assert_ne!(items.tag, first.tag);
    assert_eq!(
        as_json(&body(items)),
        as_json(
            &member(&atm)
                .tasks(Collection::Inbox, &inbox.try_into().expect("no search"))
                .expect("its items")
        )
    );
    // The task data changed: another tag
    atm.open("p1")
        .change(|work| {
            work.tasks().pop();
            Ok(())
        })
        .expect("a change");
    let changed = block_on(project_tasks(
        app.state(),
        default(),
        p1(),
        TaskFilters::default(),
        Some(first.tag.clone()),
    ))
    .expect("its tasks");
    assert_ne!(changed.tag, first.tag);
}

/// A filter naming no such sprint is atm-lib's refusal, as it refuses it
#[test]
fn a_filter_atm_lib_refuses_is_its_refusal() {
    let atm = atm();
    let app = app_on(&atm);
    let nowhere = TaskFilters {
        sprint: vec!["S9".into()],
        ..TaskFilters::default()
    };
    let refused = member(&atm)
        .tasks(
            Collection::Tasks,
            &nowhere.clone().try_into().expect("no search"),
        )
        .expect_err("no S9");
    assert_eq!(
        block_on(project_tasks(app.state(), default(), p1(), nowhere, None)).map(drop),
        Err(AppError::from(refused))
    );
    // A text that isn't a search, as atm-common refuses it (ATM-1214)
    let unsearchable = TaskFilters {
        search: Some("ATM-1166".into()),
        ..TaskFilters::default()
    };
    let refused = Filters::try_from(unsearchable.clone()).expect_err("not a search");
    assert_eq!(
        block_on(project_tasks(
            app.state(),
            default(),
            p1(),
            unsearchable,
            None
        ))
        .map(drop),
        Err(AppError::from(refused))
    );
}

/// Task data over the limit is refused before anything is worked out for it, whatever version the page has; at the
/// limit it is read
#[test]
fn task_data_too_large_is_refused_and_at_the_limit_read() {
    use atm_lib::workspaces::{MAX_SERVED_BYTES, StoreStamp};
    let found = member(&atm());
    let sized = |size: atm_common::ByteCount| Member {
        entry: found.entry.clone(),
        stamp: StoreStamp {
            size,
            ..found.stamp.clone()
        },
        runtime: found.runtime.clone(),
    };
    for size in [
        MAX_SERVED_BYTES.next(),
        atm_common::ByteCount::new(u64::MAX),
    ] {
        let refused = member_tasks(&sized(size), TaskFilters::default(), Some("\"any\""));
        assert!(matches!(refused, Err(AppError::TooLarge(_))), "{refused:?}");
    }
    let read = member_tasks(&sized(MAX_SERVED_BYTES), TaskFilters::default(), None);
    assert!(as_json(&body(read.expect("read")))["tasks"].is_array());
}

/// The stats are atm-lib's for the slice and the period, the page's milliseconds whole; a period ending before it
/// starts is refused, a time that isn't a number is no time, and an empty ID no task
#[test]
fn the_stats_are_atm_libs_for_the_slice_and_period() {
    let atm = atm();
    let app = app_on(&atm);
    let stats = |tasks: Option<Vec<String>>, from: Option<f64>, to: Option<f64>| {
        block_on(project_stats(app.state(), default(), p1(), tasks, from, to))
    };
    let lib = |tasks: Option<Vec<String>>, from: Option<i64>, to: Option<i64>| {
        member(&atm)
            .stats(&atm_lib::stats::StatsQuery {
                tasks: tasks.map(|t| t.into_iter().collect()),
                from,
                to,
            })
            .expect("stats")
    };
    assert_eq!(stats(None, None, None), Ok(lib(None, None, None)));
    assert_eq!(
        stats(
            Some(vec!["APP-1".into(), String::new()]),
            Some(1_000.7),
            Some(2_000.2)
        ),
        Ok(lib(Some(vec!["APP-1".into()]), Some(1_000), Some(2_000)))
    );
    assert_eq!(
        stats(None, Some(f64::NAN), Some(f64::INFINITY)),
        Ok(lib(None, None, None))
    );
    assert_eq!(
        stats(None, Some(2_000.0), Some(1_000.0)),
        Err(AppError::Invalid("to (1000) is before from (2000)".into()))
    );
}

/// The sync status is atm-lib's (ATM-1215): none for a store that doesn't sync
#[test]
fn the_sync_status_is_atm_libs() {
    let atm = atm();
    let app = app_on(&atm);
    let answer = block_on(project_sync(app.state(), default(), p1()));
    assert_eq!(answer, Ok(member(&atm).sync().expect("sync")));
    assert_eq!(answer.expect("sync").sync, None);
}

/// The tally is atm-lib's (ATM-1221), of the collection the filters name, with their facets (ATM-1234); a filter
/// naming no such sprint is refused
#[test]
fn the_tally_is_atm_libs_for_the_collection_and_filters_named() {
    let atm = atm();
    let app = app_on(&atm);
    for collection in [Collection::Tasks, Collection::Inbox] {
        let filters = TaskFilters {
            collection,
            type_: vec!["bug".into()],
            ..TaskFilters::default()
        };
        let lib = Filters::try_from(filters.clone()).expect("filters");
        let answer = block_on(project_tally(app.state(), default(), p1(), filters));
        assert_eq!(
            answer,
            Ok(member(&atm).tallies(collection, &lib).expect("tally")),
            "{collection:?}"
        );
    }
    let unknown = TaskFilters {
        sprint: vec!["Nope".into()],
        ..TaskFilters::default()
    };
    assert!(block_on(project_tally(app.state(), default(), p1(), unknown)).is_err());
}

/// The graph is atm-lib's (ATM-1224)
#[test]
fn the_graph_is_atm_libs() {
    let atm = atm();
    let app = app_on(&atm);
    let answer = block_on(project_graph(app.state(), default(), p1()));
    assert_eq!(answer, Ok(member(&atm).graph().expect("graph")));
}

/// The sprints and the releases are atm-lib's (ATM-1256)
#[test]
fn the_sprints_and_releases_are_atm_libs() {
    let atm = atm();
    let app = app_on(&atm);
    let sprints = block_on(project_sprints(app.state(), default(), p1()));
    assert_eq!(sprints, Ok(member(&atm).sprints().expect("sprints")));
    let releases = block_on(project_releases(app.state(), default(), p1()));
    assert_eq!(releases, Ok(member(&atm).releases().expect("releases")));
}

/// The history is atm-lib's (ATM-1232)
#[test]
fn the_history_is_atm_libs() {
    let atm = atm();
    let app = app_on(&atm);
    let answer = block_on(project_history(app.state(), default(), p1()));
    assert_eq!(answer, Ok(member(&atm).history().expect("history")));
}

/// The clashes are atm-lib's (ATM-1219)
#[test]
fn the_clashes_are_atm_libs() {
    let atm = atm();
    let app = app_on(&atm);
    let answer = block_on(project_clashes(app.state(), default(), p1()));
    assert_eq!(answer, Ok(member(&atm).clashes().expect("clashes")));
}

/// The agent work is atm-lib's (ATM-1231)
#[test]
fn the_work_is_atm_libs() {
    let atm = atm();
    let app = app_on(&atm);
    let answer = block_on(project_work(app.state(), default(), p1()));
    assert_eq!(answer, Ok(member(&atm).work().expect("work")));
}

/// A task's details are atm-lib's (ATM-1222), in the tasks unless the page names another collection; a key of no task
/// there is not found
#[test]
fn a_tasks_details_are_atm_libs_in_the_collection_named() {
    let atm = atm();
    let app = app_on(&atm);
    let read = |key: &str, named| {
        block_on(project_task(
            app.state(),
            default(),
            p1(),
            key.into(),
            named,
        ))
    };
    let answer = read("APP-1", None).expect("its details");
    let expected = member(&atm)
        .task_detail(Collection::Tasks, "APP-1")
        .expect("atm-lib's");
    assert_eq!(json!(answer), json!(expected));
    assert_eq!(json!(answer)["task"]["name"], "One");
    for (key, named) in [("APP-9", None), ("APP-1", Some(Collection::Inbox))] {
        assert!(
            matches!(read(key, named), Err(AppError::NotFound(_))),
            "{key} {named:?}"
        );
    }
}

/// The claims and the working copies are atm-lib's; a reload of each nothing while they are as they were
#[test]
fn the_claims_and_worktrees_are_atm_libs_and_a_reload_nothing_while_they_hold() {
    let atm = atm();
    let app = app_on(&atm);
    let held = block_on(claims(app.state(), default(), p1(), None)).expect("its claims");
    assert_eq!(
        held.body,
        Some(ClaimList {
            claims: member(&atm).claims()
        })
    );
    assert_eq!(
        as_json(&held.body),
        json!({"claims": member(&atm).claims()})
    );
    assert_eq!(
        block_on(claims(app.state(), default(), p1(), Some(held.tag.clone())))
            .expect("its claims")
            .body,
        None
    );
    let copies = block_on(worktrees(app.state(), default(), p1(), None)).expect("its worktrees");
    assert_eq!(
        as_json(&copies.body),
        json!({"worktrees": member(&atm).worktrees()})
    );
    assert_eq!(
        block_on(worktrees(
            app.state(),
            default(),
            p1(),
            Some(copies.tag.clone())
        ))
        .expect("its worktrees")
        .body,
        None
    );
    assert_ne!(held.tag, copies.tag, "each read's tag is its own");
}

/// A document is atm-lib's, from the working copy or as a commit has it; an empty `at` is the working copy
#[test]
fn a_document_is_atm_libs_from_the_working_copy_or_a_commit() {
    let repo = repository();
    let atm = in_git(&repo);
    let app = app_on(&atm);
    let path = DocumentPath::parse("docs/a.md").expect("a path");
    let r1: ObjectId = repo.names["r1"].clone();
    let read = |at: Option<String>| {
        block_on(document(
            app.state(),
            default(),
            p1(),
            "docs/a.md".into(),
            at,
        ))
    };
    let now = member(&atm).document(&path).expect("the document");
    assert_eq!(read(None), Ok(now.clone()));
    assert_eq!(read(Some(String::new())), Ok(now));
    assert_eq!(
        read(Some(r1.to_string())),
        Ok(member(&atm)
            .document_at(&path, &r1)
            .expect("the document at r1"))
    );
}

/// A path atm refuses, or a revision that isn't an object ID, is the request's fault; a document atm can't find is
/// atm-lib's refusal
#[test]
fn a_document_atm_refuses_is_its_refusal() {
    let repo = repository();
    let atm = in_git(&repo);
    let app = app_on(&atm);
    let read = |path: &str, at: Option<&str>| {
        block_on(document(
            app.state(),
            default(),
            p1(),
            path.into(),
            at.map(String::from),
        ))
    };
    assert!(matches!(read("../out.md", None), Err(AppError::Invalid(_))));
    assert!(matches!(
        read("docs/a.md", Some("r1")),
        Err(AppError::Invalid(_))
    ));
    let missing = DocumentPath::parse("docs/none.md").expect("a path");
    assert_eq!(
        read("docs/none.md", None),
        Err(AppError::from(
            member(&atm).document(&missing).expect_err("not there")
        ))
    );
}

/// A project's documents are atm-lib's for the words given, none given its first page
#[test]
fn a_projects_documents_are_atm_libs_for_the_words() {
    let repo = repository();
    let atm = in_git(&repo);
    let app = app_on(&atm);
    let listed = |q: &str| member(&atm).documents(q).expect("its documents");
    assert_eq!(
        block_on(project_documents(app.state(), default(), p1(), None)),
        Ok(listed(""))
    );
    assert_eq!(
        block_on(project_documents(
            app.state(),
            default(),
            p1(),
            Some("a".into())
        )),
        Ok(listed("a"))
    );
}

/// An image is its bytes and content type, from the working copy or a commit; a file that isn't one is atm-lib's
/// refusal
#[test]
fn an_image_is_its_bytes_and_type_from_the_working_copy_or_a_commit() {
    let repo = repository();
    let atm = in_git(&repo);
    let app = app_on(&atm);
    let read = |path: &str, at: Option<String>| {
        block_on(file(app.state(), default(), p1(), path.into(), at))
    };
    assert_eq!(
        read("pixel.png", None),
        Ok(FileData {
            content_type: "image/png".into(),
            data: PNG.to_vec(),
        })
    );
    let at = read("docs/pic.gif", Some(repo.names["r1"].to_string())).expect("the GIF at r1");
    assert_eq!(
        (at.content_type.as_str(), at.data.as_slice()),
        ("image/gif", b"GIF89a-rest".as_slice())
    );
    let not_an_image = DocumentPath::parse("docs/a.md").expect("a path");
    assert_eq!(
        read("docs/a.md", None),
        Err(AppError::from(
            member(&atm).image(&not_an_image).expect_err("not an image")
        ))
    );
    assert!(matches!(read("/abs.png", None), Err(AppError::Invalid(_))));
    assert!(matches!(
        read("pixel.png", Some("HEAD".into())),
        Err(AppError::Invalid(_))
    ));
}

/// A project's logo is its file's bytes and type; none without one
#[test]
fn a_logo_is_its_files_bytes_or_none() {
    let dir = TestDir::new();
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\"/>";
    for (name, meta) in [
        ("with", json!({"project": "App", "logo": "logo.svg"})),
        ("without", json!({"project": "Bare"})),
    ] {
        dir.with_file(
            &format!("{name}/{TASK_DIR}/tasks.json"),
            json!({"meta": meta, "tasks": []}).to_string(),
        );
    }
    dir.with_file("with/logo.svg", svg);
    let atm = MemoryRuntime::default()
        .listing_folder("default", "p1", &dir.path().join("with"))
        .listing_folder("default", "p2", &dir.path().join("without"));
    let app = app_on(&atm);
    assert_eq!(
        block_on(logo(app.state(), default(), p1())),
        Ok(Some(FileData {
            content_type: "image/svg+xml".into(),
            data: svg.as_bytes().to_vec(),
        }))
    );
    assert_eq!(
        block_on(logo(app.state(), default(), project_id("p2"))),
        Ok(None)
    );
}

/// A project's reviews are atm-lib's for the filters; a review that isn't there is atm-lib's refusal
#[test]
fn a_projects_reviews_are_atm_libs_and_one_not_there_its_refusal() {
    let repo = repository();
    let atm = in_git(&repo);
    let app = app_on(&atm);
    let listed = member(&atm)
        .reviews(&ReviewFilters::default().into())
        .expect("its reviews");
    assert_eq!(
        block_on(project_reviews(
            app.state(),
            default(),
            p1(),
            ReviewFilters::default()
        )),
        Ok(listed)
    );
    let missing = member(&atm)
        .review(&review_ref("CR-9"), None, None)
        .expect_err("no CR-9");
    assert_eq!(
        block_on(project_review(
            app.state(),
            default(),
            p1(),
            "CR-9".into(),
            None,
            None,
            None
        )),
        Err(AppError::from(missing))
    );
    // ATM-628: `live`, the working copy as an unsaved live view, nothing stored
    let unsaved = member(&atm).unsaved_live(None).expect("the working copy");
    let served = block_on(project_review(
        app.state(),
        default(),
        p1(),
        "live".into(),
        None,
        None,
        None,
    ))
    .expect("the unsaved view");
    assert_eq!(served.review, unsaved.review);
    assert_eq!(served.can, unsaved.can);
}
