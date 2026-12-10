//! The routes' unit tests' fake atm-lib (AGENTS.md, Testing conventions): it answers what a test sets, and records
//! each call a route makes, so a test checks the route's own work (the call, the status and body it maps each answer
//! to, its `ETag`s and headers) and nothing below it.

use std::sync::{Arc, Mutex};

use atm_common::ProjectEntry;
use atm_common::document::{Document, DocumentKind, DocumentList, DocumentSummary};
use atm_common::inbox::{ChangedItem, InboxItem, InboxReply, ReplyKind, ShownItem};
use atm_common::workspace_record::{AddedProject, ListedProject, Registration, RemovedProject};
use atm_common::{Claim, Error, FileStamp, Result};
use atm_lib::foreign::ProjectVersions;
use atm_lib::inbox::{AskedItem, InboxPage, ItemDecision, ItemEdit, ItemReply, Listing, NewItem};
use atm_lib::query::Filters;
use atm_lib::review_drafts::{Draft, DraftUpdate, NewDraft, Place};
use atm_lib::review_pages::{LivePageStamp, ReviewList, ReviewPage, ReviewQuery, ReviewView};
use atm_lib::review_requests::{
    CommentUpdate, Decision, NewComment, NewPoke, NewReply, ReviewClosing, ReviewOpening,
    ReviewTasks,
};
use atm_lib::reviews::{CommentId, ReviewHeader, ReviewId, ReviewRef, Status};
use atm_lib::snapshot::TaskSnapshot;
use atm_lib::stats::{ProjectStats, StatsQuery};
use atm_lib::timeline::{Bucket, Timeline, Window};
use atm_lib::workspaces::{
    CopyStamp, KnownProject, ListingStamp, NewWorkspace, ProjectListEntry, SearchResults,
    StoreStamp, WorkspaceChange, WorkspaceEdit, WorkspaceList, WorkspaceOverview,
};
use atm_lib::worktrees::{WorkingCopy, WorktreeCopy};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use serde_json::{Value, json};

use super::Projects;
use super::source::{
    InboxChanges, ProjectList, ProjectSource, ReviewChanges, Source, WorkspaceChanges,
    WorkspaceSource,
};

/// The fake atm-lib's time, unless a fake project says another: 2026-05-01T08:00:30Z
pub(super) const FAKE_NOW: i64 = 1_777_622_430;
/// [`FAKE_NOW`] as an answer is stamped with it
pub(super) const FAKE_NOW_ISO: &str = "2026-05-01T08:00:30Z";

/// One call a route made of atm-lib.
#[derive(Debug, Clone)]
#[allow(dead_code)] // reason: the fields are compared through Debug (PartialEq below), which dead-code analysis ignores
pub(super) enum Call {
    Opened(String),
    ListedProjects(String),
    /// A workspace's members (ATM-844)
    Members(String),
    Searched(String, String),
    Project(String, String),
    Tasks(Filters),
    Stats(StatsQuery),
    OthersVersion,
    Claims,
    Worktrees,
    ReadLogo,
    FileVersion(String),
    Head,
    Document(String),
    Documents(String),
    DocumentsStamp,
    Image(String),
    DocumentAt(String, String),
    ImageAt(String, String),
    Reviews(ReviewQuery),
    Review(ReviewRef, Option<u32>, Option<u32>),
    AsUser,
    OpenReview(ReviewOpening),
    CloseReview(ReviewRef, ReviewClosing),
    SetTasks(ReviewRef, ReviewTasks),
    Decide(ReviewRef, Decision),
    Comment(ReviewRef, NewComment),
    UpdateComment(ReviewRef, CommentId, CommentUpdate),
    Reply(ReviewRef, CommentId, NewReply),
    Poke(ReviewRef, NewPoke),
    Drafts(ReviewRef),
    AddDraft(ReviewRef, NewDraft),
    UpdateDraft(ReviewRef, String, DraftUpdate),
    RemoveDraft(ReviewRef, String),
    Inbox(Listing, bool),
    Asked,
    /// The project's timeline: its ID, the window, the bucket, now
    Timeline(String, Window, Option<Bucket>, i64),
    InboxAsUser,
    AddItem(NewItem),
    EditItem(String, ItemEdit),
    DecideItem(String, ItemDecision),
    ReplyToItem(String, ItemReply),
    /// The workspaces' changes (ATM-841)
    CreateWorkspace(NewWorkspace),
    ChangeWorkspace(String, WorkspaceChange),
    DeleteWorkspace(String),
    AddKnownProject(String, KnownProject),
    RemoveProject(String, String),
}

