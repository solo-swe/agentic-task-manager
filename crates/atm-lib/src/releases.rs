use atm_common::quote::quoted;
use atm_common::task::{Note, NoteKind};
use atm_common::{
    Date, Error, FieldChange, Instant, Kind, KindCounts, Release, ReleaseId, ReleaseState, Result,
    Sprint, SprintId, StatusId, Task, TaskId, TaskKey, TypeId, Vocabulary,
};
use atm_db::{Query, TaskPlace};
use serde::Serialize;

use crate::project::Project;
use crate::task_digest::{DigestEntry, TaskDigest};
use std::collections::HashMap;

/// How many of a release's done tasks are at each stage of delivery (DM-4.3), in order; a stage no task is at is left
/// out where it is served.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct StageCounts {
    /// Done, in no pull request yet.
    #[serde(skip_serializing_if = "is_zero")]
    pub done: usize,
    /// In a pull request not merged yet.
    #[serde(skip_serializing_if = "is_zero")]
    pub in_pr: usize,
    #[serde(skip_serializing_if = "is_zero")]
    pub merged: usize,
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's `skip_serializing_if` passes a reference"
)]
fn is_zero(n: &usize) -> bool {
    *n == 0
}

impl StageCounts {
    fn add(&mut self, stage: &str) {
        match stage {
            "in_pr" => self.in_pr += 1,
            "merged" => self.merged += 1,
            _ => self.done += 1,
        }
    }
}

/// A release as atm serves and prints it: its entry as the task file has it, then its state when the file leaves it to
/// the default (planned).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReleaseDetails {
    #[serde(flatten)]
    release: Release,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<ReleaseState>,
}

const _: () = {
    #[derive(Serialize, specta::Type)]
    #[serde(rename = "ReleaseDetails")]
    struct ServedReleaseDetails {
        #[serde(flatten)]
        release: Release,
        state: ReleaseState,
    }

    impl specta::Type for ReleaseDetails {
        fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
            <ServedReleaseDetails as specta::Type>::definition(types)
        }
    }
};

impl ReleaseDetails {
    /// What atm serves of `release`.
    #[must_use]
    pub fn of(release: Release) -> Self {
        let state = (!release.stores_state()).then(|| release.state());
        Self { release, state }
    }

    /// The release served.
    #[must_use]
    pub fn release(&self) -> &Release {
        &self.release
    }
}

/// A release as `atm release list` gives it: the release and its tasks (by effective release, both files), counted
/// by kind and, the done ones, by stage. `tasks` counts those whose status has a kind, as `by_kind` does.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReleaseOverview {
    #[serde(flatten)]
    pub release: ReleaseDetails,
    pub tasks: usize,
    pub by_kind: KindCounts,
    pub by_stage: StageCounts,
}

fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

fn find_release<'v>(vocab: &'v Vocabulary, id: &ReleaseId) -> Option<&'v Release> {
    vocab.find_release(id)
}

fn unknown_release(vocab: &Vocabulary, id: &ReleaseId) -> Error {
    let id = id.as_str();
    let ids: Vec<&str> = vocab.releases.iter().map(|r| r.id().as_str()).collect();
    let known = if ids.is_empty() {
        "none yet: atm release add <R>".to_string()
    } else {
        ids.join(", ")
    };
    Error::Invalid(format!("no release {}; the releases: {known}", quoted(id)))
}

fn release_overview(
    vocab: &Vocabulary,
    tasks: &[&Task],
    include_archived: bool,
) -> Vec<ReleaseOverview> {
    vocab
        .releases
        .iter()
        .filter(|r| include_archived || r.state() != ReleaseState::Archived)
        .map(|r| {
            let (mut by_kind, mut by_stage) = (KindCounts::default(), StageCounts::default());
            for task in tasks
                .iter()
                .filter(|t| vocab.effective_release(t) == Some(r.id()))
            {
                if let Some(kind) = task.kind(vocab) {
                    by_kind.add(kind);
                }
                if let Some(stage) = crate::query::task_stage(vocab, task) {
                    by_stage.add(stage);
                }
            }
            ReleaseOverview {
                release: ReleaseDetails::of(r.clone()),
                tasks: by_kind.total(),
                by_kind,
                by_stage,
            }
        })
        .collect()
}

