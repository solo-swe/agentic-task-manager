use atm_common::document::{Document, DocumentList};
use atm_common::{Collection, DocumentPath, ObjectId, ProjectId, WorkspaceId};
use atm_lib::Workspaces;
use atm_lib::agent_work::AgentWork;
use atm_lib::clashes::ProjectClashes;
use atm_lib::list_page::{ListGrouping, ListPage, list_page};
use atm_lib::query::{Filters, TaskView};
use atm_lib::releases::ReleaseViews;
use atm_lib::review_pages::{ReviewFiles, ReviewList, ReviewPage};
use atm_lib::reviews::Annotations;
use atm_lib::snapshot::TaskSnapshot;
use atm_lib::sprints::SprintViews;
use atm_lib::stats::ProjectStats;
use atm_lib::sync_line::SyncAnswer;
use atm_lib::tally::TaskTallies;
use atm_lib::task_graph::TaskGraph;
use atm_lib::task_history::TaskHistory;
use atm_lib::undo::TaskChangesAnswer;
use atm_lib::workspaces::{
    ClaimList, Member, SearchResults, WorkspaceList, WorkspaceMembers, WorkspaceProjects,
    WorktreeList, too_large,
};
use tauri::State;

use super::reviews::review_ref;
use super::state::{AppError, AppState, FileData, ReloadAnswer, ReviewFilters, TaskFilters};

fn revision(at: Option<&str>) -> Result<Option<ObjectId>, AppError> {
    Ok(at
        .filter(|a| !a.is_empty())
        .map(ObjectId::parse)
        .transpose()?)
}

/// `GET /api/v2/workspaces`: the workspaces, how many projects each lists, and the one opened last.
#[must_use]
pub fn workspaces_of(workspaces: &Workspaces) -> WorkspaceList {
    workspaces.summary()
}

/// `GET /api/v2/workspaces/<w>/members` (ATM-844): its projects as its file lists them, each with `missing`, and its
/// remote ones (ATM-1053), for the Workspaces screen; it doesn't open the workspace or reach a machine.
///
/// # Errors
/// No such workspace.
pub fn members_of(workspaces: &Workspaces, w: &WorkspaceId) -> Result<WorkspaceMembers, AppError> {
    let workspace = workspaces.workspace(w)?;
    Ok(WorkspaceMembers {
        members: workspace.members(),
        remote: workspace.remote_members(),
    })
}

/// `GET /api/v2/workspaces/<w>/projects`: its projects with their summaries, worktrees and logos, for a reload
/// (ATM-768): none when `known` is still the tag of what the list depends on (the listing's stamp, as the route's
/// `ETag`), and then the list isn't worked out. Opening it records it as the last opened.
///
/// # Errors
/// No such workspace.
pub fn fresh_projects(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    known: Option<&str>,
) -> Result<ReloadAnswer<WorkspaceProjects>, AppError> {
    let found = workspaces.workspace(w)?;
    let _ = workspaces.opened(found.id());
    let listing = found.listing();
    ReloadAnswer::of(known, &listing.stamp, || {
        Ok(WorkspaceProjects {
            projects: listing.projects(),
            remote: listing.remote(),
        })
    })
}

/// `GET …/projects/<p>/tasks`, for a reload: the tasks of the filters' collection, none when its task data, its
/// archive, its inbox, the filters and the other projects its tasks name are as they were (the tasks route's `ETag`).
/// Task data too large is refused before anything else.
///
/// # Errors
/// No such workspace or project, task data too large, a filter naming no such sprint or release.
pub fn fresh_tasks(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
    filters: TaskFilters,
    known: Option<&str>,
) -> Result<ReloadAnswer<TaskSnapshot>, AppError> {
    member_tasks(&workspaces.workspace(w)?.member(p)?, filters, known)
}