impl PartialEq for Call {
    /// As they print: `Filters` has no `PartialEq` of its own.
    fn eq(&self, other: &Self) -> bool {
        format!("{self:?}") == format!("{other:?}")
    }
}

/// The calls made so far, in order.
#[derive(Clone, Default)]
pub(super) struct Calls(Arc<Mutex<Vec<Call>>>);

impl Calls {
    fn note(&self, call: Call) {
        self.0.lock().expect("the calls").push(call);
    }

    /// The calls made since the last time this was asked.
    pub fn taken(&self) -> Vec<Call> {
        std::mem::take(&mut *self.0.lock().expect("the calls"))
    }
}

/// A file of a fake project: its version, and what reading it as a document and as an image answer.
#[derive(Clone)]
pub(super) struct FakeFile {
    pub version: FileStamp,
    pub document: Result<Document>,
    pub image: Result<(Vec<u8>, &'static str)>,
}

/// What a fake project's reviews answer.
#[derive(Clone)]
pub(super) struct FakeReviews {
    pub header: Result<ReviewHeader>,
    pub comment: Result<CommentId>,
    pub updated: Result<()>,
    pub draft: Result<Draft>,
}

/// A review's header, `CR-1`, open.
pub(super) fn header() -> ReviewHeader {
    ReviewHeader {
        id: ReviewId("r1".into()),
        reference: ReviewRef("CR-1".into()),
        number: 1,
        title: "Look".into(),
        status: Status::Waiting,
        tasks: Vec::new(),
        author: None,
        reviewers: Vec::new(),
        created: "2026-11-17T10:00:00Z".into(),
        updated: "2026-11-17T10:00:00Z".into(),
    }
}

/// [`header`]'s page: its round `round`, no files, chains or drafts, nothing the reader may do.
pub(super) fn page(round: u32) -> ReviewPage {
    ReviewPage {
        review: header(),
        summary: String::new(),
        branch: None,
        rounds: Vec::new(),
        chains: Vec::new(),
        drafts: Vec::new(),
        view: ReviewView {
            round,
            against: None,
            files: Vec::new(),
            now: false,
        },
        needs_you: false,
        you: "Ana".into(),
        can: std::collections::BTreeMap::new(),
    }
}

impl Default for FakeReviews {
    fn default() -> Self {
        Self {
            header: Ok(header()),
            comment: Ok(CommentId("c1".into())),
            updated: Ok(()),
            draft: Ok(draft()),
        }
    }
}

/// Item `IN-<n>`, open, as Ana noted it
pub(super) fn inbox_item(n: u64) -> InboxItem {
    InboxItem::new(n, "Note", "Ana", "2026-11-17T10:00:00Z", None)
}

/// Item `IN-<n>` after a change, in a project without a key
pub(super) fn changed_item(n: u64) -> ChangedItem {
    ChangedItem {
        item: inbox_item(n),
        project_key: None,
    }
}

/// Item `IN-<n>` as a listing shows it, its tasks not read
pub(super) fn shown_item(n: u64) -> ShownItem {
    ShownItem {
        item: inbox_item(n),
        project_key: None,
        task_states: None,
    }
}

/// A listing of these items, all open
pub(super) fn inbox_page(items: Vec<ShownItem>) -> InboxPage {
    InboxPage {
        created: items.len(),
        items,
        discarded: 0,
        injected: 0,
    }
}

/// A note `id` by Ana
pub(super) fn reply(id: &str) -> InboxReply {
    InboxReply {
        id: id.into(),
        kind: ReplyKind::Note,
        by: "Ana".into(),
        at: "2026-11-17T10:00:00Z".into(),
        body: "One task.".into(),
        answers: None,
        from_project: None,
    }
}

/// A document of the working copy at `path`
pub(super) fn document(path: &str) -> Document {
    Document {
        path: path.into(),
        kind: DocumentKind::Markdown,
        language: None,
        text: Some("# A\n".into()),
        document: "# A\n".into(),
        line_offset: 0,
        lines: 1,
        bytes: 4,
        modified_at: Some("2026-11-17T10:00:00Z".into()),
        tracked: Some(true),
        commit: Some("aaaa".into()),
        revision: None,
        submodule: None,
    }
}

/// A file's stamp at version `n`: one of `n` bytes
pub(super) const fn file_at(n: u64) -> FileStamp {
    FileStamp {
        size: n,
        modified: 1,
    }
}

/// A store whose task file, archive and claims store are at these versions (none: not there), with one working copy
pub(super) fn store_at(
    tasks: Option<u64>,
    archive: Option<u64>,
    claims: Option<u64>,
) -> StoreStamp {
    let main = WorkingCopy {
        path: "/p".into(),
        branch: Some("main".into()),
        main: true,
    };
    StoreStamp {
        tasks: tasks.map(file_at),
        archive: archive.map(file_at),
        claims: claims.map(file_at),
        copies: vec![CopyStamp(main, tasks.map(file_at))],
        ..StoreStamp::default()
    }
}

/// A workspace's list at version `n`
pub(super) fn listing_at(n: u64) -> ListingStamp {
    ListingStamp {
        workspace: Some(atm_common::Revision::counted(n)),
        ..ListingStamp::default()
    }
}

/// A fake project.
#[derive(Clone)]
pub(super) struct FakeProject {
    pub stamp: StoreStamp,
    /// Its clock's time ([`FAKE_NOW`] by default)
    pub now: i64,
    pub tasks: Result<TaskSnapshot>,
    /// What its stats answer (ATM-722)
    pub stats: Result<ProjectStats>,
    pub others: ProjectVersions,
    pub claims: Vec<Claim>,
    pub worktrees: Vec<WorktreeCopy>,
    /// Its logo's version (none: its file not there), content type and bytes
    pub logo: Option<(Option<FileStamp>, &'static str, Vec<u8>)>,
    /// Its files by path; any other path is `NotFound`
    pub files: Vec<(String, Result<FakeFile>)>,
    pub head: Option<String>,
    /// What its reviews answer; an error refuses to open the project as the user
    pub reviews: Result<FakeReviews>,
    /// A file at a revision: what any is
    pub at_revision: Result<Document>,
    /// An image at a revision: what any is
    pub image_at: Result<(Vec<u8>, &'static str)>,
    /// What listing its reviews answers
    pub listed: Result<ReviewList>,
    /// What a review's page answers
    pub page: Result<ReviewPage>,
    /// What a live review's page is made from (ATM-607): none, a page that isn't tagged
    pub live_stamp: Result<Option<LivePageStamp>>,
    /// What listing its inbox answers (ATM-761)
    pub inbox: Result<InboxPage>,
    /// What a change of its inbox answers: the item an item's change gives, the reply a reply gives; an error
    /// refuses to open the project as the user
    pub inbox_changes: Result<Result<(ChangedItem, InboxReply)>>,
    /// What *Asked of you* answers (ATM-814)
    pub asked: Result<Vec<AskedItem>>,
    /// What its timeline answers (ATM-816)
    pub timeline: Result<Timeline>,
    /// What listing its documents answers (ATM-765)
    pub documents: Result<DocumentList>,
    /// What its documents' listing is made from: none without git
    pub documents_stamp: Result<Option<String>>,
}

impl Default for FakeProject {
    fn default() -> Self {
        Self {
            stamp: store_at(Some(1), None, Some(1)),
            now: FAKE_NOW,
            tasks: Ok(TaskSnapshot::default()),
            stats: Ok(ProjectStats::default()),
            others: ProjectVersions::default(),
            claims: Vec::new(),
            worktrees: Vec::new(),
            logo: None,
            files: Vec::new(),
            head: Some("aaaa".into()),
            reviews: Ok(FakeReviews::default()),
            at_revision: Ok(Document {
                revision: Some("t1".into()),
                modified_at: None,
                ..document("a.md")
            }),
            image_at: Ok((b"GIF89a".to_vec(), "image/gif")),
            listed: Ok(ReviewList {
                reviews: Vec::new(),
                unreadable: Vec::new(),
                you: "Ana".into(),
            }),
            page: Ok(page(1)),
            live_stamp: Ok(None),
            inbox: Ok(inbox_page(Vec::new())),
            inbox_changes: Ok(Ok((changed_item(1), reply("r1")))),
            asked: Ok(Vec::new()),
            timeline: Ok(Timeline::default()),
            documents: Ok(DocumentList {
                git: true,
                more: 0,
                documents: vec![DocumentSummary {
                    path: "README.md".into(),
                    title: "Read me".into(),
                    bytes: 10,
                    modified_at: "2026-11-17T10:00:00Z".into(),
                    tracked: true,
                }],
                submodules: Vec::new(),
            }),
            documents_stamp: Ok(Some("s1".into())),
        }
    }
}

/// A fake workspace.
#[derive(Clone, Default)]
pub(super) struct FakeWorkspace {
    pub stamp: ListingStamp,
    pub projects: Vec<ProjectListEntry>,
    pub search: SearchResults,
    /// Its projects by ID; any other is `NotFound("unknown project")`
    pub members: Vec<(String, Result<FakeProject>)>,
}

/// A fake atm-lib: its workspaces by ID (`default` among them), and the calls made of it.
#[derive(Clone, Default)]
pub(super) struct Fake {
    pub summary: WorkspaceList,
    pub workspaces: Vec<(String, FakeWorkspace)>,
    pub calls: Calls,
    /// What every workspaces' change answers instead of its own answer (ATM-841): atm-lib's refusal
    pub refuse: Option<Error>,
    /// A project added is one that was there already (`unchanged`), not `added`
    pub already_there: bool,
}

impl Fake {
    /// `default` and `work`, each listing `project` as `p1`.
    #[allow(clippy::needless_pass_by_value)] // reason: the tests build the project inline
    pub fn with(project: FakeProject) -> Self {
        let workspace = |id: &str| FakeWorkspace {
            stamp: listing_at(id.len() as u64),
            projects: vec![listed("p1", &format!("/{id}/p1"), false)],
            members: vec![("p1".into(), Ok(project.clone()))],
            ..FakeWorkspace::default()
        };
        Self {
            summary: WorkspaceList {
                workspaces: vec![WorkspaceOverview {
                    id: "default".into(),
                    projects: 1,
                    look: atm_common::WorkspaceLook::default(),
                }],
                recent: "default".into(),
            },
            workspaces: vec![
                ("default".into(), workspace("default")),
                ("work".into(), workspace("work")),
            ],
            calls: Calls::default(),
            refuse: None,
            already_there: false,
        }
    }

    /// `answer`, unless the fake refuses every change
    fn or_refused<T>(&self, answer: T) -> Result<T> {
        self.refuse.clone().map_or(Ok(answer), Err)
    }

    /// The server's routes on this fake; and its calls, to look at.
    pub fn projects(self) -> (Projects, Calls) {
        let calls = self.calls.clone();
        (Projects::of(self), calls)
    }
}

/// A project of a workspace's list, `id` in the folder `path`, called by its ID upper-cased; a missing one has no
/// summary.
pub(super) fn listed(id: &str, path: &str, missing: bool) -> ProjectListEntry {
    ProjectListEntry {
        id: Some(id.into()),
        name: Some(id.to_uppercase()),
        path: path.into(),
        missing,
        summary: None,
        worktrees: Vec::new(),
        logo: None,
    }
}

/// An entry for the project `id`, in the folder `/<id>`.
fn entry(id: &str) -> ProjectEntry {
    ProjectEntry::from_value(json!({"id": id, "path": format!("/{id}")})).expect("a path")
}

/// `fake` as a route gets it, its calls recorded from here on.
pub(super) fn bound(fake: FakeProject) -> (Box<dyn ProjectSource>, Calls) {
    let calls = Calls::default();
    let project = Box::new(RecordingFake {
        fake,
        id: "p1".into(),
        calls: calls.clone(),
    });
    (project, calls)
}

/// A fake, with the calls it records.
struct RecordingFake<T> {
    fake: T,
    id: String,
    calls: Calls,
}

impl Source for Fake {
    fn summary(&self) -> WorkspaceList {
        self.summary.clone()
    }

    fn workspace(&self, id: &str) -> Option<Box<dyn WorkspaceSource>> {
        self.workspaces
            .iter()
            .find(|(w, _)| w == id)
            .map(|(w, fake)| {
                Box::new(RecordingFake {
                    fake: fake.clone(),
                    id: w.clone(),
                    calls: self.calls.clone(),
                }) as Box<dyn WorkspaceSource>
            })
    }

    fn default_workspace(&self) -> Box<dyn WorkspaceSource> {
        self.workspace("default").expect("the fake has default")
    }

    fn opened(&self, id: &str) {
        self.calls.note(Call::Opened(id.into()));
    }

    fn changes(&self) -> &dyn WorkspaceChanges {
        self
    }

    fn now(&self) -> i64 {
        FAKE_NOW
    }
}

impl WorkspaceChanges for Fake {
    fn create_workspace(&self, new: &NewWorkspace) -> Result<WorkspaceEdit> {
        self.calls.note(Call::CreateWorkspace(new.clone()));
        self.or_refused(WorkspaceEdit {
            workspace: new.id.clone(),
            created: true,
            look: atm_common::WorkspaceLook::default(),
            order: None,
        })
    }

    fn change_workspace(&self, id: &str, change: &WorkspaceChange) -> Result<WorkspaceEdit> {
        self.calls
            .note(Call::ChangeWorkspace(id.into(), change.clone()));
        self.or_refused(WorkspaceEdit {
            workspace: id.into(),
            created: false,
            look: atm_common::WorkspaceLook {
                name: Some("Changed".into()),
                ..atm_common::WorkspaceLook::default()
            },
            order: None,
        })
    }

    fn delete_workspace(&self, id: &str) -> Result<()> {
        self.calls.note(Call::DeleteWorkspace(id.into()));
        self.or_refused(())
    }

    fn add_known_project(&self, id: &str, known: &KnownProject) -> Result<AddedProject> {
        self.calls
            .note(Call::AddKnownProject(id.into(), known.clone()));
        let result = if self.already_there {
            Registration::Unchanged
        } else {
            Registration::Added
        };
        self.or_refused(AddedProject {
            result,
            project: Some(entry(&known.project)),
            damaged: None,
            set_up: None,
        })
    }

    fn remove_project(&self, id: &str, project: &str) -> Result<RemovedProject> {
        self.calls
            .note(Call::RemoveProject(id.into(), project.into()));
        self.or_refused(RemovedProject {
            removed: entry(project),
            damaged: None,
        })
    }
}

impl WorkspaceSource for RecordingFake<FakeWorkspace> {
    fn id(&self) -> String {
        self.id.clone()
    }

    fn projects(&self) -> ProjectList<'_> {
        ProjectList {
            stamp: self.fake.stamp.clone(),
            projects: Box::new(|| {
                self.calls.note(Call::ListedProjects(self.id.clone()));
                self.fake.projects.clone()
            }),
        }
    }

    fn search(&self, query: &str) -> SearchResults {
        self.calls
            .note(Call::Searched(self.id.clone(), query.into()));
        self.fake.search.clone()
    }

    /// Its listing's projects, as entries
    fn members(&self) -> Vec<ListedProject> {
        self.calls.note(Call::Members(self.id.clone()));
        self.fake
            .projects
            .iter()
            .map(|p| ListedProject {
                entry: ProjectEntry::from_value(
                    json!({"id": p.id, "name": p.name, "path": p.path}),
                )
                .expect("a path"),
                missing: p.missing,
            })
            .collect()
    }

    fn project(&self, id: &str) -> Result<Box<dyn ProjectSource>> {
        self.calls.note(Call::Project(self.id.clone(), id.into()));
        let (_, found) = self
            .fake
            .members
            .iter()
            .find(|(p, _)| p == id)
            .ok_or_else(|| Error::NotFound("unknown project".into()))?;
        Ok(Box::new(RecordingFake {
            fake: found.clone()?,
            id: id.into(),
            calls: self.calls.clone(),
        }))
    }

    fn now(&self) -> i64 {
        FAKE_NOW
    }
}

impl RecordingFake<FakeProject> {
    fn file(&self, path: &str) -> Result<FakeFile> {
        self.fake.files.iter().find(|(p, _)| p == path).map_or_else(
            || Err(Error::NotFound(format!("no {path}"))),
            |(_, f)| f.clone(),
        )
    }
}

impl ProjectSource for RecordingFake<FakeProject> {
    fn stamp(&self) -> &StoreStamp {
        &self.fake.stamp
    }

