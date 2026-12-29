use std::collections::HashMap;
use std::ops::{Deref, DerefMut};
use std::sync::{Mutex, PoisonError};

use atm_common::{Collection, ProjectAddress, Result};
use deadpool::unmanaged::{Object, Pool};

use crate::{AtmRuntime, Project};

/// Who a kept project works as: atm's own actor, as the runtime finds it, or the user at the machine (the page's
/// changes, ATM-572).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectRole {
    Atm,
    User,
}

/// What a kept project is: where it is, the collection it works on (its own when none is named), and who it works as.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PoolKey {
    pub address: ProjectAddress,
    pub collection: Option<Collection>,
    pub role: ProjectRole,
}

impl PoolKey {
    /// The project it names, opened in `runtime`: on its collection, working as its role.
    ///
    /// # Errors
    /// As [`AtmRuntime::open_project`]; another collection than its own in a project that has none.
    pub fn opened(&self, runtime: &AtmRuntime) -> Result<Project> {
        let mut project = runtime.open_project(&self.address)?;
        if let Some(collection) = self.collection {
            project = project.on_collection(collection)?;
        }
        Ok(match self.role {
            ProjectRole::Atm => project,
            ProjectRole::User => as_user(project),
        })
    }
}

fn as_user(project: Project) -> Project {
    let user = match project.root() {
        Some(root) => crate::actor::user_identity(project.runtime(), root),
        None => crate::actor::machine_user(project.environment().as_ref()),
    };
    project.with_actor(Some(user))
}

/// The most projects kept open for one key, however many requests had one at once.
pub const KEPT_PER_KEY: usize = 16;

/// The projects a long-running atm (its service) keeps open between the requests that use them (ATM-1361): a request
/// takes one, and gives it back when it is done with it, so its stores stay open. Closing a store can wait on its
/// remote, which no request then does. A project taken again forgets what it read, so it reads the data as it is now,
/// and runs its folder's checks again: one that fails them now is closed, and the request opens the project as if none
/// were kept, refused as a new one would be (I11).
#[derive(Default)]
pub struct ProjectPool {
    pools: Mutex<HashMap<PoolKey, Pool<Project>>>,
}

impl ProjectPool {
    /// A project of `key`: one kept, or else one `open` opens, kept while fewer than [`KEPT_PER_KEY`] are. Another
    /// request may take the one just opened first: `open` opens this request one of its own then.
    ///
    /// # Errors
    /// What `open` refuses.
    pub fn take(&self, key: PoolKey, open: impl Fn() -> Result<Project>) -> Result<HeldProject> {
        let pool = self
            .pools
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(key)
            .or_insert_with(|| Pool::new(KEPT_PER_KEY))
            .clone();
        if let Ok(mut kept) = pool.try_get() {
            if kept.renewed().is_ok() {
                return Ok(HeldProject::Kept(kept));
            }
            drop(Object::take(kept));
        }
        let opened = open()?;
        Ok(match pool.try_add(opened) {
            Ok(()) => match pool.try_get() {
                Ok(kept) => HeldProject::Kept(kept),
                Err(_) => HeldProject::Own(open()?),
            },
            Err((opened, _)) => HeldProject::Own(opened),
        })
    }

    /// How many projects of `key` are kept, taken or not.
    #[must_use]
    pub fn kept(&self, key: &PoolKey) -> usize {
        self.pools
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key)
            .map_or(0, |pool| pool.status().size)
    }
}

/// A project a request works with: one its pool keeps, given back when it goes, or its own, closed when it goes.
pub enum HeldProject {
    Kept(Object<Project>),
    Own(Project),
}

impl Deref for HeldProject {
    type Target = Project;

    fn deref(&self) -> &Project {
        match self {
            Self::Kept(kept) => kept,
            Self::Own(own) => own,
        }
    }
}

impl DerefMut for HeldProject {
    fn deref_mut(&mut self) -> &mut Project {
        match self {
            Self::Kept(kept) => kept,
            Self::Own(own) => own,
        }
    }
}

#[cfg(test)]
mod tests;
