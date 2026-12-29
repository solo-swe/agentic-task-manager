use std::path::PathBuf;

use atm_common::document::{Document, DocumentList};
use atm_common::{
    Claim, Collection, DocumentPath, Error, FileStamp, ObjectId, ProjectEntry, Result, Revision,
};
use atm_db::{CopyStamp, OnChange, StoreStamp, Subscription};
use serde::Serialize;

use super::MAX_SERVED_BYTES;
use super::workspace::{logo_of, too_large};
use crate::AtmRuntime;
use crate::documents::{read_document, read_image};
use crate::foreign;
use crate::project_pool::{HeldProject, PoolKey, ProjectRole};
use crate::query::Filters;
use crate::snapshot::{TaskSnapshot, task_snapshot};
use crate::worktrees::{WorktreeCopy, worktree_copies};

/// A project's claims held now: `GET …/claims`' and the `claims` command's answer.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct ClaimList {
    pub claims: Vec<Claim>,
}

/// A project's working copies, main first: `GET …/worktrees`' and the `worktrees` command's answer.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct WorktreeList {
    pub worktrees: Vec<WorktreeCopy>,
}

fn not_too_large(stamp: &StoreStamp) -> Result<()> {
    if too_large(stamp) {
        return Err(Error::TooLarge(format!(
            "larger than {} MB",
            MAX_SERVED_BYTES.megabytes()
        )));
    }
    Ok(())
}

/// One of a workspace's projects, found by its ID with its data there.
pub struct Member {
    /// Its entry in the workspace: its ID, name and folder there.
    pub entry: ProjectEntry,
    /// What its store's data is made of, for `ETag`s.
    pub stamp: StoreStamp,
    /// What it is opened with: its workspace's runtime, whose clock is the time its answers are given at
    pub runtime: AtmRuntime,
}

impl Member {
    /// The project, opened by its address's scheme.
    ///
    /// # Errors
    /// As [`AtmRuntime::open_project`].
    pub fn project(&self) -> Result<HeldProject> {
        self.held(None, ProjectRole::Atm)
    }

    /// The project, opened to act as the user at the machine (the app's and the browser's review requests, ATM-572):
    /// never an agent's identity, whatever environment the server runs in. In a folder, the name git gives them;
    /// without one, their account.
    ///
    /// # Errors
    /// As [`AtmRuntime::open_project`].
    pub fn project_as_user(&self) -> Result<HeldProject> {
        self.held(None, ProjectRole::User)
    }

    fn project_on(&self, collection: Collection) -> Result<HeldProject> {
        self.held(Some(collection), ProjectRole::Atm)
    }

    fn held(&self, collection: Option<Collection>, role: ProjectRole) -> Result<HeldProject> {
        self.runtime.held_project(&PoolKey {
            address: self.entry.address()?,
            collection,
            role,
        })
    }

    /// The tasks of its `collection` (ADR-019: its tasks, or its inbox's items) the filters keep, each with its derived
    /// values, and in the same snapshot that collection's meta and how big its task data is (a malformed task file shown
    /// with what is wrong with it, T-377).
    ///
    /// # Errors
    /// `TooLarge` for task data over [`MAX_SERVED_BYTES`]; a filter naming no such sprint or release; an unreadable
    /// task file.
    pub fn tasks(&self, collection: Collection, filters: &Filters) -> Result<TaskSnapshot> {
        not_too_large(&self.stamp)?;
        task_snapshot(&*self.project_on(collection)?, filters)
    }

    /// The page of its `collection`'s tasks the filters keep, without the snapshot around it: a board's column.
    ///
    /// # Errors
    /// As [`Member::tasks`].
    pub fn task_page(
        &self,
        collection: Collection,
        filters: &Filters,
    ) -> Result<crate::query::TaskViewPage> {
        not_too_large(&self.stamp)?;
        crate::query::task_page(&*self.project_on(collection)?, filters)
    }

    /// The pages of its `collection`'s tasks each of `asked` keeps, in their order: a board's columns
    /// ([`crate::query::task_pages`]).
    ///
    /// # Errors
    /// As [`Member::tasks`].
    pub fn task_pages(
        &self,
        collection: Collection,
        asked: &[Filters],
    ) -> Result<Vec<crate::query::TaskViewPage>> {
        not_too_large(&self.stamp)?;
        crate::query::task_pages(&*self.project_on(collection)?, asked)
    }

