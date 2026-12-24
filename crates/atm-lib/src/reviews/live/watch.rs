use std::path::{Path, PathBuf};
use std::sync::Arc;

use atm_common::Result;
use atm_db::subscription::{OnChange, PathFilter, Subscription, watch_tree_where};
use atm_vcs::Vcs;

pub(super) fn working_copy(vcs: Vcs, root: &Path, on_change: OnChange) -> Result<Subscription> {
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let inside = root.clone();
    let keep: PathFilter =
        Arc::new(move |paths: &[PathBuf]| super::shows_change(&vcs, &inside, paths));
    watch_tree_where(&[root], keep, on_change)
}