fn member_tasks(
    member: &Member,
    filters: TaskFilters,
    known: Option<&str>,
) -> Result<ReloadAnswer<TaskSnapshot>, AppError> {
    let collection = filters.collection;
    if too_large(&member.stamp) {
        member.tasks(collection, &Filters::default())?;
    }
    let parts = (
        &member.stamp.tasks,
        filters.clone(),
        member.others_version(),
        member.copies_version(),
    );
    let filters = Filters::try_from(filters)?;
    ReloadAnswer::of(known, &parts, || Ok(member.tasks(collection, &filters)?))
}

/// `GET …/projects/<p>/claims`, for a reload: none when the claims store and the claims held now are as they were (an
/// expired lease is left out without the store changing).
///
/// # Errors
/// No such workspace or project.
pub fn fresh_claims(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
    known: Option<&str>,
) -> Result<ReloadAnswer<ClaimList>, AppError> {
    let member = workspaces.workspace(w)?.member(p)?;
    let held = member.claims();
    let parts = ("claims", &member.stamp.claims, held.clone());
    ReloadAnswer::of(known, &parts, || Ok(ClaimList { claims: held }))
}

/// `GET …/projects/<p>/worktrees`, for a reload: none when the working copies and the claims are as they were.
///
/// # Errors
/// No such workspace or project.
pub fn fresh_worktrees(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
    known: Option<&str>,
) -> Result<ReloadAnswer<WorktreeList>, AppError> {
    let member = workspaces.workspace(w)?.member(p)?;
    let parts = ("worktrees", &member.stamp.copies, &member.stamp.claims);
    ReloadAnswer::of(known, &parts, || {
        Ok(WorktreeList {
            worktrees: member.worktrees(),
        })
    })
}

/// `GET /api/v2/workspaces/<w>/search?q=`.
///
/// # Errors
/// No such workspace.
pub fn search_in(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    q: &str,
) -> Result<SearchResults, AppError> {
    Ok(workspaces.workspace(w)?.search(q))
}

/// `GET …/projects/<p>/stats` (ATM-722): the slice's IDs or keys (none, the whole project) and the period, in ms.
///
/// # Errors
/// No such workspace or project, task data too large, a period that ends before it starts.
pub fn stats_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
    tasks: Option<Vec<String>>,
    from: Option<f64>,
    to: Option<f64>,
) -> Result<ProjectStats, AppError> {
    #[allow(clippy::cast_possible_truncation)]
    let ms = |t: Option<f64>| t.filter(|v| v.is_finite()).map(|v| v as i64);
    let (from, to) = (ms(from), ms(to));
    if let (Some(f), Some(t)) = (from, to)
        && t < f
    {
        return Err(atm_common::Error::Invalid(format!("to ({t}) is before from ({f})")).into());
    }
    let query = atm_lib::stats::StatsQuery {
        tasks: tasks.map(|t| t.into_iter().filter(|id| !id.is_empty()).collect()),
        from,
        to,
    };
    Ok(workspaces.workspace(w)?.member(p)?.stats(&query)?)
}

/// `GET …/projects/<p>/sync` (ATM-1215): how the project's syncing has gone, none for a store that doesn't sync.
///
/// # Errors
/// No such workspace or project, or its store's record of its syncing can't be read.
pub fn sync_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
) -> Result<SyncAnswer, AppError> {
    Ok(workspaces.workspace(w)?.member(p)?.sync()?)
}

/// `GET …/projects/<p>/tally` (ATM-1221): the tasks of the collection `filters` name counted, the values its filters
/// offer, and the facets of `filters` (ATM-1234).
///
/// # Errors
/// No such workspace or project, task data over the limit, a filter naming no such sprint or release, or task data
/// that can't be read.
pub fn tally_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
    filters: TaskFilters,
) -> Result<TaskTallies, AppError> {
    let collection = filters.collection;
    Ok(workspaces
        .workspace(w)?
        .member(p)?
        .tallies(collection, &Filters::try_from(filters)?)?)
}