fn every_place() -> Query {
    Query::new().in_places(&[TaskPlace::Working, TaskPlace::Archive])
}

/// `atm release list`: the releases in order with their tasks by kind and stage, and whether there are any at all.
///
/// # Errors
/// A task file that can't be read.
pub fn list_releases(
    project: &Project,
    include_archived: bool,
) -> Result<(Vec<ReleaseOverview>, bool)> {
    let data = project.data();
    let vocab = &data.vocabulary()?;
    let held = data.tasks(&every_place())?;
    let tasks: Vec<&Task> = held.iter().collect();
    Ok((
        release_overview(vocab, &tasks, include_archived),
        !vocab.releases.is_empty(),
    ))
}

/// What a person changes on a release, beside its ID: each field kept, set or removed (`atm release add` and `edit`'s
/// options).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReleaseEdit {
    /// What people call it.
    pub name: FieldChange<String>,
    /// The day it is planned for.
    pub target: FieldChange<Date>,
}

impl ReleaseEdit {
    fn apply(self, release: &mut Release) -> Vec<String> {
        let changes = [
            ("name", self.name.apply(|name| release.set_name(name))),
            (
                "target",
                self.target.apply(|target| release.set_target(target)),
            ),
        ];
        changes
            .into_iter()
            .filter(|(_, changed)| *changed)
            .map(|(name, _)| name.to_string())
            .collect()
    }
}

fn release_place(vocab: &Vocabulary, id: &ReleaseId) -> Result<usize> {
    vocab
        .releases
        .iter()
        .position(|r| r.id() == id)
        .ok_or_else(|| unknown_release(vocab, id))
}

fn store_releases(record: &mut atm_common::ProjectRecord, releases: &[Release]) -> Result<()> {
    record.set_releases(releases);
    Vocabulary::of_record(record)?;
    Ok(())
}

fn new_release(vocab: &Vocabulary, new_id: &ReleaseId, edit: &ReleaseEdit) -> Result<Release> {
    if find_release(vocab, new_id).is_some() {
        return Err(invalid(format!(
            "there is already a release {}",
            quoted(new_id.as_str())
        )));
    }
    let mut release = Release::planned(new_id.clone());
    edit.clone().apply(&mut release);
    Ok(release)
}

/// What `atm release add` added: the release, and the tasks its pull requests gave it.
#[derive(Debug, Clone)]
pub struct AddedRelease {
    /// The new release.
    pub release: Release,
    /// The tasks given to it, by ID (those with one).
    pub tasks: Vec<TaskId>,
}

fn take_pr_tasks(
    tasks: &mut [Task],
    number: i64,
    id: &ReleaseId,
    release: &mut Release,
) -> Vec<Option<TaskId>> {
    let mut own = Vec::new();
    for task in tasks {
        let Some(pr) = task
            .pull_request()
            .filter(|pr| pr.number() == number)
            .cloned()
        else {
            continue;
        };
        task.set_release(id);
        own.push(task.id().cloned());
        if let Some(url) = pr.url() {
            release.record_pull_request(number, Some(url));
        }
    }
    own
}

