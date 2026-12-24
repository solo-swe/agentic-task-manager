//! What the dashboard and atm say to each other, as TypeScript: the requests the page sends (ATM-1195) and the answers
//! it reads (ATM-1197), the app's commands and the REST routes alike. Written by `src/bin/export-types.rs`
//! (`cargo make types`) into `.generated/dashboard/api.ts` (the dashboard's `$generated/api`) before the dashboard is
//! built, so the page is checked against what atm reads and writes. Each type named here brings the types it holds.

use atm_common::document::{Document, DocumentList};
use atm_common::workspace_record::{AddedProject, PrunedProjects, RemovedProject};
use atm_common::{API_VERSION, Claim, Customization};
use specta::Types;
use specta_typescript::Typescript;

use crate::agent_work::AgentWork;
use crate::agents::{FolderSkills, SkillInstallReport};
use crate::changes::{CommentRequest, ThreadAnswer};
use crate::clashes::{ClashSettlement, ProjectClashes};
use crate::customization::{CustomizationAnswer, CustomizationSnapshot};
use crate::edit::{TaskEditAnswer, TaskEditRequest};
use crate::inbox::{AskedList, ItemAnswer, NewTask, StatusMove};
use crate::machines::{
    MachineAddition, MachineCatalog, MachineList, MachineRemoval, MachineSuggestionList,
    RemoteAddition, RemoteEntryRemoval, RemoteProjectMove,
};
use crate::releases::ReleaseViews;
use crate::remote::{ConnectionNotice, MachineNotice, RemoteChangeNotice, RemoteReply};
use crate::review_drafts::{DraftUpdate, NewDraft};
use crate::review_pages::{ReviewList, ReviewPage};
use crate::review_requests::{
    CommentAnswer, CommentUpdate, Decision, DraftRemoval, NewComment, NewPoke, NewReply,
    PokeAnswer, ReviewBaseline, ReviewClosing, ReviewDrafts, ReviewOpening, ReviewReopening,
    ReviewTasks,
};
use crate::reviews::{Annotations, ReviewHeader};
use crate::snapshot::TaskSnapshot;
use crate::sprints::SprintViews;
use crate::stats::ProjectStats;
use crate::sync_line::SyncAnswer;
use crate::tally::TaskTallies;
use crate::task_graph::TaskGraph;
use crate::task_history::TaskHistory;
use crate::timeline::{ProjectsTimeline, Timeline};
use crate::undo::{TaskChangesAnswer, UndoAnswer};
use crate::workspaces::{
    ClaimList, ProjectAddition, ProjectOrder, SearchResults, WorkspaceDeletion, WorkspaceEdit,
    WorkspaceList, WorkspaceMembers, WorkspaceProjects, WorktreeList,
};

/// The top of the file written: what made it, and that it isn't edited.
const HEADER: &str = "// What the dashboard and atm say to each other, written by `cargo make types` from atm-lib's types (ATM-1195).\n\
                      // Generated, never committed and never edited: change the Rust types instead.";

/// Every request the page sends and every answer typed so far.
#[must_use]
pub fn page_types() -> Types {
    Types::default()
        // The requests
        .register::<NewTask>()
        .register::<StatusMove>()
        .register::<TaskEditRequest>()
        .register::<ClashSettlement>()
        .register::<CommentRequest>()
        .register::<Customization>()
        .register::<ReviewOpening>()
        .register::<ReviewClosing>()
        .register::<ReviewTasks>()
        .register::<ReviewBaseline>()
        .register::<ReviewReopening>()
        .register::<Decision>()
        .register::<NewComment>()
        .register::<NewReply>()
        .register::<NewPoke>()
        .register::<CommentUpdate>()
        .register::<NewDraft>()
        .register::<DraftUpdate>()
        // The answers
        .register::<WorkspaceList>()
        .register::<WorkspaceMembers>()
        .register::<WorkspaceProjects>()
        .register::<TaskSnapshot>()
        .register::<SprintViews>()
        .register::<ReleaseViews>()
        .register::<Claim>()
        .register::<SearchResults>()
        .register::<ReviewList>()
        .register::<ReviewPage>()
        .register::<ReviewHeader>()
        .register::<Annotations>()
        .register::<CommentAnswer>()
        .register::<PokeAnswer>()
        .register::<ReviewDrafts>()
        .register::<DraftRemoval>()
        .register::<Document>()
        .register::<DocumentList>()
        .register::<ProjectStats>()
        .register::<SyncAnswer>()
        .register::<TaskTallies>()
        .register::<TaskGraph>()
        .register::<AgentWork>()
        .register::<TaskHistory>()
        .register::<ProjectClashes>()
        .register::<Timeline>()
        .register::<ProjectsTimeline>()
        .register::<WorkspaceEdit>()
        .register::<WorkspaceDeletion>()
        .register::<ProjectAddition>()
        .register::<AddedProject>()
        .register::<RemovedProject>()
        .register::<PrunedProjects>()
        .register::<ProjectOrder>()
        .register::<MachineList>()
        .register::<MachineSuggestionList>()
        .register::<MachineAddition>()
        .register::<MachineRemoval>()
        .register::<MachineCatalog>()
        .register::<RemoteAddition>()
        .register::<RemoteProjectMove>()
        .register::<RemoteEntryRemoval>()
        .register::<ConnectionNotice>()
        .register::<MachineNotice>()
        .register::<RemoteChangeNotice>()
        .register::<RemoteReply>()
        .register::<FolderSkills>()
        .register::<SkillInstallReport>()
        .register::<ClaimList>()
        .register::<WorktreeList>()
        .register::<AskedList>()
        .register::<ItemAnswer>()
        .register::<TaskEditAnswer>()
        .register::<ThreadAnswer>()
        .register::<TaskChangesAnswer>()
        .register::<UndoAnswer>()
        .register::<CustomizationSnapshot>()
        .register::<CustomizationAnswer>()
}

/// [`page_types`] as one TypeScript file, and the change API version they are (ATM-1196): `API_VERSION`, which the
/// page checks against whoami's before it sends a change.
///
/// # Errors
/// `Failed` with the exporter's message: a type TypeScript can't hold.
pub fn page_typescript() -> atm_common::Result<String> {
    let types = types_typescript()?;
    Ok(format!(
        "{types}\n/** The change API these types are (ATM-1196): a server of the same major, and at least this minor, reads them */\n\
         export const API_VERSION = \"{API_VERSION}\";\n"
    ))
}

/// [`page_types`] as TypeScript.
fn types_typescript() -> atm_common::Result<String> {
    // atm's counts, sizes and times in ms (usize, i64) as JavaScript's number, which holds them exactly: none comes
    // near 2^53. specta refuses them otherwise, for numbers that could
    let types = specta_util::Remapper::new()
        .dangerous_bigints_as_number()
        .remap_types(page_types());
    Typescript::default()
        .header(HEADER)
        .export(&types, specta_serde::Format)
        .map_err(|e| atm_common::Error::failed(format!("the page's types: {e}")))
}

#[cfg(test)]
mod tests;