/// `GET …/projects/<p>/list`: the List tab in one answer, its groups' first pages `by` the grouping named, those of
/// `groups` (every one when empty).
///
/// # Errors
/// No such workspace, project or grouping, task data over the limit or that can't be read, or filters naming no such
/// sprint or release.
pub fn list_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
    filters: TaskFilters,
    by: &str,
    groups: &[String],
) -> Result<ListPage, AppError> {
    let by = ListGrouping::named(by)?;
    Ok(list_page(
        &workspaces.workspace(w)?.member(p)?,
        &Filters::try_from(filters)?,
        by,
        groups,
    )?)
}

/// `GET …/projects/<p>/graph` (ATM-1224): the project's tasks as the dependency graph draws them.
///
/// # Errors
/// No such workspace or project, task data over the limit, or task data that can't be read.
pub fn graph_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
) -> Result<TaskGraph, AppError> {
    Ok(workspaces.workspace(w)?.member(p)?.graph()?)
}

/// `GET …/projects/<p>/sprints` (ATM-1256): the project's sprints with their figures.
///
/// # Errors
/// No such workspace or project, task data over the limit, or task data that can't be read.
pub fn sprints_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
) -> Result<SprintViews, AppError> {
    Ok(workspaces.workspace(w)?.member(p)?.sprints()?)
}

/// `GET …/projects/<p>/releases` (ATM-1256): the project's releases with their figures and notes.
///
/// # Errors
/// No such workspace or project, task data over the limit, or task data that can't be read.
pub fn releases_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
) -> Result<ReleaseViews, AppError> {
    Ok(workspaces.workspace(w)?.member(p)?.releases()?)
}

/// `GET …/projects/<p>/work` (ATM-1231): the project's agent work as the Agents tab draws it.
///
/// # Errors
/// No such workspace or project, task data over the limit, or task data that can't be read.
pub fn work_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
) -> Result<AgentWork, AppError> {
    Ok(workspaces.workspace(w)?.member(p)?.work()?)
}

/// `GET …/projects/<p>/tasks/<key>` (ATM-1222): the view of the task of the project's `collection` that `key` names,
/// with the tasks it links.
///
/// # Errors
/// No such workspace, project or task, task data over the limit, or task data that can't be read.
pub fn task_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
    collection: Collection,
    key: &str,
) -> Result<TaskView, AppError> {
    Ok(workspaces
        .workspace(w)?
        .member(p)?
        .task_detail(collection, key)?)
}

const REVISIONS: u32 = 10;
const MAX_REVISIONS: u32 = 100;

/// `GET …/projects/<p>/tasks/<key>/changes?limit=` (ATM-1246): the working task's latest revisions and what an undo and
/// a redo of it would do.
///
/// # Errors
/// No such workspace, project or task; a limit outside 1 to 100.
pub fn task_changes_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
    collection: Collection,
    key: &str,
    limit: Option<u32>,
) -> Result<TaskChangesAnswer, AppError> {
    let limit = limit.unwrap_or(REVISIONS);
    let limit = std::num::NonZeroU32::new(limit)
        .filter(|n| n.get() <= MAX_REVISIONS)
        .ok_or_else(|| {
            atm_common::Error::Invalid(format!(
                "limit: a number from 1 to {MAX_REVISIONS}, not {limit}"
            ))
        })?;
    Ok(workspaces
        .workspace(w)?
        .member(p)?
        .task_changes(collection, key, limit)?)
}

/// `GET …/projects/<p>/documents?path=` (`&at=`: as a commit or tree has it, a review round's side).
///
/// # Errors
/// No such workspace or project; a path atm can't find.
pub fn document_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
    path: &DocumentPath,
    at: Option<&ObjectId>,
) -> Result<Document, AppError> {
    let member = workspaces.workspace(w)?.member(p)?;
    Ok(match at {
        Some(revision) => member.document_at(path, revision)?,
        None => member.document(path)?,
    })
}