/// `atm release add`: a planned release, with its name and target (`edit`); with `prs` (pull request numbers) every
/// task of those PRs, in both files, goes into it; with `released_at` it shipped already.
///
/// # Errors
/// A malformed PR number, a release already there, a PR with no tasks.
pub fn add_release(
    project: &mut Project,
    new_id: &ReleaseId,
    edit: &ReleaseEdit,
    prs: &[i64],
    released_at: Option<Instant>,
) -> Result<AddedRelease> {
    if prs.iter().any(|n| *n <= 0) {
        return Err(invalid("--pr needs a pull request number"));
    }
    if prs.is_empty() {
        return project.decide_on(
            |p| p.settings_with(Vec::new()),
            |settings| {
                let vocab = Vocabulary::of_record(settings)?;
                let mut release = new_release(&vocab, new_id, edit)?;
                if let Some(at) = released_at {
                    release.release(at);
                }
                let mut releases = vocab.releases.clone();
                releases.push(release.clone());
                store_releases(settings, &releases)?;
                Ok(AddedRelease {
                    release,
                    tasks: Vec::new(),
                })
            },
        );
    }
    project.decide_with_archive(
        |project| {
            Ok((
                project.settings_with_every_task()?,
                project.data().archived_tasks()?,
            ))
        },
        |record, archived| {
            let vocab = Vocabulary::of_record(record)?;
            let mut release = new_release(&vocab, new_id, edit)?;
            let mut given = Vec::new();
            for number in prs {
                let mut own = Vec::new();
                own.extend(take_pr_tasks(
                    record.tasks_mut(),
                    *number,
                    new_id,
                    &mut release,
                ));
                own.extend(take_pr_tasks(archived, *number, new_id, &mut release));
                if own.is_empty() {
                    return Err(invalid(format!("no task is in pull request #{number}")));
                }
                given.extend(own.into_iter().flatten());
            }
            if let Some(at) = released_at {
                release.release(at);
            }
            let mut releases = vocab.releases.clone();
            releases.push(release.clone());
            store_releases(record, &releases)?;
            Ok(AddedRelease {
                release,
                tasks: given,
            })
        },
    )
}

/// `atm release edit`: a release's name or target, each kept, set or removed (`edit`). Returns the release and the
/// fields changed.
///
/// # Errors
/// An unknown release.
pub fn edit_release(
    project: &mut Project,
    id: &ReleaseId,
    edit: &ReleaseEdit,
) -> Result<(Release, Vec<String>)> {
    project.decide_on(
        |p| p.settings_with(Vec::new()),
        |settings| {
            let vocab = Vocabulary::of_record(settings)?;
            let at = release_place(&vocab, id)?;
            let mut releases = vocab.releases.clone();
            let changed = edit.clone().apply(&mut releases[at]);
            if !changed.is_empty() {
                store_releases(settings, &releases)?;
            }
            Ok((releases.swap_remove(at), changed))
        },
    )
}

/// What marking a release by hand did: the release after it, and its tasks that weren't merged.
#[derive(Debug, Clone)]
pub struct MarkedRelease {
    /// The release, released or planned.
    pub release: Release,
    /// Its tasks still open (to do, in progress, in review, blocked): marked released only with `force`.
    pub open: Vec<TaskId>,
    /// Its tasks done but not merged in a PR (a check with the user has no commit).
    pub unmerged: Vec<TaskId>,
}

/// How marking a release by hand changes it (T-527).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mark {
    /// Released on this day, or now.
    Released(Option<Date>),
    /// Planned again: its release date goes.
    Planned,
}

/// `atm release edit --released [DATE]` / `--planned` (T-527): a release shipped although `atm vcs pushed` can't see
/// it (a task with no commit, such as a check done with the user, keeps it planned), or back to planned. Its tasks
/// still open refuse the mark unless `force`; those done but not merged are only reported.
///
/// # Errors
/// An unknown release, a day that is no time (month 13), open tasks without `force`.
pub fn mark_release(
    project: &mut Project,
    id: &ReleaseId,
    mark: &Mark,
    force: bool,
) -> Result<MarkedRelease> {
    let when = match mark {
        Mark::Released(Some(date)) => {
            Some(Instant::parse(&format!("{date}T00:00:00Z")).ok_or_else(|| {
                invalid(format!(
                    "--released {}: use a date, YYYY-MM-DD",
                    quoted(date.as_str())
                ))
            })?)
        }
        Mark::Released(None) => Some(project.now()),
        Mark::Planned => None,
    };
    let archived = project.data().archived_tasks()?;
    project.decide_on(
        |p| p.settings_with(p.data().tasks(&atm_db::Query::new())?),
        |work| {
        let vocab = Vocabulary::of_record(work)?;
        let at = release_place(&vocab, id)?;
        let mut releases = vocab.releases.clone();
        let mut tasks: Vec<Task> = work.tasks().to_vec();
        tasks.extend(archived.iter().cloned());
        let mine: Vec<&Task> = tasks
            .iter()
            .filter(|t| vocab.effective_release(t) == Some(id))
            .collect();
        let open_tasks: Vec<&&Task> = mine.iter().filter(|t| !t.is_finished(&vocab)).collect();
        let open: Vec<TaskId> = open_tasks.iter().filter_map(|t| t.id().cloned()).collect();
        let unmerged: Vec<TaskId> = mine
            .iter()
            .filter(|t| t.kind(&vocab) == Some(Kind::Done))
            .filter(|t| !t.is_merged())
            .filter_map(|t| t.id().cloned())
            .collect();
        let release = &mut releases[at];
        match when {
            Some(when) => {
                if !open_tasks.is_empty() && !force {
                    let n = open_tasks.len();
                    let shown: Vec<String> = open_tasks
                        .iter()
                        .map(|t| t.id().map(ToString::to_string).unwrap_or_default())
                        .collect();
                    return Err(invalid(format!(
                        "{} {} still open in the release {}: finish {}, move {} to another release, or mark it with --force",
                        shown.join(", "),
                        if n == 1 { "is" } else { "are" },
                        quoted(id.as_str()),
                        if n == 1 { "it" } else { "them" },
                        if n == 1 { "it" } else { "them" },
                    )));
                }
                release.release(when);
            }
            None => release.plan_again(),
        }
        store_releases(work, &releases)?;
        Ok(MarkedRelease {
            release: releases.swap_remove(at),
            open: open.clone(),
            unmerged: unmerged.clone(),
        })
        },
    )
}

