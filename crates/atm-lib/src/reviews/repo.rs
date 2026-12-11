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

/// The repository files reviewed whole are read from (ATM-583): a submodule's when every file is in it, else the
/// project's (`vcs`).
///
/// # Errors
/// `Invalid` when the files are in different repositories: each repository's are a review of their own.
pub fn repository_of_files(vcs: &Vcs, paths: &[atm_common::ProjectPath]) -> Result<Vcs> {
    let mut found: Option<Option<String>> = None;
    for path in paths {
        // The outermost folder on the way that is a submodule, if any
        let parts: Vec<&str> = path.as_str().split('/').collect();
        let folder = (1..parts.len())
            .map(|n| parts[..n].join("/"))
            .find(|f| vcs.submodule_at(f).is_some());
        match &found {
            None => found = Some(folder),
            Some(first) if *first == folder => {}
            Some(_) => {
                return Err(Error::Invalid(
                    "these files are in different repositories (the project's and a submodule's): review each repository's files in a review of their own".into(),
                ));
            }
        }
    }
    match found.flatten() {
        None => Ok(vcs.clone()),
        Some(folder) => vcs
            .submodule_at(&folder)
            .ok_or_else(|| Error::failed(format!("{folder}: not a submodule here"))),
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

    #[test]
    fn files_reviewed_whole_are_read_from_the_one_repository_they_are_all_in() {
        let of = |paths: &[&str]| {
            let paths: Vec<atm_common::ProjectPath> = paths
                .iter()
                .map(|p| atm_common::ProjectPath::parse(p).unwrap())
                .collect();
            repository_of_files(&project(None), &paths).map(|v| v.shown_folder())
        };
        assert_eq!(of(&["a.md", "docs/b.md"]).unwrap(), None);
        assert_eq!(
            of(&["lib/a.md", "lib/docs/b.md"]).unwrap().as_deref(),
            Some("lib")
        );
        assert_eq!(of(&[]).unwrap(), None);
        // A folder named like it, not under it: the project's
        assert_eq!(of(&["library/a.md"]).unwrap(), None);
        let mixed = of(&["a.md", "lib/b.md"]).unwrap_err();
        assert!(matches!(mixed, Error::Invalid(_)));
        assert!(
            mixed
                .to_string()
                .starts_with("these files are in different repositories")
        );
    }
}