/// `GET …/projects/<p>/documents` without a path (`?q=`): its documents, its submodules, and how many more past the
/// cap (ATM-765).
///
/// # Errors
/// No such workspace or project; a query longer than 200 characters.
pub fn documents_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
    q: &str,
) -> Result<DocumentList, AppError> {
    Ok(workspaces.workspace(w)?.member(p)?.documents(q)?)
}

/// `GET …/projects/<p>/reviews`: its reviews the filters keep, which need the user.
///
/// # Errors
/// No such workspace or project; a status that isn't one; reviews that can't be read.
pub fn reviews_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
    filters: ReviewFilters,
) -> Result<ReviewList, AppError> {
    let member = workspaces.workspace(w)?.member(p)?;
    Ok(member.reviews(&filters.into())?)
}

/// `GET …/projects/<p>/reviews/<CR>?round=&against=`: a review's page for one view.
///
/// # Errors
/// No such workspace, project, review or round; a round's tree that can't be had here.
pub fn review_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
    review: &str,
    round: Option<u32>,
    against: Option<u32>,
) -> Result<ReviewPage, AppError> {
    let member = workspaces.workspace(w)?.member(p)?;
    Ok(member.review(&review_ref(review), round, against)?)
}

/// `GET …/projects/<p>/reviews/<CR>/files?round=&against=&path=…`: the files at `paths` of a review's view, with their
/// patches, as the user.
///
/// # Errors
/// No such workspace, project, review or round; as [`atm_lib::review_pages::review_files`].
pub fn review_files_of(
    workspaces: &Workspaces,
    (w, p): (&WorkspaceId, &ProjectId),
    review: &str,
    view: (Option<u32>, Option<u32>),
    paths: &[String],
) -> Result<ReviewFiles, AppError> {
    let member = workspaces.workspace(w)?.member(p)?;
    Ok(member.review_files(&review_ref(review), view, paths)?)
}

/// `GET …/projects/<p>/annotations?path=&at=&lines=` (ATM-1133): what is behind the file's lines, `lines` in full, else
/// each at a glance; as the user.
///
/// # Errors
/// No such workspace or project; as [`atm_lib::reviews::annotations`].
pub fn annotations_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
    path: &str,
    at: Option<&str>,
    lines: Option<&str>,
) -> Result<Annotations, AppError> {
    let member = workspaces.workspace(w)?.member(p)?;
    Ok(member.annotations(path, at, lines)?)
}

/// `GET …/projects/<p>/files?path=` (`&at=`: as a commit or tree has it, a review's image file's side, ATM-689).
///
/// # Errors
/// As [`document_of`], and a file that isn't an image.
pub fn file_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
    path: &DocumentPath,
    at: Option<&ObjectId>,
) -> Result<FileData, AppError> {
    let member = workspaces.workspace(w)?.member(p)?;
    let (data, content_type) = match at {
        Some(revision) => member.image_at(path, revision)?,
        None => member.image(path)?,
    };
    Ok(FileData {
        content_type: content_type.into(),
        data,
    })
}

/// `GET …/projects/<p>/logo`: none without one.
///
/// # Errors
/// No such workspace or project; a logo that can't be read.
pub fn logo_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
) -> Result<Option<FileData>, AppError> {
    let Some((file, content_type)) = workspaces.workspace(w)?.member(p)?.logo() else {
        return Ok(None);
    };
    let data = std::fs::read(&file)?;
    Ok(Some(FileData {
        content_type: content_type.into(),
        data,
    }))
}

/// atm's version.
#[tauri::command]
#[specta::specta]
#[must_use]
pub fn version() -> String {
    atm_common::VERSION.to_string()
}

/// The checkout the app was built from, a build of a branch ([`crate::CHECKOUT`]): the page shows it beside the
/// version; none for a release.
#[tauri::command]
#[specta::specta]
#[must_use]
pub fn checkout() -> Option<String> {
    crate::CHECKOUT.map(str::to_owned)
}