    /// Its sprints with their figures ([`crate::sprints::sprint_views`]): their route's answer (ATM-1256).
    ///
    /// # Errors
    /// As [`Member::tasks`].
    pub fn sprints(&self) -> Result<crate::sprints::SprintViews> {
        not_too_large(&self.stamp)?;
        let project = self.project()?;
        if project.data().vocabulary()?.sprints.is_empty() {
            return crate::sprints::sprint_views(&project);
        }
        self.runtime
            .digests()
            .with(self.entry.path(), &project, |digest| {
                crate::sprints::sprint_views_of(&project, digest)
            })
    }

    /// Its releases with their figures and notes ([`crate::releases::release_views`]): their route's answer
    /// (ATM-1256).
    ///
    /// # Errors
    /// As [`Member::tasks`].
    pub fn releases(&self) -> Result<crate::releases::ReleaseViews> {
        not_too_large(&self.stamp)?;
        let project = self.project()?;
        let releases = self
            .runtime
            .digests()
            .with(self.entry.path(), &project, |digest| {
                crate::releases::release_views_of(&project, digest)
            })?;
        Ok(crate::releases::ReleaseViews { releases })
    }

    /// Its stats, progress and forecast for `query`'s slice and period, now ([`crate::stats::project_stats`]).
    ///
    /// # Errors
    /// As [`Member::tasks`].
    pub fn stats(&self, query: &crate::stats::StatsQuery) -> Result<crate::stats::ProjectStats> {
        not_too_large(&self.stamp)?;
        let project = self.project()?;
        self.runtime
            .digests()
            .with(self.entry.path(), &project, |digest| {
                crate::stats::project_stats_of(&project, query, project.now(), digest)
            })
    }

    /// How its syncing has gone, for the sync line ([`crate::sync_line::sync_answer`], ATM-1215): none for a store
    /// that doesn't sync.
    ///
    /// # Errors
    /// It can't be opened, or its store's record of its syncing can't be read.
    pub fn sync(&self) -> Result<crate::sync_line::SyncAnswer> {
        crate::sync_line::sync_answer(&*self.project()?)
    }

    /// The tasks of `collection` counted and the values its filters offer ([`crate::tally`], ATM-1221), with the facets
    /// of `filters` (ATM-1234).
    ///
    /// # Errors
    /// As [`Member::tasks`].
    pub fn tallies(
        &self,
        collection: Collection,
        filters: &Filters,
    ) -> Result<crate::tally::TaskTallies> {
        not_too_large(&self.stamp)?;
        let project = self.project_on(collection)?;
        if !crate::tally::digest_tallies(filters, &project) {
            return crate::tally::task_tallies(&project, filters);
        }
        self.runtime
            .digests()
            .with(self.entry.path(), &project, |digest| {
                crate::tally::task_tallies_of(&project, filters, digest)
            })
    }

    /// Its tasks as the dependency graph draws them ([`crate::task_graph`], ATM-1224).
    ///
    /// # Errors
    /// As [`Member::tasks`].
    pub fn graph(&self) -> Result<crate::task_graph::TaskGraph> {
        not_too_large(&self.stamp)?;
        let project = self.project()?;
        if !crate::tally::digest_covers(&project, &Filters::default())? {
            return crate::task_graph::task_graph(&project);
        }
        self.runtime
            .digests()
            .with(self.entry.path(), &project, |digest| {
                crate::task_graph::task_graph_of(&project, digest)
            })
    }

    /// Its tasks' clashes for a person to settle ([`crate::clashes`], ATM-1219).
    ///
    /// # Errors
    /// The store can't be read.
    pub fn clashes(&self) -> Result<crate::clashes::ProjectClashes> {
        crate::clashes::project_clashes(&*self.project()?)
    }

    /// A clash settled as the user at the machine ([`Member::project_as_user`]) with the value `settlement` gives.
    ///
    /// # Errors
    /// As [`crate::clashes::settle`].
    pub fn settle(&self, settlement: &crate::clashes::ClashSettlement) -> Result<()> {
        crate::clashes::settle(&mut *self.project_as_user()?, settlement)
    }

