//! What the routes ask of atm-lib, as traits: the server's answers are atm-lib's ([`AtmLib`]), a unit test's a fake's
//! (`test_support`), so each route is tested alone (AGENTS.md, Testing conventions). Each method is one atm-lib call.

use std::path::Path;
use std::sync::Arc;

use atm_common::workspace_record::{AddedProject, ListedProject, RemovedProject};
use atm_common::{Claim, Error, FileStamp, Result};
use atm_lib::Project;
use atm_lib::foreign::ProjectVersions;
use atm_lib::inbox::{self, ItemDecision, ItemEdit, ItemReply, Listing, NewItem};
use atm_lib::query::Filters;
use atm_lib::review_drafts::{self, Draft, DraftUpdate, NewDraft};
use atm_lib::review_pages::{LivePageStamp, ReviewList, ReviewPage, ReviewQuery};
use atm_lib::review_requests::{
    self, CommentUpdate, Decision, NewComment, NewPoke, NewReply, ReviewClosing, ReviewOpening,
    ReviewTasks,
};
use atm_lib::reviews::{CommentId, ReviewHeader, ReviewRef};
use atm_lib::snapshot::TaskSnapshot;
use atm_lib::stats::{ProjectStats, StatsQuery};
use atm_lib::timeline::{Bucket, Timeline, Window};
use atm_lib::workspaces::{
    KnownProject, ListingStamp, Member, NewWorkspace, ProjectListEntry, SearchResults, StoreStamp,
    Workspace, WorkspaceChange, WorkspaceEdit, WorkspaceList, Workspaces,
};
use atm_lib::worktrees::WorktreeCopy;
use serde_json::Value;

/// The workspaces of the state folder.
pub trait Source: Send + Sync {
    /// The workspaces, in the user's order, and the one opened last.
    fn summary(&self) -> WorkspaceList;
    /// The workspace `id`, if there is one.
    fn workspace(&self, id: &str) -> Option<Box<dyn WorkspaceSource>>;
    /// The `default` workspace, always there.
    fn default_workspace(&self) -> Box<dyn WorkspaceSource>;
    /// Record `id` as the workspace opened last; a record that can't be written isn't the read's failure.
    fn opened(&self, id: &str);
    /// The workspaces' changes (ATM-841).
    fn changes(&self) -> &dyn WorkspaceChanges;
    /// The time, by atm's clock: what an answer is stamped with (`generated_at`).
    fn now(&self) -> i64;
}

/// The workspaces' changes (ATM-841, docs/workspaces-sidebar-design.md §8), each one atm-lib call as the user at the
/// machine, the one the app's command and `atm workspace` make.
pub trait WorkspaceChanges {
    /// A workspace made, with its look.
    ///
    /// # Errors
    /// An ID that isn't one, one taken (`Conflict`), a look that isn't one, the state folder.
    fn create_workspace(&self, new: &NewWorkspace) -> Result<WorkspaceEdit>;
    /// A workspace's look, place or both.
    ///
    /// # Errors
    /// No such workspace, nothing to change, a look that isn't one, a move before itself, the state folder.
    fn change_workspace(&self, id: &str, change: &WorkspaceChange) -> Result<WorkspaceEdit>;
    /// A workspace deleted; its projects stay.
    ///
    /// # Errors
    /// No such workspace, `default`, the state folder.
    fn delete_workspace(&self, id: &str) -> Result<()>;
    /// A project atm knows, by its ID in another workspace, added.
    ///
    /// # Errors
    /// No such workspace or project, a path for a project, the state folder.
    fn add_known_project(&self, id: &str, known: &KnownProject) -> Result<AddedProject>;
    /// A project, by its ID, removed from a workspace only.
    ///
    /// # Errors
    /// No such workspace or project, the state folder.
    fn remove_project(&self, id: &str, project: &str) -> Result<RemovedProject>;
}