/// What a release's rename changed: its IDs, and how many tasks and sprints follow it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenamedRelease {
    /// Its ID before.
    pub from: ReleaseId,
    /// Its ID now.
    pub to: ReleaseId,
    /// The tasks in tasks.json whose own release it is.
    pub tasks: usize,
    /// The archived tasks whose own release it is.
    pub archived: usize,
    /// The sprints delivering to it.
    pub sprints: usize,
}

fn rename_tasks_release(list: &mut [Task], from: &ReleaseId, to: &ReleaseId) -> usize {
    let mut n = 0;
    for task in list {
        if task.rename_release(from, to) {
            n += 1;
        }
    }
    n
}

fn rename_sprints_release(sprints: &mut [Sprint], from: &ReleaseId, to: &ReleaseId) -> usize {
    let mut n = 0;
    for sprint in sprints
        .iter_mut()
        .filter(|s| s.release().is_some_and(|r| r == from))
    {
        sprint.set_release(Some(to.clone()));
        n += 1;
    }
    n
}

/// `atm release rename` (T-497): a release's ID; the tasks (in tasks.json and the archive) and the sprints that name it
/// follow. Its name, state and dates stay; a task's `updated_at` too, as the rename is the release's.
///
/// # Errors
/// An unknown release, a new ID that is another release's.
pub fn rename_release(
    project: &mut Project,
    id: &ReleaseId,
    new_id: &ReleaseId,
) -> Result<RenamedRelease> {
    let settings = project.data().vocabulary()?;
    let stored = release_place(&settings, id)
        .map_or_else(|_| id.clone(), |at| settings.releases[at].id().clone());
    let holding = atm_db::HeldValue::Release(stored);
    project.decide_with_archive(
        |project| {
            let data = project.data();
            let archived = data
                .archived_tasks()?
                .into_iter()
                .filter(|task| holding.held_by(task))
                .collect();
            Ok((
                project.settings_with(data.tasks_holding(&holding)?)?,
                archived,
            ))
        },
        |record, archived| {
            let vocab = Vocabulary::of_record(record)?;
            let at = release_place(&vocab, id)?;
            if new_id == id {
                return Err(invalid(format!(
                    "the release is already {}",
                    quoted(id.as_str())
                )));
            }
            if find_release(&vocab, new_id).is_some() {
                return Err(invalid(format!(
                    "there is already a release {}",
                    quoted(new_id.as_str())
                )));
            }
            let mut releases = vocab.releases.clone();
            let old_id = releases[at].id().clone();
            let kept_place = atm_common::manual_order::order_keeping_place(&releases, at);
            releases[at].set_manual_order(kept_place);
            releases[at].rename(new_id.clone());
            let tasks = rename_tasks_release(record.tasks_mut(), &old_id, new_id);
            let archived = rename_tasks_release(archived, &old_id, new_id);
            let mut delivering = vocab.sprints.clone();
            let sprints = rename_sprints_release(&mut delivering, id, new_id);
            if sprints > 0 {
                record.set_sprints(&delivering);
            }
            store_releases(record, &releases)?;
            Ok(RenamedRelease {
                from: old_id,
                to: new_id.clone(),
                tasks,
                archived,
                sprints,
            })
        },
    )
}