    /// Its tasks as the progress tab and the activity chart read them ([`crate::task_history`], ATM-1232).
    ///
    /// # Errors
    /// As [`Member::tasks`].
    pub fn history(&self) -> Result<crate::task_history::TaskHistory> {
        not_too_large(&self.stamp)?;
        let project = self.project()?;
        if !crate::tally::digest_covers(&project, &Filters::default())? {
            return crate::task_history::task_history(&project);
        }
        self.runtime
            .digests()
            .with(self.entry.path(), &project, |digest| {
                crate::task_history::task_history_of(&project, digest)
            })
    }

    /// Its timeline in `window` ([`crate::timeline`], ATM-815), its tasks from its kept digest (ATM-1364).
    ///
    /// # Errors
    /// As [`Member::tasks`].
    pub fn timeline(
        &self,
        window: crate::timeline::Window,
        bucket: Option<crate::timeline::Bucket>,
        now: atm_common::Instant,
    ) -> Result<crate::timeline::Timeline> {
        not_too_large(&self.stamp)?;
        let project = self.project()?;
        if !crate::tally::digest_covers(&project, &Filters::default())? {
            return crate::timeline::timeline(&project, window, bucket, now);
        }
        self.runtime
            .digests()
            .with(self.entry.path(), &project, |digest| {
                crate::timeline::timeline_of(&project, digest, window, bucket, now)
            })
    }

    /// Its agent work as the Agents tab draws it ([`crate::agent_work`], ATM-1231), from its kept digest (ATM-1364).
    ///
    /// # Errors
    /// As [`Member::tasks`].
    pub fn work(&self) -> Result<crate::agent_work::AgentWork> {
        not_too_large(&self.stamp)?;
        let project = self.project()?;
        if !crate::tally::digest_covers(&project, &Filters::default())? {
            return crate::agent_work::agent_work(&project);
        }
        self.runtime
            .digests()
            .with(self.entry.path(), &project, |digest| {
                crate::agent_work::agent_work_of(&project, digest)
            })
    }

    /// The view of the task of `collection` that `reference` names ([`crate::task_detail`], ATM-1222).
    ///
    /// # Errors
    /// As [`Member::tasks`]; a reference that names no task of it (`NotFound`).
    pub fn task_detail(
        &self,
        collection: Collection,
        reference: &str,
    ) -> Result<crate::query::TaskView> {
        not_too_large(&self.stamp)?;
        crate::task_detail::task_detail(&*self.project_on(collection)?, reference)
    }

    /// The working task of `collection` that `reference` names: its latest `limit` revisions and what an undo and a
    /// redo of it would do ([`crate::undo::task_changes`], ATM-1246).
    ///
    /// # Errors
    /// As [`Member::tasks`]; a reference that names no working task of it (`NotFound`).
    pub fn task_changes(
        &self,
        collection: Collection,
        reference: &str,
        limit: std::num::NonZeroU32,
    ) -> Result<crate::undo::TaskChangesAnswer> {
        not_too_large(&self.stamp)?;
        let project = self.project_on(collection)?;
        let id = project.working_task(reference)?;
        crate::undo::task_changes(&project, &id, limit)
    }

    /// What the other projects its tasks name are now ([`foreign::named_version`]): with [`Member::stamp`], what its
    /// task views depend on, for the tasks route's `ETag` (docs/cross-project-freshness-design.md §5.3 D). None when
    /// it can't be opened.
    #[must_use]
    pub fn others_version(&self) -> foreign::ProjectVersions {
        self.project()
            .map(|p| foreign::named_version(&p))
            .unwrap_or_default()
    }

    /// What the tasks it shows from linked working copies depend on (ATM-1242: a task a linked copy got further with
    /// is shown from it, unless the claims say it was decided elsewhere): the copies' task data, and with linked ones
    /// the claims. With [`Member::stamp`]'s task data, for the tasks route's `ETag`; a claim alone moves nothing for a
    /// project with no linked copy.
    #[must_use]
    pub fn copies_version(&self) -> (&[CopyStamp], Option<&Revision>) {
        let copies = &self.stamp.copies;
        let linked = copies.iter().any(|c| !c.0.main);
        (
            copies,
            linked.then_some(self.stamp.claims.as_ref()).flatten(),
        )
    }

    /// The claims of all its worktrees held now, from the shared claims store: an expired lease is left out, by atm's
    /// clock (ATM-724).
    #[must_use]
    pub fn claims(&self) -> Vec<Claim> {
        self.project()
            .map(|p| crate::query::held_claims(&p, p.now()))
            .unwrap_or_default()
    }