    fn now(&self) -> i64 {
        self.fake.now
    }

    fn tasks(&self, filters: &Filters) -> Result<TaskSnapshot> {
        self.calls.note(Call::Tasks(filters.clone()));
        self.fake.tasks.clone()
    }

    fn stats(&self, query: &StatsQuery) -> Result<ProjectStats> {
        self.calls.note(Call::Stats(query.clone()));
        self.fake.stats.clone()
    }

    fn others_version(&self) -> ProjectVersions {
        self.calls.note(Call::OthersVersion);
        self.fake.others.clone()
    }

    fn claims(&self) -> Vec<Claim> {
        self.calls.note(Call::Claims);
        self.fake.claims.clone()
    }

    fn worktrees(&self) -> Vec<WorktreeCopy> {
        self.calls.note(Call::Worktrees);
        self.fake.worktrees.clone()
    }

    fn logo(&self) -> Option<(Option<FileStamp>, &'static str)> {
        self.fake
            .logo
            .as_ref()
            .map(|(stamp, kind, _)| (*stamp, *kind))
    }

    fn read_logo(&self) -> Option<Vec<u8>> {
        self.calls.note(Call::ReadLogo);
        // An empty logo stands for one that can't be read
        self.fake
            .logo
            .as_ref()
            .map(|(_, _, bytes)| bytes.clone())
            .filter(|bytes| !bytes.is_empty())
    }

