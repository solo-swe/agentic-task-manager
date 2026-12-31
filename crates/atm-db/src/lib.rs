//! The store interface, and its implementations: jsongit (the task files, their lock, the merge driver, migrations, the claims store) and memory.
//!
//! Part of atm's Rust port (T-415): docs/porting-to-rust.md, docs/layered-architecture.md, docs/guides/rust.md.

#![cfg_attr(
    test,
    allow(clippy::disallowed_types, reason = "a test writes the JSON it means")
)]

pub use atm_fs::git;
pub(crate) mod change_set;
pub mod collection_parts;
pub mod customization_store;
pub mod folder;
pub mod interface;
#[allow(
    clippy::disallowed_types,
    reason = "the JSON store: its files are JSON, read, merged and migrated as such"
)]
pub mod jsongit;
mod known_stores;
#[allow(
    clippy::disallowed_types,
    reason = "the stores held whole match a query on their records' JSON fields"
)]
mod listing;
pub mod local_record;
pub mod logo;
pub mod machine_store;
#[allow(
    clippy::disallowed_types,
    reason = "the tests' store: seeded with the JSON a test writes"
)]
pub mod memory;
pub mod open;
pub mod page_query;
pub mod readme;
pub mod record_query;
pub mod registry;
pub mod server_record_store;
pub mod settings_entry;
mod sidedb;
pub mod stamp;
pub mod state_files;
pub mod store_registry;
pub mod subscription;
pub mod task_reads;
pub mod task_store;
pub mod undo_store;
pub mod view;
pub mod watch_store;
pub mod working;
pub mod workspace_store;

pub(crate) use change_set::ChangeSet;
pub use change_set::TaskPlace;
pub use customization_store::{
    CustomizationStore, FileCustomizationStore, MemoryCustomizationStore,
};
pub use interface::{
    ArchiveSupport, Dao, HeldValue, Problems, Replica, ReplicaSupport, StatusIdSupport,
    StorageReport, Store, StoreCapabilities, StoredSize, TaskBranchSupport,
};
pub use jsongit::JsonGitStore;
pub use jsongit::hooks::{HookState, RewriteHook, rewrite_hook_warning};
pub use jsongit::local::JsonGitLocalRecord;
pub use jsongit::maintenance::{
    KeysMigration, LegacyTaskFile, Migration, RenumberedTask, StoreMaintenance, StoreSetup,
    TaskPaths, merge_store_file, tasks_on_base_branch,
};
pub use known_stores::{DEFAULT_STORE, register_known_stores};
pub use local_record::{LocalChange, LocalRecord};
pub use machine_store::{FileMachineStore, MachineStore, MemoryMachineStore};
pub use memory::{MemoryLocalRecord, MemoryStore, SharedMemoryStore};
pub use open::project_config;
pub use page_query::{ElementFilter, SprintFilter, TaskIdPage, TaskPageQuery, task_page};
pub use record_query::{
    Change, ChangeBatch, Condition, Direction, Field, FieldCounts, FieldTest, FieldValue, KIND,
    OrderKey, PLACE, Page, Query, READY, READY_UNSURE,
};
pub use server_record_store::{
    FileServerRecordStore, MemoryServerRecordStore, ServerRecordStore, ServerStartLock,
};
pub use stamp::{CopyStamp, StoreStamp};
pub use store_registry::{StoreFactory, StoreReadiness, StoreRegistry, UserStep};
pub use subscription::{OnChange, Subscription, poll_stamp};
pub use task_store::TaskStore;
pub use undo_store::{FileUndoStore, MemoryUndoStore, UndoStore};
pub use view::StoreView;
pub use watch_store::{FileWatchStore, MemoryWatchStore, WatchKey, WatchStore};
pub use workspace_store::{
    FileWorkspaceStore, LookEdit, MemoryWorkspaceStore, WorkspaceChangeReport, WorkspaceStore,
};

#[cfg(test)]
pub(crate) mod test_support;