    /// Its working copies, main first, and the tasks that differ in the others.
    #[must_use]
    pub fn worktrees(&self) -> Vec<WorktreeCopy> {
        self.project()
            .map(|p| worktree_copies(&p))
            .unwrap_or_default()
    }

    /// Its logo's file and content type, if it has one.
    #[must_use]
    pub fn logo(&self) -> Option<(PathBuf, &'static str)> {
        logo_of(&*self.project().ok()?)
    }

    /// The version of the file at `path` in its working copy, once atm-docs has checked the path: what a document's
    /// or an image's `ETag` is made of.
    ///
    /// # Errors
    /// No working copy (`NotFound`), or a path atm-docs refuses: malformed, not there, too large, not shown.
    pub fn document_version(&self, path: &DocumentPath) -> Result<FileStamp> {
        let vcs = self
            .project()
            .ok()
            .and_then(|p| p.vcs())
            .ok_or_else(|| Error::NotFound("not found".into()))?;
        crate::documents::document_stamp(Some(&vcs), path)
    }

    /// Its working copy's current commit; none outside version control.
    #[must_use]
    pub fn head(&self) -> Option<ObjectId> {
        self.project().ok()?.vcs()?.head()
    }

    /// The document at `path` in its working copy, as the viewer shows it.
    ///
    /// # Errors
    /// A path that is malformed, not there, too large or one atm doesn't show.
    pub fn document(&self, path: &DocumentPath) -> Result<Document> {
        read_document(self.project()?.vcs().as_ref(), path)
    }

    /// Its documents, for the Documents page (ATM-764, docs/documents-design.md §2–§3): its Markdown files where git
    /// has them, its submodules' too, those `query` names (titles and paths), at most 500.
    ///
    /// # Errors
    /// A project that can't be opened; a query longer than 200 characters.
    pub fn documents(&self, query: &str) -> Result<DocumentList> {
        crate::documents::list_documents(self.project()?.vcs().as_ref(), query)
    }

    /// What its documents' listing is made from, for its `ETag` (none without git): the same while it is.
    ///
    /// # Errors
    /// A project that can't be opened.
    pub fn documents_stamp(&self) -> Result<Option<String>> {
        Ok(crate::documents::documents_stamp(
            self.project()?.vcs().as_ref(),
        ))
    }

    /// The document at `path` as the commit or tree `revision` has it (a review's round's side).
    ///
    /// # Errors
    /// As [`Member::document`], and a revision that doesn't have the file.
    pub fn document_at(&self, path: &DocumentPath, revision: &ObjectId) -> Result<Document> {
        crate::documents::read_document_at(self.project()?.vcs().as_ref(), revision, path)
    }

    /// Its reviews the query keeps, the latest activity first, which need the user.
    ///
    /// # Errors
    /// As [`crate::review_pages::list_reviews`].
    pub fn reviews(
        &self,
        query: &crate::review_pages::ReviewQuery,
    ) -> Result<crate::review_pages::ReviewList> {
        crate::review_pages::list_reviews(&*self.project_as_user()?, query)
    }

    /// What is behind a file's lines (ATM-1133), as the user: `lines` in full, else each at a glance.
    ///
    /// # Errors
    /// As [`crate::reviews::annotations`].
    pub fn annotations(
        &self,
        path: &str,
        at: Option<&str>,
        lines: Option<&str>,
    ) -> Result<crate::reviews::Annotations> {
        crate::reviews::annotations(&*self.project_as_user()?, path, at, lines)
    }

    /// A review's page for one view: round `round` (the latest when none), against round `against` when given.
    ///
    /// # Errors
    /// As [`crate::review_pages::review_page`].
    pub fn review(
        &self,
        review: &crate::reviews::ReviewRef,
        round: Option<u32>,
        against: Option<u32>,
    ) -> Result<crate::review_pages::ReviewPage> {
        crate::review_pages::review_page(&*self.project_as_user()?, review, round, against)
    }

    /// The files at `paths` of a review's view, with their patches, as the user.
    ///
    /// # Errors
    /// As [`crate::review_pages::review_files`].
    pub fn review_files(
        &self,
        review: &crate::reviews::ReviewRef,
        view: (Option<u32>, Option<u32>),
        paths: &[String],
    ) -> Result<crate::review_pages::ReviewFiles> {
        crate::review_pages::review_files(&*self.project_as_user()?, review, view, paths)
    }