    fn file_version(&self, path: &str) -> Result<FileStamp> {
        self.calls.note(Call::FileVersion(path.into()));
        self.file(path).map(|f| f.version)
    }

    fn head(&self) -> Option<String> {
        self.calls.note(Call::Head);
        self.fake.head.clone()
    }

    fn document(&self, path: &str) -> Result<Document> {
        self.calls.note(Call::Document(path.into()));
        self.file(path)?.document
    }

    fn documents(&self, query: &str) -> Result<DocumentList> {
        self.calls.note(Call::Documents(query.into()));
        self.fake.documents.clone()
    }

    fn documents_stamp(&self) -> Result<Option<String>> {
        self.calls.note(Call::DocumentsStamp);
        self.fake.documents_stamp.clone()
    }

    fn document_at(&self, path: &str, revision: &str) -> Result<Document> {
        self.calls
            .note(Call::DocumentAt(path.into(), revision.into()));
        self.fake.at_revision.clone()
    }

    fn reviews(&self, query: &ReviewQuery) -> Result<ReviewList> {
        self.calls.note(Call::Reviews(query.clone()));
        self.fake.listed.clone()
    }

    fn review(
        &self,
        review: &ReviewRef,
        round: Option<u32>,
        against: Option<u32>,
    ) -> Result<ReviewPage> {
        self.calls
            .note(Call::Review(review.clone(), round, against));
        self.fake.page.clone()
    }