/// A workspace's projects as the dashboard lists them: what the list depends on, and the list, made only when asked.
pub struct ProjectList<'a> {
    /// What the list depends on, for its `ETag`.
    pub stamp: ListingStamp,
    /// Makes the list, only when it is asked for, so a request `stamp` answers doesn't build it.
    pub projects: Box<dyn FnOnce() -> Vec<ProjectListEntry> + 'a>,
}

/// One workspace.
pub trait WorkspaceSource {
    /// Its ID.
    fn id(&self) -> String;
    /// Its projects.
    fn projects(&self) -> ProjectList<'_>;
    /// Per project, the IDs of the tasks in which every word of `query` appears.
    fn search(&self, query: &str) -> SearchResults;
    /// Its projects as its file lists them, each with `missing` (ATM-844); it isn't opened.
    fn members(&self) -> Vec<ListedProject>;
    /// Its project `id`, there and readable.
    ///
    /// # Errors
    /// `NotFound`: no such project, or its task data missing or refused.
    fn project(&self, id: &str) -> Result<Box<dyn ProjectSource>>;
    /// The time, by atm's clock: what an answer is stamped with, and a timeline's *now*.
    fn now(&self) -> i64;
}

/// One project of a workspace.
pub trait ProjectSource {
    /// What its store's data is made of, for `ETag`s.
    fn stamp(&self) -> &StoreStamp;
    /// The time, by its clock: what an answer is stamped with, and its timeline's *now*.
    fn now(&self) -> i64;
    /// Its tasks the filters keep, with their derived values, its meta and its size.
    ///
    /// # Errors
    /// Task data too large; a filter naming no such sprint or release (`Invalid`); unreadable task data.
    fn tasks(&self, filters: &Filters) -> Result<TaskSnapshot>;
    /// Its stats, progress and forecast for a slice and a period (ATM-722).
    ///
    /// # Errors
    /// Task data too large; unreadable task data.
    fn stats(&self, query: &StatsQuery) -> Result<ProjectStats>;
    /// What the other projects its tasks name are now, for the tasks' `ETag`.
    fn others_version(&self) -> ProjectVersions;
    /// The claims of all its worktrees held now.
    fn claims(&self) -> Vec<Claim>;
    /// Its working copies, main first.
    fn worktrees(&self) -> Vec<WorktreeCopy>;
    /// Its logo's version (none when the file isn't there) and content type, when it names one.
    fn logo(&self) -> Option<(Option<FileStamp>, &'static str)>;
    /// Its logo's bytes.
    /// The logo's bytes; none when it can't be read (gone since it was found, or unreadable: ATM-671).
    fn read_logo(&self) -> Option<Vec<u8>>;
    /// The size and mtime of the file at `path` in its working copy, once atm-docs has checked the path.
    ///
    /// # Errors
    /// No working copy (`NotFound`), or a path atm-docs refuses: malformed, not there, too large, not shown.
    fn file_version(&self, path: &str) -> Result<(u64, u128)>;
    /// Its working copy's current commit.
    fn head(&self) -> Option<String>;
    /// The document at `path`, as the viewer shows it.
    ///
    /// # Errors
    /// As [`ProjectSource::file_version`].
    fn document(&self, path: &str) -> Result<Value>;
    /// Its documents, for the Documents page (ATM-765): those `query` names (titles and paths), at most 500, with its
    /// submodules and how many more there were (`{documents, submodules, more}`).
    ///
    /// # Errors
    /// A project that can't be opened; a query longer than 200 characters (`Invalid`).
    fn documents(&self, query: &str) -> Result<Value>;
    /// What its documents' listing is made from, for its `ETag`: none without git (then it isn't tagged).
    ///
    /// # Errors
    /// A project that can't be opened.
    fn documents_stamp(&self) -> Result<Option<String>>;
    /// The image at `path`, and its content type.
    ///
    /// # Errors
    /// As [`ProjectSource::file_version`], and a file that isn't an image.
    fn image(&self, path: &str) -> Result<(Vec<u8>, &'static str)>;
    /// The image at `path` as the commit or tree `revision` has it, and its content type (a review's image file's
    /// side, ATM-689).
    ///
    /// # Errors
    /// As [`ProjectSource::document_at`], and a file that isn't an image.
    fn image_at(&self, path: &str, revision: &str) -> Result<(Vec<u8>, &'static str)>;
    /// The document at `path` as the commit or tree `revision` has it (a review round's side).
    ///
    /// # Errors
    /// As [`ProjectSource::file_version`], and a revision that isn't one or doesn't have the file.
    fn document_at(&self, path: &str, revision: &str) -> Result<Value>;
    /// Its reviews the query keeps, read as the user (which need them).
    ///
    /// # Errors
    /// A status that isn't one; reviews that can't be read.
    fn reviews(&self, query: &ReviewQuery) -> Result<ReviewList>;
    /// A review's page for one view: a round (the latest when none), against an earlier one when given.
    ///
    /// # Errors
    /// No such review or round; a round's tree that can't be had here.
    fn review(
        &self,
        review: &ReviewRef,
        round: Option<u32>,
        against: Option<u32>,
    ) -> Result<ReviewPage>;
    /// What a live review's page of its working copy now is made from, cheap to read (ATM-607): its `ETag`'s parts.
    /// None for any other page, which isn't tagged.
    ///
    /// # Errors
    /// No such review; the project isn't in git.
    fn live_review_stamp(
        &self,
        review: &ReviewRef,
        round: Option<u32>,
        against: Option<u32>,
    ) -> Result<Option<LivePageStamp>>;
    /// Its reviews, to change as the user at the machine (never an agent's identity).
    ///
    /// # Errors
    /// The project can't be opened.
    fn reviews_as_user(&self) -> Result<Box<dyn ReviewChanges>>;
    /// Its inbox's items `which` lists, of the inbox or its archive (ATM-761): `{items, created, discarded, injected}`.
    ///
    /// # Errors
    /// The project or its inbox can't be read.
    fn inbox(&self, which: Listing, archived: bool) -> Result<Value>;
    /// *Asked of you* (ATM-814): the open items it left in the user's other projects with a question waiting on it.
    ///
    /// # Errors
    /// The project can't be read, or has no name to be known by elsewhere.
    fn asked_of(&self) -> Result<Vec<Value>>;
    /// Its timeline in `window` (ATM-816), task events per `bucket` when given, as of `now`.
    ///
    /// # Errors
    /// The project or its data can't be read.
    fn timeline(&self, window: Window, bucket: Option<Bucket>, now: i64) -> Result<Timeline>;
    /// Its inbox, to change as the user at the machine (never an agent's identity).
    ///
    /// # Errors
    /// The project can't be opened.
    fn inbox_as_user(&self) -> Result<Box<dyn InboxChanges>>;
}

/// A project's inbox, changed (atm-lib's `inbox`): what the page does; an injection is an agent's, never a route's.
pub trait InboxChanges {
    /// A new item: it, as stored.
    ///
    /// # Errors
    /// What atm-lib refuses.
    fn add_item(&mut self, item: &NewItem) -> Result<Value>;
    /// An open item's new text.
    ///
    /// # Errors
    /// What atm-lib refuses.
    fn edit_item(&mut self, id: &str, edit: &ItemEdit) -> Result<Value>;
    /// A person's decision: discarded, or restored.
    ///
    /// # Errors
    /// What atm-lib refuses.
    fn decide_item(&mut self, id: &str, decision: &ItemDecision) -> Result<Value>;
    /// A reply on an item (ATM-811): a note, a question, or an answer; the reply, as stored.
    ///
    /// # Errors
    /// What atm-lib refuses.
    fn reply_to_item(&mut self, id: &str, reply: &ItemReply) -> Result<Value>;
}

/// A project's reviews, changed (atm-lib's `review_requests`).
pub trait ReviewChanges {
    /// A new review.
    ///
    /// # Errors
    /// What atm-lib refuses.
    fn open_review(&mut self, opening: ReviewOpening) -> Result<ReviewHeader>;
    /// The review closed.
    ///
    /// # Errors
    /// What atm-lib refuses.
    fn close_review(&mut self, review: &ReviewRef, closing: &ReviewClosing)
    -> Result<ReviewHeader>;
    /// The tasks it reviews, as a whole.
    ///
    /// # Errors
    /// What atm-lib refuses.
    fn set_review_tasks(&mut self, review: &ReviewRef, tasks: &ReviewTasks)
    -> Result<ReviewHeader>;
    /// A reviewer's decision.
    ///
    /// # Errors
    /// What atm-lib refuses.
    fn submit_decision(&mut self, review: &ReviewRef, decision: &Decision) -> Result<ReviewHeader>;
    /// A new chain: its first comment's ID.
    ///
    /// # Errors
    /// What atm-lib refuses.
    fn add_comment(&mut self, review: &ReviewRef, comment: NewComment) -> Result<CommentId>;
    /// A comment's text or resolved box.
    ///
    /// # Errors
    /// What atm-lib refuses.
    fn update_comment(
        &mut self,
        review: &ReviewRef,
        comment: &CommentId,
        update: CommentUpdate,
    ) -> Result<()>;
    /// A reply: its ID.
    ///
    /// # Errors
    /// What atm-lib refuses.
    fn reply_to_comment(
        &mut self,
        review: &ReviewRef,
        comment: &CommentId,
        reply: &NewReply,
    ) -> Result<CommentId>;
    /// A poke (ATM-611): its ID.
    ///
    /// # Errors
    /// What atm-lib refuses.
    fn poke_review(&mut self, review: &ReviewRef, poke: &NewPoke) -> Result<CommentId>;
    /// The user's drafts on the review (ATM-612), the oldest first.
    ///
    /// # Errors
    /// What atm-lib refuses.
    fn list_drafts(&self, review: &ReviewRef) -> Result<Vec<Draft>>;
    /// A new draft of the user's.
    ///
    /// # Errors
    /// What atm-lib refuses.
    fn add_draft(&mut self, review: &ReviewRef, draft: NewDraft) -> Result<Draft>;
    /// A draft's text.
    ///
    /// # Errors
    /// What atm-lib refuses.
    fn update_draft(
        &mut self,
        review: &ReviewRef,
        draft: &str,
        update: &DraftUpdate,
    ) -> Result<Draft>;
    /// A draft thrown away.
    ///
    /// # Errors
    /// What atm-lib refuses.
    fn remove_draft(&mut self, review: &ReviewRef, draft: &str) -> Result<()>;
}

/// atm-lib's answers: the server's.
pub struct AtmLib(Workspaces);

impl AtmLib {
    /// The workspaces of the state folder `home`.
    #[must_use]
    pub fn at(home: &Path) -> Self {
        Self(Workspaces::at(home))
    }
}

impl Source for AtmLib {
    fn summary(&self) -> WorkspaceList {
        self.0.summary()
    }

    fn workspace(&self, id: &str) -> Option<Box<dyn WorkspaceSource>> {
        self.0
            .get(id)
            .map(|w| Box::new(w) as Box<dyn WorkspaceSource>)
    }

    fn default_workspace(&self) -> Box<dyn WorkspaceSource> {
        Box::new(self.0.default_workspace())
    }

    fn opened(&self, id: &str) {
        let _ = self.0.opened(id);
    }

    fn changes(&self) -> &dyn WorkspaceChanges {
        self
    }

    fn now(&self) -> i64 {
        atm_common::Clock::now(&atm_common::SystemClock)
    }
}

impl WorkspaceChanges for AtmLib {
    fn create_workspace(&self, new: &NewWorkspace) -> Result<WorkspaceEdit> {
        self.0.create_with(new)
    }

    fn change_workspace(&self, id: &str, change: &WorkspaceChange) -> Result<WorkspaceEdit> {
        self.0.change(id, change)
    }

    fn delete_workspace(&self, id: &str) -> Result<()> {
        if self.0.get(id).is_none() {
            return Err(Error::NotFound("unknown workspace".into()));
        }
        self.0.delete(id)
    }

    fn add_known_project(&self, id: &str, known: &KnownProject) -> Result<AddedProject> {
        self.0
            .add_known_project(id, &known.workspace, &known.project)
    }

    fn remove_project(&self, id: &str, project: &str) -> Result<RemovedProject> {
        self.0.remove_listed_project(id, project)
    }
}

impl WorkspaceSource for Arc<Workspace> {
    fn id(&self) -> String {
        Workspace::id(self).to_string()
    }

    fn projects(&self) -> ProjectList<'_> {
        let listing = self.listing();
        ProjectList {
            stamp: listing.stamp.clone(),
            projects: Box::new(move || listing.projects()),
        }
    }

    fn search(&self, query: &str) -> SearchResults {
        Workspace::search(self, query)
    }

    fn members(&self) -> Vec<ListedProject> {
        Workspace::members(self)
    }

    fn project(&self, id: &str) -> Result<Box<dyn ProjectSource>> {
        Ok(Box::new(self.member(id)?))
    }

    fn now(&self) -> i64 {
        atm_common::Clock::now(&atm_common::SystemClock)
    }
}

impl ProjectSource for Member {
    fn stamp(&self) -> &StoreStamp {
        &self.stamp
    }

    fn now(&self) -> i64 {
        atm_common::Clock::now(&atm_common::SystemClock)
    }

    fn tasks(&self, filters: &Filters) -> Result<TaskSnapshot> {
        Member::tasks(self, filters)
    }

    fn stats(&self, query: &StatsQuery) -> Result<ProjectStats> {
        Member::stats(self, query)
    }

    fn others_version(&self) -> ProjectVersions {
        Member::others_version(self)
    }

    fn claims(&self) -> Vec<Claim> {
        Member::claims(self)
    }

    fn worktrees(&self) -> Vec<WorktreeCopy> {
        Member::worktrees(self)
    }

    fn logo(&self) -> Option<(Option<FileStamp>, &'static str)> {
        Member::logo(self).map(|(file, kind)| (FileStamp::of(&file), kind))
    }

    fn read_logo(&self) -> Option<Vec<u8>> {
        Member::logo(self).and_then(|(file, _)| std::fs::read(file).ok())
    }

    fn file_version(&self, path: &str) -> Result<(u64, u128)> {
        let vcs = self
            .project()
            .ok()
            .and_then(|p| p.vcs())
            .ok_or_else(|| Error::NotFound("not found".into()))?;
        atm_lib::documents::document_stamp(Some(&vcs), path)
    }

    fn head(&self) -> Option<String> {
        self.project()
            .ok()
            .and_then(|p| p.vcs())
            .and_then(|v| v.head())
    }

    fn document(&self, path: &str) -> Result<Value> {
        Member::document(self, path).map(|document| document.to_value())
    }

    fn documents(&self, query: &str) -> Result<Value> {
        Member::documents(self, query).map(|list| list.to_value())
    }

    fn documents_stamp(&self) -> Result<Option<String>> {
        Member::documents_stamp(self)
    }

    fn image(&self, path: &str) -> Result<(Vec<u8>, &'static str)> {
        Member::image(self, path)
    }

    fn image_at(&self, path: &str, revision: &str) -> Result<(Vec<u8>, &'static str)> {
        Member::image_at(self, path, revision)
    }

    fn document_at(&self, path: &str, revision: &str) -> Result<Value> {
        Member::document_at(self, path, revision).map(|document| document.to_value())
    }

    fn reviews(&self, query: &ReviewQuery) -> Result<ReviewList> {
        Member::reviews(self, query)
    }

    fn review(
        &self,
        review: &ReviewRef,
        round: Option<u32>,
        against: Option<u32>,
    ) -> Result<ReviewPage> {
        Member::review(self, review, round, against)
    }

    fn live_review_stamp(
        &self,
        review: &ReviewRef,
        round: Option<u32>,
        against: Option<u32>,
    ) -> Result<Option<LivePageStamp>> {
        Member::live_review_stamp(self, review, round, against)
    }

    fn reviews_as_user(&self) -> Result<Box<dyn ReviewChanges>> {
        Ok(Box::new(self.project_as_user()?))
    }

    fn inbox(&self, which: Listing, archived: bool) -> Result<Value> {
        let listed = inbox::list(&self.project()?, which, archived)?;
        Ok(serde_json::json!(listed))
    }

    fn inbox_as_user(&self) -> Result<Box<dyn InboxChanges>> {
        Ok(Box::new(self.project_as_user()?))
    }

    fn asked_of(&self) -> Result<Vec<Value>> {
        let asked = inbox::asked_of(&self.project()?)?;
        Ok(asked.iter().map(|item| serde_json::json!(item)).collect())
    }

    fn timeline(&self, window: Window, bucket: Option<Bucket>, now: i64) -> Result<Timeline> {
        atm_lib::timeline::timeline(&self.project()?, window, bucket, now)
    }
}

impl InboxChanges for Project {
    fn add_item(&mut self, item: &NewItem) -> Result<Value> {
        // The page's: the user adding to the project shown, its own inbox
        inbox::add(self, &item.text, None).map(|added| added.to_value())
    }

    fn edit_item(&mut self, id: &str, edit: &ItemEdit) -> Result<Value> {
        inbox::edit(self, id, &edit.text).map(|edited| edited.to_value())
    }

    fn decide_item(&mut self, id: &str, decision: &ItemDecision) -> Result<Value> {
        inbox::decide(self, id, decision).map(|decided| decided.to_value())
    }

    fn reply_to_item(&mut self, id: &str, reply: &ItemReply) -> Result<Value> {
        inbox::reply_to(self, id, reply).map(|added| added.to_value())
    }
}

impl ReviewChanges for Project {
    fn open_review(&mut self, opening: ReviewOpening) -> Result<ReviewHeader> {
        review_requests::open_review(self, opening)
    }

    fn close_review(
        &mut self,
        review: &ReviewRef,
        closing: &ReviewClosing,
    ) -> Result<ReviewHeader> {
        review_requests::close_review(self, review, closing)
    }

    fn set_review_tasks(
        &mut self,
        review: &ReviewRef,
        tasks: &ReviewTasks,
    ) -> Result<ReviewHeader> {
        review_requests::set_review_tasks(self, review, tasks)
    }

    fn submit_decision(&mut self, review: &ReviewRef, decision: &Decision) -> Result<ReviewHeader> {
        review_requests::submit_decision(self, review, decision)
    }

    fn add_comment(&mut self, review: &ReviewRef, comment: NewComment) -> Result<CommentId> {
        review_requests::add_comment(self, review, comment)
    }

    fn update_comment(
        &mut self,
        review: &ReviewRef,
        comment: &CommentId,
        update: CommentUpdate,
    ) -> Result<()> {
        review_requests::update_comment(self, review, comment, update)
    }

    fn reply_to_comment(
        &mut self,
        review: &ReviewRef,
        comment: &CommentId,
        reply: &NewReply,
    ) -> Result<CommentId> {
        review_requests::reply_to_comment(self, review, comment, reply)
    }

    fn poke_review(&mut self, review: &ReviewRef, poke: &NewPoke) -> Result<CommentId> {
        review_requests::poke_review(self, review, poke)
    }

    fn list_drafts(&self, review: &ReviewRef) -> Result<Vec<Draft>> {
        review_drafts::list_drafts(self, review)
    }

    fn add_draft(&mut self, review: &ReviewRef, draft: NewDraft) -> Result<Draft> {
        review_drafts::add_draft(self, review, draft)
    }

    fn update_draft(
        &mut self,
        review: &ReviewRef,
        draft: &str,
        update: &DraftUpdate,
    ) -> Result<Draft> {
        review_drafts::update_draft(self, review, draft, update)
    }

    fn remove_draft(&mut self, review: &ReviewRef, draft: &str) -> Result<()> {
        review_drafts::remove_draft(self, review, draft)
    }
}