/// The workspaces, how many projects each lists, and the one opened last.
///
/// # Errors
/// None: a `Result`, as every async command with state is.
#[tauri::command]
#[specta::specta]
pub async fn list_workspaces(state: State<'_, AppState>) -> Result<WorkspaceList, AppError> {
    Ok(workspaces_of(&state.workspaces))
}

/// A workspace's projects, with their summaries; it becomes the last opened. `known`: the tag the page last got, so
/// an unchanged list comes back without its body (ATM-768).
///
/// # Errors
/// No such workspace.
#[tauri::command]
#[specta::specta]
pub async fn list_projects(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    known: Option<String>,
) -> Result<ReloadAnswer<WorkspaceProjects>, AppError> {
    fresh_projects(&state.workspaces, &workspace, known.as_deref())
}

/// A workspace's projects as its file lists them (ATM-844), without opening it.
///
/// # Errors
/// No such workspace.
#[tauri::command]
#[specta::specta]
pub async fn workspace_members(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
) -> Result<WorkspaceMembers, AppError> {
    members_of(&state.workspaces, &workspace)
}

/// Search a workspace's projects' tasks.
///
/// # Errors
/// No such workspace.
#[tauri::command]
#[specta::specta]
pub async fn search(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    q: String,
) -> Result<SearchResults, AppError> {
    search_in(&state.workspaces, &workspace, &q)
}

/// A project's tasks, with what atm derives for them; without them when `known` is still their tag.
///
/// # Errors
/// No such workspace or project, task data too large, a filter naming no such sprint or release.
#[tauri::command]
#[specta::specta]
pub async fn project_tasks(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    filters: TaskFilters,
    known: Option<String>,
) -> Result<ReloadAnswer<TaskSnapshot>, AppError> {
    fresh_tasks(
        &state.workspaces,
        &workspace,
        &project,
        filters,
        known.as_deref(),
    )
}

/// A project's stats, progress and forecast for a slice of its tasks and a period (ATM-722).
///
/// # Errors
/// As [`stats_of`].
#[tauri::command]
#[specta::specta]
pub async fn project_stats(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    tasks: Option<Vec<String>>,
    from: Option<f64>,
    to: Option<f64>,
) -> Result<ProjectStats, AppError> {
    stats_of(&state.workspaces, &workspace, &project, tasks, from, to)
}

/// How a project's syncing has gone, for the sync line (ATM-1215).
///
/// # Errors
/// As [`sync_of`].
#[tauri::command]
#[specta::specta]
pub async fn project_sync(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
) -> Result<SyncAnswer, AppError> {
    sync_of(&state.workspaces, &workspace, &project)
}

/// A project's tasks counted and the values its filters offer, for the header, scope bar and filters (ATM-1221), with
/// the facets of the page's filters (ATM-1234): of the collection they name, the tasks when not given.
///
/// # Errors
/// As [`tally_of`].
#[tauri::command]
#[specta::specta]
pub async fn project_tally(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    filters: TaskFilters,
) -> Result<TaskTallies, AppError> {
    tally_of(&state.workspaces, &workspace, &project, filters)
}

/// A project's List tab in one answer: its heading and its groups' first pages, grouped `by` a sprint, label,
/// component or none, those of `groups` (every one when none).
///
/// # Errors
/// As [`list_of`].
#[tauri::command]
#[specta::specta]
pub async fn project_list(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    filters: TaskFilters,
    by: String,
    groups: Option<Vec<String>>,
) -> Result<ListPage, AppError> {
    list_of(
        &state.workspaces,
        &workspace,
        &project,
        filters,
        &by,
        &groups.unwrap_or_default(),
    )
}

/// A project's tasks as the dependency graph draws them (ATM-1224).
///
/// # Errors
/// As [`graph_of`].
#[tauri::command]
#[specta::specta]
pub async fn project_graph(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
) -> Result<TaskGraph, AppError> {
    graph_of(&state.workspaces, &workspace, &project)
}