    fn live_review_stamp(
        &self,
        _review: &ReviewRef,
        _round: Option<u32>,
        _against: Option<u32>,
    ) -> Result<Option<LivePageStamp>> {
        self.fake.live_stamp.clone()
    }

    fn image(&self, path: &str) -> Result<(Vec<u8>, &'static str)> {
        self.calls.note(Call::Image(path.into()));
        self.file(path)?.image
    }

    fn image_at(&self, path: &str, revision: &str) -> Result<(Vec<u8>, &'static str)> {
        self.calls.note(Call::ImageAt(path.into(), revision.into()));
        self.fake.image_at.clone()
    }

    fn reviews_as_user(&self) -> Result<Box<dyn ReviewChanges>> {
        self.calls.note(Call::AsUser);
        Ok(Box::new(RecordingFake {
            fake: self.fake.reviews.clone()?,
            id: self.id.clone(),
            calls: self.calls.clone(),
        }))
    }

    fn inbox(&self, which: Listing, archived: bool) -> Result<InboxPage> {
        self.calls.note(Call::Inbox(which, archived));
        self.fake.inbox.clone()
    }

    fn asked_of(&self) -> Result<Vec<AskedItem>> {
        self.calls.note(Call::Asked);
        self.fake.asked.clone()
    }

    fn timeline(&self, window: Window, bucket: Option<Bucket>, now: i64) -> Result<Timeline> {
        self.calls
            .note(Call::Timeline(self.id.clone(), window, bucket, now));
        self.fake.timeline.clone()
    }

