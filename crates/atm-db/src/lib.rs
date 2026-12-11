//! The store interface, and its implementations: jsongit (the task files, their lock, the merge driver, migrations, the claims store) and memory.
//!
//! Part of atm's Rust port (T-415): docs/porting-to-rust.md, docs/layered-architecture.md, docs/guides/rust.md.

// Running git, the lock and the folder watcher are atm-fs's, shared with the review store (ATM-563); here under their
// old paths
pub use atm_fs::git;
pub mod interface;
pub mod jsongit;
pub mod memory;
pub mod open;
pub mod registry;
pub mod stamp;
pub mod subscription;
pub mod working;
pub mod workspace_store;

pub use interface::Store;
pub use jsongit::JsonGitStore;
pub use memory::{MemoryStore, SharedMemoryStore};
pub use open::{StoreKind, folder_config, open_store};
pub use stamp::{CopyStamp, StoreStamp};
pub use subscription::{OnChange, Subscription, poll_stamp};
pub use workspace_store::{
    FileWorkspaceStore, LookEdit, MemoryWorkspaceStore, WorkspaceChangeReport, WorkspaceStore,
};

#[cfg(test)]
pub(crate) mod test_support {
    use std::sync::Arc;

    use atm_fs::git::scripted::ScriptedGit;
    use atm_fs::git::{Git, GitCommands};

    /// The git of a folder outside any repository: every question fails, as git's does there, and nothing is started.
    pub(crate) fn outside_git() -> Git {
        Git::of(Arc::new(ScriptedGit::new()) as Arc<dyn GitCommands>)
    }

    /// The git that answers from `script`.
    pub(crate) fn scripted(script: &Arc<ScriptedGit>) -> Git {
        Git::of(Arc::clone(script) as Arc<dyn GitCommands>)
    }
}
