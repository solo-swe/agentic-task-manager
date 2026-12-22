//! The store interface, and its implementations: jsongit (the task files, their lock, the merge driver, migrations, the claims store) and memory.
//!
//! Part of atm's Rust port (T-415): docs/porting-to-rust.md, docs/layered-architecture.md, docs/guides/rust.md.

// Running git, the lock and the folder watcher are atm-fs's, shared with the review store (ATM-563); here under their
// old paths
pub use atm_fs::git;
pub mod customization_store;
pub mod draft_store;
pub mod folder;
pub mod interface;
pub mod jsongit;
pub mod local_record;
pub mod logo;
pub mod machine_store;
pub mod memory;
pub mod open;
pub mod readme;
pub mod registry;
pub mod server_record_store;
pub mod sidedb;
pub mod stamp;
pub mod subscription;
pub mod watch_store;
pub mod working;
pub mod workspace_store;

pub use customization_store::{
    CustomizationStore, FileCustomizationStore, MemoryCustomizationStore,
};
pub use draft_store::{DraftKey, DraftStore, FileDraftStore, MemoryDraftStore};
pub use interface::{Store, StoredSize, TaskBranchSupport};
pub use jsongit::JsonGitStore;
pub use jsongit::hooks::{HookState, RewriteHook, rewrite_hook_warning};
pub use jsongit::local::JsonGitLocalRecord;
pub use jsongit::maintenance::{
    KeysMigration, LegacyTaskFile, Migration, RenumberedTask, StoreMaintenance, StoreSetup,
    TaskPaths, merge_store_file,
};
pub use local_record::{LocalChange, LocalRecord};
pub use machine_store::{FileMachineStore, MachineStore, MemoryMachineStore};
pub use memory::{MemoryLocalRecord, MemoryStore, SharedMemoryStore};
pub use open::{StoreKind, folder_config, open_local_record, open_store};
pub use server_record_store::{
    FileServerRecordStore, MemoryServerRecordStore, ServerRecordStore, ServerStartLock,
};
pub use stamp::{CopyStamp, StoreStamp};
pub use subscription::{OnChange, Subscription, poll_stamp};
pub use watch_store::{FileWatchStore, MemoryWatchStore, WatchKey, WatchStore};
pub use workspace_store::{
    FileWorkspaceStore, LookEdit, MemoryWorkspaceStore, WorkspaceChangeReport, WorkspaceStore,
};

#[cfg(test)]
pub(crate) mod test_support;