    fn inbox_as_user(&self) -> Result<Box<dyn InboxChanges>> {
        self.calls.note(Call::InboxAsUser);
        Ok(Box::new(RecordingFake {
            fake: FakeInbox(self.fake.inbox_changes.clone()?),
            id: self.id.clone(),
            calls: self.calls.clone(),
        }))
    }
}

/// What a fake project's inbox changes answer: the item an item's change gives, the reply a reply gives.
pub(super) struct FakeInbox(Result<(ChangedItem, InboxReply)>);

impl FakeInbox {
    fn item(&self) -> Result<ChangedItem> {
        self.0.clone().map(|(item, _)| item)
    }
}

impl InboxChanges for RecordingFake<FakeInbox> {
    fn add_item(&mut self, item: &NewItem) -> Result<ChangedItem> {
        self.calls.note(Call::AddItem(item.clone()));
        self.fake.item()
    }

    fn edit_item(&mut self, id: &str, edit: &ItemEdit) -> Result<ChangedItem> {
        self.calls.note(Call::EditItem(id.into(), edit.clone()));
        self.fake.item()
    }

    fn decide_item(&mut self, id: &str, decision: &ItemDecision) -> Result<ChangedItem> {
        self.calls
            .note(Call::DecideItem(id.into(), decision.clone()));
        self.fake.item()
    }