/// A project's sprints with their figures (ATM-1256).
///
/// # Errors
/// As [`sprints_of`].
#[tauri::command]
#[specta::specta]
pub async fn project_sprints(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
) -> Result<SprintViews, AppError> {
    sprints_of(&state.workspaces, &workspace, &project)
}

/// A project's releases with their figures and notes (ATM-1256).
///
/// # Errors
/// As [`releases_of`].
#[tauri::command]
#[specta::specta]
pub async fn project_releases(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
) -> Result<ReleaseViews, AppError> {
    releases_of(&state.workspaces, &workspace, &project)
}

/// A project's tasks as the progress tab and the activity chart read them (ATM-1232).
///
/// # Errors
/// As [`history_of`].
#[tauri::command]
#[specta::specta]
pub async fn project_history(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
) -> Result<TaskHistory, AppError> {
    history_of(&state.workspaces, &workspace, &project)
}

/// `GET …/projects/<p>/history` (ATM-1232).
///
/// # Errors
/// No such workspace or project, task data over the limit, or task data that can't be read.
pub fn history_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
) -> Result<TaskHistory, AppError> {
    Ok(workspaces.workspace(w)?.member(p)?.history()?)
}

/// A project's tasks' clashes for a person to settle (ATM-1219): `GET …/projects/<p>/clashes`.
///
/// # Errors
/// No such workspace or project, or its store can't be read.
#[tauri::command]
#[specta::specta]
pub async fn project_clashes(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
) -> Result<ProjectClashes, AppError> {
    clashes_of(&state.workspaces, &workspace, &project)
}

/// `GET …/projects/<p>/clashes` (ATM-1219).
///
/// # Errors
/// As [`project_clashes`].
pub fn clashes_of(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
) -> Result<ProjectClashes, AppError> {
    Ok(workspaces.workspace(w)?.member(p)?.clashes()?)
}

/// A project's agent work as the Agents tab draws it (ATM-1231).
///
/// # Errors
/// As [`work_of`].
#[tauri::command]
#[specta::specta]
pub async fn project_work(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
) -> Result<AgentWork, AppError> {
    work_of(&state.workspaces, &workspace, &project)
}

/// The task of a project's `collection` (the tasks when not given) that `key` names, with the tasks it links: the
/// details' read (ATM-1222).
///
/// # Errors
/// As [`task_of`].
#[tauri::command]
#[specta::specta]
pub async fn project_task(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    key: String,
    collection: Option<Collection>,
) -> Result<TaskView, AppError> {
    task_of(
        &state.workspaces,
        &workspace,
        &project,
        collection.unwrap_or_default(),
        &key,
    )
}

/// A working task's latest revisions and what an undo and a redo of it would do (ATM-1246): the details' history.
///
/// # Errors
/// As [`task_changes_of`].
#[tauri::command]
#[specta::specta]
pub async fn task_changes(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    key: String,
    collection: Option<Collection>,
    limit: Option<u32>,
) -> Result<TaskChangesAnswer, AppError> {
    task_changes_of(
        &state.workspaces,
        &workspace,
        &project,
        collection.unwrap_or_default(),
        &key,
        limit,
    )
}

/// A project's live claims; none when `known` is still their tag.
///
/// # Errors
/// No such workspace or project.
#[tauri::command]
#[specta::specta]
pub async fn claims(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    known: Option<String>,
) -> Result<ReloadAnswer<ClaimList>, AppError> {
    fresh_claims(&state.workspaces, &workspace, &project, known.as_deref())
}

/// A project's working copies; none when `known` is still their tag.
///
/// # Errors
/// No such workspace or project.
#[tauri::command]
#[specta::specta]
pub async fn worktrees(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    known: Option<String>,
) -> Result<ReloadAnswer<WorktreeList>, AppError> {
    fresh_worktrees(&state.workspaces, &workspace, &project, known.as_deref())
}

