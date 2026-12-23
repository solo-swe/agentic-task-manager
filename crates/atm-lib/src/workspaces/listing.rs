//! A workspace's projects as the dashboard lists them (each one's summary, worktrees and logo, the summaries kept
//! until what they are made from changes), read side by side, and search across them.

use std::path::PathBuf;

use atm_common::{
    FileStamp, Instant, Machine, MachineGroup, MachineId, MachineOs, ProjectEntry, ProjectId,
    ProjectKey, ProjectUid, RemoteEntryKind, Revision, TaskId, WorkspaceId,
};
use serde::{Serialize, Serializer};

use super::workspace::{ProjectStamp, too_large};
use super::{SEARCH_QUERY_CAP, SEARCH_RESULTS_CAP, Workspace};
use crate::foreign::{self, ProjectVersions};
use crate::summary::{ProjectSummary, project_summary};
use crate::worktrees::{WorkingCopy, working_copies};

/// A project's summary, and what it was worked out from: the project's stamp, and the other projects its tasks
/// depend on, by ID, with their [`foreign::version`].
pub(super) struct SummaryRecord {
    stamp: SummaryStamp,
    others: Vec<ProjectUid>,
    version: ProjectVersions,
    /// None: the project couldn't be read.
    summary: Option<ProjectSummary>,
}

/// A project as the dashboard's project list shows it.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct ProjectListEntry {
    pub id: Option<ProjectId>,
    pub name: Option<String>,
    pub path: String,
    /// Whether it can't be read (its folder gone, its task data broken): then it has no summary, worktrees or logo.
    pub missing: bool,
    pub summary: Option<ProjectSummary>,
    pub worktrees: Vec<WorkingCopy>,
    /// Its logo's route, relative to the dashboard, like the project's files.
    pub logo: Option<String>,
}

impl ProjectListEntry {
    /// The name it is shown by: its short name (`meta.key`), else its name, else its ID.
    #[must_use]
    pub fn shown_name(&self) -> &str {
        self.summary
            .as_ref()
            .and_then(|s| s.key.as_ref().map(ProjectKey::as_str))
            .or(self.name.as_deref())
            .or(self.id.as_ref().map(ProjectId::as_str))
            .unwrap_or_default()
    }
}

/// A workspace's projects as the dashboard lists them (`GET …/<w>/projects`, the app's `list_projects`): its own, and
/// its remote ones (ATM-1043), which the server only lists.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct WorkspaceProjects {
    pub projects: Vec<ProjectListEntry>,
    pub remote: Vec<RemoteListEntry>,
}

/// A workspace's projects as its file lists them (`GET …/<w>/members`, ATM-844), its remote ones too (ATM-1053),
/// without opening it.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct WorkspaceMembers {
    pub members: Vec<atm_common::workspace_record::ListedProject>,
    pub remote: Vec<RemoteListEntry>,
}

/// A remote project a workspace lists (ATM-1043), as a dashboard `atm serve` serves shows it: on its machine, to open in
/// the app, as the server connects to no other machine (docs/remote-projects-design.md §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct RemoteListEntry {
    pub machine: MachineId,
    /// The machine as the user calls it: its ID when it isn't listed
    pub machine_name: String,
    /// The system it runs, as its connection last said (ATM-1092: its header's icon); left out until it said
    #[serde(skip_serializing_if = "Option::is_none")]
    pub machine_os: Option<MachineOs>,
    /// The machine's own workspace the entry is in
    pub workspace: WorkspaceId,
    /// Every project of that workspace, rather than one
    pub all: bool,
    /// The project's ID and name there, as it last answered; none for all of a workspace's
    pub id: Option<ProjectId>,
    pub name: Option<String>,
}

/// A workspace's remote entries as listed (`machines`, a group per machine), each named by its machine's name in
/// `machines` (the user's machines); an entry this atm can't use (a newer atm's kind) left out.
#[must_use]
pub fn remote_entries(groups: &[MachineGroup], machines: &[Machine]) -> Vec<RemoteListEntry> {
    groups
        .iter()
        .flat_map(|group| {
            let listed = machines.iter().find(|m| m.id() == group.machine());
            let machine_name =
                listed.map_or_else(|| group.machine().to_string(), |m| m.name().to_string());
            let machine_os = listed.and_then(Machine::os);
            group.entries().iter().filter_map(move |entry| {
                let all = matches!(entry.kind()?, RemoteEntryKind::All);
                Some(RemoteListEntry {
                    machine: group.machine().clone(),
                    machine_name: machine_name.clone(),
                    machine_os,
                    workspace: entry.workspace(),
                    all,
                    id: entry.id().cloned().filter(|_| !all),
                    name: entry.name().map(String::from).filter(|_| !all),
                })
            })
        })
        .collect()
}