/// `atm release archive`: it leaves the open releases (`atm release list --all` shows it). Returns the release.
///
/// # Errors
/// An unknown release, or one archived already.
pub fn archive_release(project: &mut Project, id: &ReleaseId) -> Result<Release> {
    project.decide_on(
        |p| p.settings_with(Vec::new()),
        |settings| {
            let vocab = Vocabulary::of_record(settings)?;
            let at = release_place(&vocab, id)?;
            let mut releases = vocab.releases.clone();
            let release = &mut releases[at];
            if release.state() == ReleaseState::Archived {
                return Err(invalid(format!(
                    "the release {} is already archived",
                    quoted(release.id().as_str())
                )));
            }
            release.archive();
            settings.set_releases(&releases);
            Ok(releases.swap_remove(at))
        },
    )
}

pub(crate) fn outcome_of(task: &Task) -> Option<String> {
    task.notes()
        .rfind(|n| n.kind() == Some(NoteKind::Outcome))
        .and_then(Note::text)
        .map(String::from)
}

/// A done task in a release's notes. With task keys, its key too (ADR-007): the dashboard shows tasks by it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct NoteTask {
    pub id: Option<TaskId>,
    pub name: Option<String>,
    /// Its last outcome note.
    pub outcome: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<TaskKey>,
}

/// A task of a release not finished yet, as its notes list it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct UnfinishedTask {
    pub id: Option<TaskId>,
    pub name: Option<String>,
    pub status: Option<StatusId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<TaskKey>,
}

/// A release's done tasks of one type.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct NoteGroup {
    #[serde(rename = "type")]
    pub task_type: Option<TypeId>,
    /// The type's label: the project's, else its ID; none for the tasks without a type.
    pub label: Option<String>,
    pub tasks: Vec<NoteTask>,
}

/// A draft of a release's notes (§3.3): its done tasks grouped by type, in the project's order of types (types the
/// project doesn't define after them), and its tasks not finished yet.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct NoteDraft {
    pub groups: Vec<NoteGroup>,
    pub open: Vec<UnfinishedTask>,
}

/// What `atm release notes` gives: the release and the draft of its notes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReleaseNotes {
    pub release: ReleaseDetails,
    #[serde(flatten)]
    pub draft: NoteDraft,
}

/// `atm release notes`: a draft of the release's changes from its tasks (by effective release, both files).
///
/// # Errors
/// An unknown release, a task file that can't be read.
pub fn release_notes(project: &Project, id: &ReleaseId) -> Result<ReleaseNotes> {
    let data = project.data();
    let vocab = &data.vocabulary()?;
    let release = find_release(vocab, id).ok_or_else(|| unknown_release(vocab, id))?;
    let held = data.tasks(&every_place())?;
    let tasks: Vec<&Task> = held.iter().collect();
    Ok(ReleaseNotes {
        release: ReleaseDetails::of(release.clone()),
        draft: notes_of(vocab, &own_tasks(vocab, &tasks, id), &outcome_of),
    })
}

fn own_tasks<'t>(vocab: &Vocabulary, tasks: &[&'t Task], id: &ReleaseId) -> Vec<&'t Task> {
    tasks
        .iter()
        .copied()
        .filter(|t| vocab.effective_release(t) == Some(id))
        .collect()
}

