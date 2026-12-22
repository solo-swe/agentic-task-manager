//! How a workspace's project is opened from its address (ADR-013 §5): an extension point, one [`ProjectScheme`] per URI
//! scheme, in a registry fixed in code ([`ProjectSchemes`]), so a workspace file can name only a scheme atm has. The
//! `file` scheme opens a folder as its config file says; the `memory` scheme, a test's projects built from memory
//! stores.

use std::collections::BTreeMap;
use std::sync::Arc;

use atm_common::project_address::FILE_SCHEME;
use atm_common::{Error, ProjectAddress, Result};

use crate::Project;
use crate::project::ProjectRuntime;

#[cfg(any(test, feature = "memory"))]
mod memory;

#[cfg(any(test, feature = "memory"))]
pub use memory::MEMORY_SCHEME;
#[cfg(any(test, feature = "memory"))]
pub(crate) use memory::{MemoryProject, MemoryScheme};

/// Opens the projects of one scheme.
pub trait ProjectScheme: Send + Sync {
    /// The scheme its addresses have.
    fn scheme(&self) -> &'static str;

    /// The project at `address`, of this scheme, run in `runtime`; with `tolerant`, a malformed task file is read as far
    /// as it can be (to show it, T-377).
    ///
    /// # Errors
    /// No project there, or one that can't be opened.
    fn open(
        &self,
        address: &ProjectAddress,
        runtime: Arc<dyn ProjectRuntime>,
        tolerant: bool,
    ) -> Result<Project>;
}

/// The projects in folders: the one whose root its version control names for the folder (atm-vcs), opened as the
/// config file at that root says ([`Project::open`]), its address its root's.
pub struct FileScheme;

impl ProjectScheme for FileScheme {
    fn scheme(&self) -> &'static str {
        FILE_SCHEME
    }

    fn open(
        &self,
        address: &ProjectAddress,
        runtime: Arc<dyn ProjectRuntime>,
        tolerant: bool,
    ) -> Result<Project> {
        let folder = address
            .folder()
            .ok_or_else(|| Error::Invalid(format!("{address}: not a folder's address")))?;
        let config = atm_db::project_config(&atm_vcs::project_root(&folder, runtime.git()))?;
        let root = config.root().map(|root| ProjectAddress::of_folder(&root));
        Project::open(config, runtime, root, tolerant)
    }
}

/// The schemes one atm opens projects of, by scheme.
#[derive(Clone)]
pub struct ProjectSchemes(BTreeMap<&'static str, Arc<dyn ProjectScheme>>);

impl ProjectSchemes {
    /// The folders' scheme alone: a real run's.
    #[must_use]
    pub fn files() -> Self {
        Self(BTreeMap::new()).with(Arc::new(FileScheme))
    }

    /// The same, and `scheme` (in the place of one of its scheme).
    #[must_use]
    pub fn with(mut self, scheme: Arc<dyn ProjectScheme>) -> Self {
        self.0.insert(scheme.scheme(), scheme);
        self
    }

    /// The project at `address`, opened by its scheme, run in `runtime`.
    ///
    /// # Errors
    /// `Invalid` for a scheme there is none of; else what the scheme refuses.
    pub fn open(
        &self,
        address: &ProjectAddress,
        runtime: Arc<dyn ProjectRuntime>,
        tolerant: bool,
    ) -> Result<Project> {
        let scheme = self.0.get(address.scheme()).ok_or_else(|| {
            Error::Invalid(format!(
                "{address}: atm opens no {}: projects",
                address.scheme()
            ))
        })?;
        scheme.open(address, runtime, tolerant)
    }
}

#[cfg(test)]
mod tests;