    fn reply_to_item(&mut self, id: &str, reply: &ItemReply) -> Result<InboxReply> {
        self.calls.note(Call::ReplyToItem(id.into(), reply.clone()));
        self.fake.0.clone().map(|(_, reply)| reply)
    }
}

impl ReviewChanges for RecordingFake<FakeReviews> {
    fn open_review(&mut self, opening: ReviewOpening) -> Result<ReviewHeader> {
        self.calls.note(Call::OpenReview(opening));
        self.fake.header.clone()
    }

    fn close_review(
        &mut self,
        review: &ReviewRef,
        closing: &ReviewClosing,
    ) -> Result<ReviewHeader> {
        self.calls
            .note(Call::CloseReview(review.clone(), closing.clone()));
        self.fake.header.clone()
    }

    fn set_review_tasks(
        &mut self,
        review: &ReviewRef,
        tasks: &ReviewTasks,
    ) -> Result<ReviewHeader> {
        self.calls
            .note(Call::SetTasks(review.clone(), tasks.clone()));
        self.fake.header.clone()
    }

    fn submit_decision(&mut self, review: &ReviewRef, decision: &Decision) -> Result<ReviewHeader> {
        self.calls
            .note(Call::Decide(review.clone(), decision.clone()));
        self.fake.header.clone()
    }

    fn add_comment(&mut self, review: &ReviewRef, comment: NewComment) -> Result<CommentId> {
        self.calls.note(Call::Comment(review.clone(), comment));
        self.fake.comment.clone()
    }

    fn update_comment(
        &mut self,
        review: &ReviewRef,
        comment: &CommentId,
        update: CommentUpdate,
    ) -> Result<()> {
        self.calls
            .note(Call::UpdateComment(review.clone(), comment.clone(), update));
        self.fake.updated.clone()
    }

