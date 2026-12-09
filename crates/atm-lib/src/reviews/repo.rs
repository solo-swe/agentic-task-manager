//! Which git repository a review is in: the project's, or a submodule's (ATM-583).

use super::{Error, Project, Result};

/// A repository's submodules, as the rules choosing a review's repository read them (ATM-918): git's
/// ([`atm_vcs::GitVcs`]) in atm, a fake in the unit tests. Each method is [`atm_vcs::GitVcs`]'s of the same name.
pub trait Submodules: Clone {
    /// The folder of the submodule `dir` is in, from the repository's root; none when it is in none.
    fn submodule_containing(&self, dir: &std::path::Path) -> Option<String>;
    /// The submodule checked out at `folder`, a repository of its own; none when there is none there.
    fn submodule_at(&self, folder: &str) -> Option<Self>;
}

/// A project's version control, whatever it is (ATM-918): git in atm, a fake in a test.
impl Submodules for atm_vcs::Vcs {
    fn submodule_containing(&self, dir: &std::path::Path) -> Option<String> {
        (**self).submodule_containing(dir)
    }
    fn submodule_at(&self, folder: &str) -> Option<Self> {
        (**self).submodule_at(folder)
    }
}

impl Submodules for atm_vcs::GitVcs {
    fn submodule_containing(&self, dir: &std::path::Path) -> Option<String> {
        atm_vcs::GitVcs::submodule_containing(self, dir)
    }
    fn submodule_at(&self, folder: &str) -> Option<Self> {
        atm_vcs::GitVcs::submodule_at(self, folder)
    }
}

/// The project's git, for a review's rounds.
///
/// # Errors
/// The project isn't in a git repository: reviews are of changes in git.
pub fn vcs(project: &Project) -> Result<atm_vcs::Vcs> {
    project.vcs().filter(|v| v.in_repository()).ok_or_else(|| {
        Error::failed("reviews are of changes in git: this project isn't in a git repository")
    })
}
/// The repository a round made in `cwd` is of (ATM-583): in a submodule, the submodule's (its revisions and
/// uncommitted changes are its own), its files named as the project has them; else the project's (`vcs`).
///
/// # Errors
/// `cwd` is in a submodule nested in another one: rounds are of the project's repository or a submodule of it.
pub fn repository_here<V: Submodules>(vcs: &V, cwd: &std::path::Path) -> Result<V> {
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
pub fn repository_of_files<V: Submodules>(vcs: &V, paths: &[String]) -> Result<V> {
    let mut found: Option<Option<String>> = None;
    for path in paths {
        // The outermost folder on the way that is a submodule, if any
        let parts: Vec<&str> = path.split('/').collect();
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
    use std::path::Path;

    /// A repository with submodules by folder (each one its own, maybe with its own), and the folder `cwd` is in
    #[derive(Debug, Clone, Default, PartialEq)]
    struct FakeRepository {
        name: String,
        submodules: Vec<(String, FakeRepository)>,
        containing: Option<String>,
    }

    fn named(name: &str) -> FakeRepository {
        FakeRepository {
            name: name.into(),
            ..FakeRepository::default()
        }
    }

    impl Submodules for FakeRepository {
        fn submodule_containing(&self, _: &Path) -> Option<String> {
            self.containing.clone()
        }
        fn submodule_at(&self, folder: &str) -> Option<Self> {
            self.submodules
                .iter()
                .find(|(f, _)| f == folder)
                .map(|(_, s)| s.clone())
        }
    }

    fn project_with_lib() -> FakeRepository {
        FakeRepository {
            submodules: vec![("lib".into(), named("lib"))],
            ..named("project")
        }
    }

    #[test]
    fn a_round_made_in_a_submodule_is_of_its_repository() {
        let project = project_with_lib();
        assert_eq!(
            repository_here(&project, Path::new(".")).unwrap().name,
            "project"
        );
        let in_lib = FakeRepository {
            containing: Some("lib".into()),
            ..project_with_lib()
        };
        assert_eq!(
            repository_here(&in_lib, Path::new("lib/src")).unwrap().name,
            "lib"
        );
        // In a submodule of a submodule: none the project has at that folder
        let nested = FakeRepository {
            containing: Some("lib/inner".into()),
            ..project_with_lib()
        };
        let refused = repository_here(&nested, Path::new("lib/inner")).unwrap_err();
        assert!(matches!(refused, Error::Invalid(_)));
        assert!(
            refused
                .to_string()
                .starts_with("lib/inner is in a submodule inside another one")
        );
    }

    #[test]
    fn files_reviewed_whole_are_read_from_the_one_repository_they_are_all_in() {
        let project = project_with_lib();
        let of = |paths: &[&str]| {
            let paths: Vec<String> = paths.iter().map(|p| (*p).to_owned()).collect();
            repository_of_files(&project, &paths)
        };
        assert_eq!(of(&["a.md", "docs/b.md"]).unwrap().name, "project");
        assert_eq!(of(&["lib/a.md", "lib/docs/b.md"]).unwrap().name, "lib");
        assert_eq!(of(&[]).unwrap().name, "project");
        // A folder named like it, not under it: the project's
        assert_eq!(of(&["library/a.md"]).unwrap().name, "project");
        let mixed = of(&["a.md", "lib/b.md"]).unwrap_err();
        assert!(matches!(mixed, Error::Invalid(_)));
        assert!(
            mixed
                .to_string()
                .starts_with("these files are in different repositories")
        );
    }
}
