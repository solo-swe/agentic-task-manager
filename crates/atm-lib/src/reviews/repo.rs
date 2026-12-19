//! Which git repository a review is in: the project's, or a submodule's (ATM-583).

use atm_vcs::Vcs;

use super::{Error, Project, Result};

/// The project's git, for a review's rounds.
///
/// # Errors
/// `Refused`: the project isn't in a git repository, and reviews are of changes in git (the request's to change, not
/// atm's failure).
pub fn vcs(project: &Project) -> Result<Vcs> {
    project.vcs().filter(|v| v.in_repository()).ok_or_else(|| {
        Error::Refused(
            "reviews are of changes in git: this project isn't in a git repository".into(),
        )
    })
}
/// The repository a round made in `cwd` is of (ATM-583): in a submodule, the submodule's (its revisions and
/// uncommitted changes are its own), its files named as the project has them; else the project's (`vcs`).
///
/// # Errors
/// `cwd` is in a submodule nested in another one: rounds are of the project's repository or a submodule of it.
pub fn repository_here(vcs: &Vcs, cwd: &std::path::Path) -> Result<Vcs> {
    match vcs.submodule_containing(cwd) {
        None => Ok(vcs.clone()),
        Some(folder) => vcs.submodule_at(&folder).ok_or_else(|| {
            Error::Invalid(format!(
                "{folder} is in a submodule inside another one: review from the outer submodule's folder, or the project's"
            ))
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use atm_vcs::MockVersionControl;
    use std::path::Path;
    use std::sync::Arc;

    /// A submodule checked out at `lib`, known by its folder
    fn lib() -> Vcs {
        let mut git = MockVersionControl::new();
        git.expect_shown_folder()
            .return_const(Some("lib".to_owned()));
        Vcs::new(Arc::new(git))
    }

    /// The project's repository, with `lib` checked out, `cwd` in the submodule `containing` (none: in the project's)
    fn project(containing: Option<&str>) -> Vcs {
        let mut git = MockVersionControl::new();
        git.expect_shown_folder().return_const(None);
        git.expect_submodule_at()
            .returning(|folder| (folder == "lib").then(lib));
        git.expect_submodule_containing()
            .return_const(containing.map(String::from));
        Vcs::new(Arc::new(git))
    }

    #[test]
    fn a_round_made_in_a_submodule_is_of_its_repository() {
        let here = |containing| repository_here(&project(containing), Path::new("x"));
        assert_eq!(here(None).unwrap().shown_folder(), None);
        assert_eq!(
            here(Some("lib")).unwrap().shown_folder().as_deref(),
            Some("lib")
        );
        // In a submodule of a submodule: none the project has at that folder
        let refused = here(Some("lib/inner")).unwrap_err();
        assert!(matches!(refused, Error::Invalid(_)));
        assert!(
            refused
                .to_string()
                .starts_with("lib/inner is in a submodule inside another one")
        );
    }
}