/// A document of a project, as the viewer shows it: from the working copy, or `at` a commit or tree.
///
/// # Errors
/// As [`document_of`]; a path atm refuses, or a revision that isn't one.
#[tauri::command]
#[specta::specta]
pub async fn document(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    path: String,
    at: Option<String>,
) -> Result<Document, AppError> {
    let path = DocumentPath::parse(&path)?;
    let at = revision(at.as_deref())?;
    document_of(&state.workspaces, &workspace, &project, &path, at.as_ref())
}

/// A project's documents, for the Documents page (ATM-765): those `q` names (titles and paths), at most 500.
///
/// # Errors
/// As [`documents_of`].
#[tauri::command]
#[specta::specta]
pub async fn project_documents(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    q: Option<String>,
) -> Result<DocumentList, AppError> {
    documents_of(
        &state.workspaces,
        &workspace,
        &project,
        q.as_deref().unwrap_or_default(),
    )
}

/// A project's reviews, for the reviews page.
///
/// # Errors
/// As [`reviews_of`].
#[tauri::command]
#[specta::specta]
pub async fn project_reviews(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    filters: ReviewFilters,
) -> Result<ReviewList, AppError> {
    reviews_of(&state.workspaces, &workspace, &project, filters)
}

/// A review's page, for one view of it; `live`, the working copy against `base` (else `HEAD`) as an unsaved live view
/// (ATM-628), nothing stored.
///
/// # Errors
/// As [`review_of`]; for `live`, as [`atm_lib::review_pages::unsaved_live_page`].
#[tauri::command]
#[specta::specta]
pub async fn project_review(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    review: String,
    round: Option<u32>,
    against: Option<u32>,
    base: Option<String>,
) -> Result<ReviewPage, AppError> {
    if review == atm_lib::review_pages::UNSAVED_LIVE {
        let member = state.workspaces.workspace(&workspace)?.member(&project)?;
        return Ok(member.unsaved_live(base.as_deref())?);
    }
    review_of(
        &state.workspaces,
        &workspace,
        &project,
        &review,
        round,
        against,
    )
}

/// The files at `paths` of a review's view, with their patches: those its page's first answer left without one.
///
/// # Errors
/// As [`review_files_of`].
#[tauri::command]
#[specta::specta]
pub async fn project_review_files(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    review: String,
    round: Option<u32>,
    against: Option<u32>,
    paths: Vec<String>,
) -> Result<ReviewFiles, AppError> {
    review_files_of(
        &state.workspaces,
        (&workspace, &project),
        &review,
        (round, against),
        &paths,
    )
}

/// What is behind a file's lines (ATM-1133): `lines` (`<line>` or `<first>-<last>`) in full, else each at a glance; as
/// the commit `at` (a full object ID) has the file, else the working copy.
///
/// # Errors
/// As [`annotations_of`].
#[tauri::command]
#[specta::specta]
pub async fn project_annotations(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    path: String,
    at: Option<String>,
    lines: Option<String>,
) -> Result<Annotations, AppError> {
    annotations_of(
        &state.workspaces,
        &workspace,
        &project,
        &path,
        at.as_deref(),
        lines.as_deref(),
    )
}

/// An image of a project (`at`: as a commit or tree has it).
///
/// # Errors
/// As [`file_of`]; a path atm refuses, or a revision that isn't one.
#[tauri::command]
#[specta::specta]
pub async fn file(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    path: String,
    at: Option<String>,
) -> Result<FileData, AppError> {
    let path = DocumentPath::parse(&path)?;
    let at = revision(at.as_deref())?;
    file_of(&state.workspaces, &workspace, &project, &path, at.as_ref())
}

/// A project's logo, if it has one.
///
/// # Errors
/// As [`logo_of`].
#[tauri::command]
#[specta::specta]
pub async fn logo(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
) -> Result<Option<FileData>, AppError> {
    logo_of(&state.workspaces, &workspace, &project)
}

#[cfg(test)]
mod tests;
