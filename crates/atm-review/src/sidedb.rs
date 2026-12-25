pub mod items;
pub mod schema;
pub mod store;

use std::sync::{Arc, Mutex};

use atm_common::{Clock, ProjectConfig, Result};

use crate::ReviewStore;

pub(crate) const KEY: &str = store::SidedbReviewStore::KEY;

pub(crate) fn open_store(
    config: &ProjectConfig,
    clock: Arc<dyn Clock>,
    _git: atm_fs::git::Git,
) -> Result<Arc<Mutex<dyn ReviewStore + Send>>> {
    Ok(Arc::new(Mutex::new(store::SidedbReviewStore::open(
        config, clock,
    )?)))
}