/// The IDs of the tasks a search found, by project, in the workspace's order; served as an object. A project listed
/// without an ID can't be named there, so isn't searched.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchResults(pub Vec<(ProjectId, Vec<TaskId>)>);

impl SearchResults {
    /// Whether it found nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Serialize for SearchResults {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(project, ids)| (project, ids)))
    }
}

// Its TypeScript type: the object it is served as, each project's ID to the IDs of the tasks found there
const _: () = {
    #[derive(Serialize, specta::Type)]
    #[serde(rename = "SearchResults")]
    struct ServedSearchResults(std::collections::HashMap<String, Vec<TaskId>>);

    impl specta::Type for SearchResults {
        fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
            <ServedSearchResults as specta::Type>::definition(types)
        }
    }
};

/// A workspace's projects as the dashboard lists them, read once: what the list depends on (`stamp`, for an `ETag`)
/// and, computed only when asked, the list itself.
pub struct Listing<'a> {
    workspace: &'a Workspace,
    entries: Vec<ProjectEntry>,
    stamps: Vec<Option<SummaryStamp>>,
    trees: Vec<Vec<WorkingCopy>>,
    logos: Vec<Option<(PathBuf, &'static str)>>,
    /// What the list depends on
    pub stamp: ListingStamp,
}

impl Listing<'_> {
    /// Each project, in the workspace's order.
    #[must_use]
    pub fn projects(&self) -> Vec<ProjectListEntry> {
        // The summaries side by side (ATM-776): a cold start works out every project's, the slowest alone the wait
        let indices: Vec<usize> = (0..self.entries.len()).collect();
        let summaries = par_map(&indices, |&i| {
            self.stamps[i]
                .as_ref()
                .and_then(|s| self.workspace.summary(&self.entries[i], s))
        });
        self.entries
            .iter()
            .zip(summaries)
            .zip(self.trees.iter().zip(&self.logos))
            .map(|((entry, summary), (tree, logo))| {
                let shown = summary.is_some();
                ProjectListEntry {
                    id: entry.id().cloned(),
                    name: entry.name().map(String::from),
                    path: entry.path().to_string(),
                    missing: !shown,
                    summary,
                    worktrees: if shown { tree.clone() } else { Vec::new() },
                    // A new one shows as a new ETag
                    logo: entry
                        .id()
                        .filter(|_| logo.is_some() && shown)
                        .map(|id| self.workspace.logo_route(id)),
                }
            })
            .collect()
    }

    /// Its remote projects, in the workspace's order, each with its machine's name (ATM-1043).
    #[must_use]
    pub fn remote(&self) -> Vec<RemoteListEntry> {
        self.stamp.remote.clone()
    }
}

/// `f` of each of `items`, in their order, worked out on as many threads as the machine runs at once (ATM-776: a
/// workspace's projects are read side by side, not one after another). One item, or one core: on this thread.
pub(crate) fn par_map<T: Sync, U: Send>(items: &[T], f: impl Fn(&T) -> U + Sync) -> Vec<U> {
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    if items.len() < 2 || threads < 2 {
        return items.iter().map(f).collect();
    }
    let size = items.len().div_ceil(threads);
    let f = &f;
    std::thread::scope(|scope| {
        let parts: Vec<_> = items
            .chunks(size)
            .map(|part| scope.spawn(move || part.iter().map(f).collect::<Vec<U>>()))
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    })
}

/// What a project's summary is worked out from, but the other projects its tasks name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SummaryStamp {
    pub tasks: Option<Revision>,
    pub claims: Option<Revision>,
    /// The day, `YYYY-MM-DD`: the completions count by day
    pub day: String,
    /// What is checked out: the branch is on the card
    pub head: Option<Revision>,
    pub reviews: Option<Revision>,
    /// Its open items are counted (ATM-761)
    pub inbox: Option<Revision>,
}

/// What the summary of the project made of `stamp` depends on, on the day of `now`.
fn summary_stamp(stamp: &ProjectStamp, now: Instant) -> SummaryStamp {
    SummaryStamp {
        tasks: stamp.store.tasks.clone(),
        claims: stamp.store.claims.clone(),
        day: now.date(),
        head: stamp.store.head.clone(),
        reviews: stamp.reviews.clone(),
        inbox: stamp.store.inbox.clone(),
    }
}

/// What a workspace's project list depends on, for its `ETag`: the workspace's file, and per project, in its order,
/// what its summary depends on, its working copies, its logo's file and the other projects its tasks name (each
/// none for a project that can't be read).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ListingStamp {
    pub workspace: Option<atm_common::Revision>,
    pub summaries: Vec<Option<SummaryStamp>>,
    pub worktrees: Vec<Vec<WorkingCopy>>,
    pub logos: Vec<Option<FileStamp>>,
    pub others: Vec<Option<ProjectVersions>>,
    /// Its remote projects as listed, their machines' names in them (a machine renamed is a new list)
    pub remote: Vec<RemoteListEntry>,
}

