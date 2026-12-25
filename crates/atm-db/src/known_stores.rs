use atm_fs::git::Git;

use crate::StoreRegistry;
use crate::jsongit::JsonGitStore;

/// The key of the store a project's configuration names none for.
pub const DEFAULT_STORE: &str = JsonGitStore::KEY;

/// `registry` with every store this atm has, and the local record.
#[must_use]
pub fn register_known_stores(mut registry: StoreRegistry, git: &Git) -> StoreRegistry {
    crate::jsongit::register(&mut registry, git);
    // ast-grep-ignore: sidedb-stays-in-its-module-rust
    crate::sidedb::register(&mut registry);
    registry
}

#[cfg(test)]
mod tests;