    /// The working copy against `base` as an unsaved live view (ATM-628), as the user.
    ///
    /// # Errors
    /// As [`crate::review_pages::unsaved_live_page`].
    pub fn unsaved_live(&self, base: Option<&str>) -> Result<crate::review_pages::ReviewPage> {
        crate::review_pages::unsaved_live_page(&*self.project_as_user()?, base)
    }

    /// What an unsaved live view's page is made from (ATM-628).
    ///
    /// # Errors
    /// As [`crate::review_pages::unsaved_live_stamp`].
    pub fn unsaved_live_stamp(
        &self,
        base: Option<&str>,
    ) -> Result<Option<crate::review_pages::LivePageStamp>> {
        crate::review_pages::unsaved_live_stamp(&*self.project_as_user()?, base)
    }

    /// What a live review's page of its working copy now is made from (ATM-607); none for any other page.
    ///
    /// # Errors
    /// As [`crate::review_pages::live_page_stamp`].
    pub fn live_review_stamp(
        &self,
        review: &crate::reviews::ReviewRef,
        round: Option<u32>,
        against: Option<u32>,
    ) -> Result<Option<crate::review_pages::LivePageStamp>> {
        crate::review_pages::live_page_stamp(&*self.project_as_user()?, review, round, against)
    }

    /// The image at `path` in its working copy, and its content type.
    ///
    /// # Errors
    /// As [`Member::document`], and a file that isn't an image.
    pub fn image(&self, path: &DocumentPath) -> Result<(Vec<u8>, &'static str)> {
        read_image(self.project()?.vcs().as_ref(), path)
    }

    /// The image at `path` as the commit or tree `revision` has it, and its content type (a review's image file, its
    /// sides, ATM-689).
    ///
    /// # Errors
    /// As [`Member::document_at`], and a file that isn't an image.
    pub fn image_at(
        &self,
        path: &DocumentPath,
        revision: &ObjectId,
    ) -> Result<(Vec<u8>, &'static str)> {
        crate::documents::read_image_at(self.project()?.vcs().as_ref(), revision, path)
    }

    /// Be told when its data changes (its store's subscription), until the subscription is dropped. `on_change` runs
    /// on the store's thread.
    ///
    /// # Errors
    /// As [`Project::open`]; a store that can't be watched.
    pub fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        self.runtime.change_watches().subscribe(
            &crate::change_watches::WatchedData::project(self.entry.path()),
            self.runtime.clock(),
            |told| self.watch_store(told),
            on_change,
        )
    }

    fn watch_store(&self, on_change: OnChange) -> Result<Subscription> {
        let (runtime, address) = (self.runtime.clone(), self.entry.address()?);
        let shown =
            crate::shown::on_shown_change(move || runtime.open_project(&address).ok(), on_change);
        self.project()?.subscribe(shown)
    }

    /// Wait until the review `review` is at a version other than `since`, or `timeout` (ATM-1358): its version then,
    /// none on the timeout ([`crate::review_listen::changed_from`]). Woken by its reviews' changes, through the one
    /// watch of them every page waiting on a review of the project shares.
    ///
    /// # Errors
    /// As [`Project::open`]; no such review; reviews that can't be read or watched.
    pub fn review_changed_from(
        &self,
        review: &crate::reviews::ReviewRef,
        since: Option<atm_common::review::ReviewVersion>,
        timeout: std::time::Duration,
    ) -> Result<Option<atm_common::review::ReviewVersion>> {
        let project = self.project()?;
        let (tell, told) = std::sync::mpsc::channel();
        let _watching = self.runtime.change_watches().subscribe(
            &crate::change_watches::WatchedData::reviews(self.entry.path()),
            self.runtime.clock(),
            |on_change| crate::reviews::store(&project)?.subscribe(on_change),
            std::sync::Arc::new(move || {
                let _ = tell.send(());
            }),
        )?;
        crate::review_listen::changed_from(&project, review, since, &told, timeout)
    }

    /// Be told when its working copy changes as a live review shows it (ATM-607), until the subscription is dropped.
    ///
    /// # Errors
    /// As [`crate::reviews::subscribe_working_copy`].
    pub fn subscribe_working_copy(&self, on_change: OnChange) -> Result<Subscription> {
        crate::reviews::subscribe_working_copy(&*self.project()?, on_change)
    }
}

#[cfg(test)]
mod tests;