impl Workspace {
    fn summary(&self, entry: &ProjectEntry, stamp: &SummaryStamp) -> Option<ProjectSummary> {
        let key = entry.path().to_string();
        // The cache is held only to look and to keep, never while a summary is worked out: the projects' summaries are
        // worked out side by side (ATM-776, Listing::projects)
        {
            let cache = self
                .summaries
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(cached) = cache.get(&key)
                && cached.stamp == *stamp
                && foreign::version(self.runtime(), &cached.others) == cached.version
            {
                return cached.summary.clone();
            }
        }
        // An unreadable tasks.json or an unusable vocabulary: listed as missing
        let project = self.project(entry);
        let others = project
            .as_ref()
            .map(foreign::referenced)
            .unwrap_or_default();
        // Before the summary, so a change in another project meanwhile is seen on the next use
        let version = foreign::version(self.runtime(), &others);
        let summary = project.and_then(|p| project_summary(&p)).ok();
        self.summaries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(
                key,
                SummaryRecord {
                    stamp: stamp.clone(),
                    others,
                    version,
                    summary: summary.clone(),
                },
            );
        summary
    }

    /// Its projects, as the dashboard lists them (see [`Listing`]).
    #[must_use]
    pub fn listing(&self) -> Listing<'_> {
        let entries = self.entries();
        let now = self.runtime().clock().now();
        // Each project's parts read side by side (ATM-776): its stamp and, when it has data, its working copies, its
        // logo and the other projects its tasks name (their summaries, waiting and next, show them)
        let read = par_map(&entries, |e| {
            let Some(stamp) = self.data_stamp(e).map(|s| summary_stamp(&s, now)) else {
                return (None, Vec::new(), None, None, None);
            };
            let project = self.project(e).ok();
            let tree = project.as_ref().map(working_copies).unwrap_or_default();
            let logo = self.logo(e);
            let logo_stamp = logo.as_ref().and_then(|(file, _)| FileStamp::of(file));
            let other = project.as_ref().map(foreign::named_version);
            (Some(stamp), tree, logo, logo_stamp, other)
        });
        let mut stamps = Vec::with_capacity(read.len());
        let mut trees = Vec::with_capacity(read.len());
        let mut logos = Vec::with_capacity(read.len());
        let mut logo_stamps = Vec::with_capacity(read.len());
        let mut others = Vec::with_capacity(read.len());
        for (stamp, tree, logo, logo_stamp, other) in read {
            stamps.push(stamp);
            trees.push(tree);
            logos.push(logo);
            logo_stamps.push(logo_stamp);
            others.push(other);
        }
        let stamp = ListingStamp {
            workspace: self.stamp(),
            summaries: stamps.clone(),
            worktrees: trees.clone(),
            logos: logo_stamps,
            others,
            remote: remote_entries(&self.machine_groups(), &self.runtime().machines().list()),
        };
        Listing {
            workspace: self,
            entries,
            stamps,
            trees,
            logos,
            stamp,
        }
    }

    /// Per project, the IDs of the working tasks (not the archive) in which every word of `query` appears,
    /// case-insensitively (the project's name counts as part of every task's text); at most
    /// [`SEARCH_RESULTS_CAP`] each, and only the first [`SEARCH_QUERY_CAP`] characters of the query count. Projects
    /// that are missing, broken or too large are left out.
    #[must_use]
    pub fn search(&self, query: &str) -> SearchResults {
        let q: String = query.chars().take(SEARCH_QUERY_CAP).collect();
        let mut results = SearchResults::default();
        if q.split_whitespace().next().is_none() {
            return results;
        }
        for entry in self.entries() {
            // Left out: missing, broken or too large, or without an ID to give its results by
            let readable = self
                .data_stamp(&entry)
                .is_some_and(|stamp| !too_large(&stamp.store));
            let Some(id) = entry.id().cloned().filter(|_| readable) else {
                continue;
            };
            let name = entry.name().unwrap_or_default();
            let ids = self
                .project(&entry)
                .and_then(|p| crate::query::search_tasks(&p, &q, name))
                .unwrap_or_default();
            if !ids.is_empty() {
                // A project listed twice under one ID: the last one's, in the first one's place, as an object kept it
                let found: Vec<TaskId> = ids.into_iter().take(SEARCH_RESULTS_CAP).collect();
                match results.0.iter_mut().find(|(p, _)| *p == id) {
                    Some((_, kept)) => *kept = found,
                    None => results.0.push((id, found)),
                }
            }
        }
        results
    }
}

#[cfg(test)]
mod tests;