    fn reply_to_comment(
        &mut self,
        review: &ReviewRef,
        comment: &CommentId,
        reply: &NewReply,
    ) -> Result<CommentId> {
        self.calls
            .note(Call::Reply(review.clone(), comment.clone(), reply.clone()));
        self.fake.comment.clone()
    }

    fn poke_review(&mut self, review: &ReviewRef, poke: &NewPoke) -> Result<CommentId> {
        self.calls.note(Call::Poke(review.clone(), poke.clone()));
        self.fake.comment.clone()
    }

    fn list_drafts(&self, review: &ReviewRef) -> Result<Vec<Draft>> {
        self.calls.note(Call::Drafts(review.clone()));
        self.fake.draft.clone().map(|d| vec![d])
    }

    fn add_draft(&mut self, review: &ReviewRef, draft: NewDraft) -> Result<Draft> {
        self.calls.note(Call::AddDraft(review.clone(), draft));
        self.fake.draft.clone()
    }

    fn update_draft(
        &mut self,
        review: &ReviewRef,
        draft: &str,
        update: &DraftUpdate,
    ) -> Result<Draft> {
        self.calls.note(Call::UpdateDraft(
            review.clone(),
            draft.to_string(),
            update.clone(),
        ));
        self.fake.draft.clone()
    }

    fn remove_draft(&mut self, review: &ReviewRef, draft: &str) -> Result<()> {
        self.calls
            .note(Call::RemoveDraft(review.clone(), draft.to_string()));
        self.fake.updated.clone()
    }
}

/// A draft, `d1`, on the review as a whole.
pub(super) fn draft() -> Draft {
    Draft {
        id: "d1".into(),
        at: "2026-11-19T10:00:00Z".into(),
        body: "Why?".into(),
        place: Place::Comment {
            path: None,
            lines: None,
            side: atm_lib::reviews::Side::New,
            quote: None,
            round: Some(1),
        },
        unfinished: false,
    }
}

/// Each of atm-lib's refusals, with the status a route answers it with.
pub(super) fn refusals() -> [(Error, StatusCode); 6] {
    [
        (Error::Invalid("malformed".into()), StatusCode::BAD_REQUEST),
        (Error::NotFound("no such".into()), StatusCode::NOT_FOUND),
        (
            Error::TooLarge("too large".into()),
            StatusCode::PAYLOAD_TOO_LARGE,
        ),
        (Error::Refused("not shown".into()), StatusCode::FORBIDDEN),
        (Error::Conflict("claimed".into()), StatusCode::CONFLICT),
        (Error::failed("broken"), StatusCode::INTERNAL_SERVER_ERROR),
    ]
}

/// No headers.
pub(super) fn plain() -> HeaderMap {
    HeaderMap::new()
}

/// A request that has the version `tag` already.
pub(super) fn having(tag: &str) -> HeaderMap {
    let mut request = HeaderMap::new();
    request.insert(
        header::IF_NONE_MATCH,
        HeaderValue::from_str(tag).expect("a tag"),
    );
    request
}

/// An answer, read back.
pub(super) struct Answer {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl Answer {
    /// The body as JSON (Null when it isn't JSON).
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }

    /// The body as JSON, without `generated_at`, which is the fake's time, first.
    ///
    /// # Panics
    /// The body isn't stamped with the fake's time, first: the test fails.
    pub fn unstamped(&self) -> Value {
        let mut body = self.json();
        if let Some(map) = body.as_object_mut() {
            assert_eq!(
                map.keys().next().map(String::as_str),
                Some("generated_at"),
                "stamped first"
            );
            assert_eq!(map.shift_remove("generated_at"), Some(json!(FAKE_NOW_ISO)));
        }
        body
    }

    /// The header `name`, or an empty text.
    pub fn header(&self, name: &str) -> &str {
        self.headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
    }

    /// The `ETag`.
    pub fn tag(&self) -> String {
        self.header("etag").to_string()
    }
}

/// `response`, read.
pub(super) fn answer(response: Response) -> Answer {
    let status = response.status();
    let headers = response.headers().clone();
    let body = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a runtime")
        .block_on(axum::body::to_bytes(response.into_body(), usize::MAX))
        .expect("the body")
        .to_vec();
    Answer {
        status,
        headers,
        body,
    }
}