fn notes_of(
    vocab: &Vocabulary,
    own: &[&Task],
    outcome: &dyn Fn(&Task) -> Option<String>,
) -> NoteDraft {
    let owned = |text: Option<&str>| text.map(String::from);
    let done: Vec<&Task> = own
        .iter()
        .copied()
        .filter(|t| t.kind(vocab) == Some(Kind::Done))
        .collect();
    let mut types: Vec<(Option<TypeId>, Option<String>)> = vocab
        .types
        .iter()
        .map(|t| (Some(t.id.clone()), Some(t.label.clone())))
        .collect();
    for task in &done {
        let own_type = task.task_type().cloned();
        if !types.iter().any(|(id, _)| *id == own_type) {
            let label = own_type.as_ref().map(ToString::to_string);
            types.push((own_type, label));
        }
    }
    let groups = types
        .into_iter()
        .filter_map(|(task_type, label)| {
            let tasks: Vec<NoteTask> = done
                .iter()
                .filter(|t| t.task_type() == task_type.as_ref())
                .map(|t| NoteTask {
                    id: t.id().cloned(),
                    name: owned(t.name()),
                    outcome: outcome(t),
                    key: t.key().cloned(),
                })
                .collect();
            (!tasks.is_empty()).then_some(NoteGroup {
                task_type,
                label,
                tasks,
            })
        })
        .collect();
    let open = own
        .iter()
        .filter(|t| !t.is_finished(vocab))
        .map(|t| UnfinishedTask {
            id: t.id().cloned(),
            name: owned(t.name()),
            status: t.status().cloned(),
            key: t.key().cloned(),
        })
        .collect();
    NoteDraft { groups, open }
}

/// A release as the dashboard shows it (ATM-720): its stored fields, the sprints that deliver to it, its tasks but the
/// skipped (`total`), how many of them are done and of those in a pull request and merged (by the task views' stage
/// rule), and its notes as `atm release notes` drafts them.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct ReleaseView {
    #[serde(flatten)]
    pub release: ReleaseDetails,
    pub sprints: Vec<SprintId>,
    pub total: usize,
    pub done: usize,
    pub in_pr: usize,
    pub merged: usize,
    /// Left out where only its figures are shown (the Kanban page's heading, ATM-1352).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = NoteDraft)]
    pub notes: Option<NoteDraft>,
}

impl ReleaseView {
    /// The same, without its notes.
    #[must_use]
    pub fn figures(self) -> Self {
        Self {
            notes: None,
            ..self
        }
    }
}

/// The releases route's answer (ATM-1256): every release as [`release_views`] gives them.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct ReleaseViews {
    pub releases: Vec<ReleaseView>,
}

/// The releases for the dashboard, every one in the project's order (archived ones too).
///
/// # Errors
/// A task file that can't be read.
pub fn release_views(project: &Project) -> Result<Vec<ReleaseView>> {
    release_views_of(project, &TaskDigest::read(project)?)
}

pub(crate) fn release_views_of(project: &Project, digest: &TaskDigest) -> Result<Vec<ReleaseView>> {
    let vocab = &project.data().vocabulary()?;
    let mut entries: Vec<&DigestEntry> = digest.tasks().collect();
    entries.sort_by_key(|t| (t.archived, t.task.number()));
    let mut by_release: HashMap<&ReleaseId, Vec<&Task>> = HashMap::new();
    for entry in &entries {
        if let Some(release) = &entry.release {
            by_release.entry(release).or_default().push(&entry.task);
        }
    }
    let outcomes: HashMap<&TaskId, &str> = entries
        .iter()
        .filter_map(|t| Some((t.id()?, t.outcome.as_deref()?)))
        .collect();
    let outcome = |t: &Task| -> Option<String> {
        t.id()
            .and_then(|id| outcomes.get(id))
            .map(|text| (*text).to_owned())
    };
    Ok(vocab
        .releases
        .iter()
        .map(|r| {
            let id = r.id();
            let own: &[&Task] = by_release.get(id).map_or(&[][..], Vec::as_slice);
            let counted: Vec<&&Task> = own
                .iter()
                .filter(|t| t.kind(vocab) != Some(Kind::Skipped))
                .collect();
            let stages: Vec<&str> = counted
                .iter()
                .filter_map(|t| crate::query::task_stage(vocab, t))
                .collect();
            ReleaseView {
                release: ReleaseDetails::of(r.clone()),
                sprints: vocab
                    .sprints
                    .iter()
                    .filter(|s| s.release() == Some(id))
                    .map(|s| s.id().clone())
                    .collect(),
                total: counted.len(),
                done: stages.len(),
                in_pr: stages.iter().filter(|s| **s == "in_pr").count(),
                merged: stages.iter().filter(|s| **s == "merged").count(),
                notes: Some(notes_of(vocab, own, &outcome)),
            }
        })
        .collect())
}

#[cfg(test)]
mod tests;
