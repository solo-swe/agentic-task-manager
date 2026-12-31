//! atm's domain: tasks and their states, claims, the loop, sprints, releases, components, the archive, settings, projects, documents and the agents' skills. Takes the store through its interface.
//!
//! Part of atm's Rust port (T-415): docs/porting-to-rust.md, docs/layered-architecture.md, docs/guides/rust.md.

#![cfg_attr(
    test,
    allow(clippy::disallowed_types, reason = "a test writes the JSON it means")
)]

pub mod actor;
#[allow(
    clippy::disallowed_types,
    reason = "what an agent harness sends a hook and reads back: its JSON, whatever the harness"
)]
pub mod agent_hooks;
pub mod agent_work;
pub mod agents;
pub mod archive;
pub mod change_watches;
pub mod changes;
pub mod check;
pub mod claims;
pub mod clashes;
pub mod code;
pub mod commit_location;
pub mod components;
pub mod config;
pub mod convert;
pub mod customization;
pub mod delete;
pub mod in_flight;
pub mod kanban_page;
pub mod list_page;
pub mod tab_changes;
pub mod tab_pages;
/// A project's files for the document viewer: the atm-docs component (docs/code-review-design.md §3.1).
pub use atm_docs as documents;
pub mod edit;
pub mod foreign;
pub mod inbox;
pub mod leases;
pub mod lifecycle;
pub mod login_item;
mod lookup;
pub mod loop_rules;
pub mod machines;
pub mod maintenance;
pub mod page_types;
mod pages;
pub mod project;
pub mod project_pool;
pub mod query;
pub mod releases;
pub mod remote;
pub mod review_drafts;
pub mod review_keys;
pub mod review_listen;
pub mod review_pages;
pub mod review_requests;
pub mod reviews;
pub mod runtime;
pub mod schemes;
pub mod settings;
pub mod shown;
pub mod snapshot;
pub mod sprints;
pub mod state;
pub mod stats;
pub mod status;
pub mod store_switch;
pub mod stores;
pub mod summary;
pub mod sync;
pub mod sync_line;
pub mod tally;
pub mod task_branches;
pub mod task_detail;
pub mod task_digest;
pub mod task_graph;
pub mod task_history;
pub mod tasks;
/// What a test reads to check a project's data whole, in atm-lib and in a front end's unit tests.
#[cfg(any(test, feature = "memory"))]
pub mod test_reads;
pub mod timeline;
pub mod undo;
pub mod vocabulary;
pub mod waiting;
pub mod work;
pub mod workspaces;
pub mod worktrees;

/// Where a task is kept, working or archived, as a [`changes::RecordWrite`] names it.
pub use atm_db::TaskPlace;
/// Being told of changes (a workspace's, a project's): the store's subscriptions, how it hears of them its own.
pub use atm_db::subscription::{OnChange, Subscription};
pub use config::AtmConfig;
pub use project::{Project, ProjectRuntime};
pub use runtime::AtmRuntime;
pub use stores::{StoreRegistry, register_known_stores};
pub use workspaces::{Workspace, Workspaces};

/// A project's task data in memory: a front end's unit tests list it in a [`runtime::MemoryRuntime`]
/// (`MemoryRuntime::of(tasks)`) and run their commands on the project it opens (`open("p1")`).
#[cfg(feature = "memory")]
pub use atm_db::MemoryStore;

/// Workspaces in memory: a front end's unit tests build an [`AtmRuntime`] of them, listing memory projects.
#[cfg(feature = "memory")]
pub use atm_db::MemoryWorkspaceStore;

/// A project's reviews in memory: given to a front end's test project with
/// [`runtime::MemoryRuntime::with_reviews`].
#[cfg(feature = "memory")]
pub use atm_review::memory::MemoryStore as ReviewMemoryStore;

/// A project's version control, mocked: given to a front end's test project with
/// [`runtime::MemoryRuntime::with_vcs`], for what reads a repository (documents, review rounds): a
/// [`FakeRepository`]'s files and commits, or a mock's answers.
#[cfg(feature = "memory")]
pub use atm_vcs::fake::{FakeRepository, WorkingCopyFile};
#[cfg(feature = "memory")]
pub use atm_vcs::{MockVersionControl, Vcs};
