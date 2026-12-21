//! Where commits are (ATM-1165, ADR-017 §2): for each, a branch that holds it, whether the base branch holds it, and the
//! first tag that does; read for many commits at once, by three runs of `git name-rev`, whatever their number.

use std::collections::HashMap;

use atm_common::{BranchName, CommitSha, Result, TagName};

use crate::GitVcs;

/// Commits git is given on one command line: under Windows' 32,767 characters with full SHAs.
const COMMITS_PER_RUN: usize = 400;

/// Where one commit is, as the repository's refs hold it now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommitPlace {
    /// A local branch whose history holds it, the nearest (`git name-rev`'s choice); none when no branch does.
    pub branch: Option<BranchName>,
    /// Whether the base branch holds it, locally or as `origin` has it, as last fetched.
    pub in_base: bool,
    /// The tag nearest to it among those that hold it: for a release's tags, the first release with it.
    pub release: Option<TagName>,
}

/// The refs a run of `git name-rev` names commits by.
enum RefSet<'a> {
    Branches,
    Tags,
    /// One branch, local or `origin`'s.
    Base(&'a BranchName),
}

impl RefSet<'_> {
    fn patterns(&self) -> Vec<String> {
        match self {
            Self::Branches => vec!["--refs=refs/heads/*".into()],
            Self::Tags => vec!["--refs=refs/tags/*".into()],
            Self::Base(branch) => vec![
                format!("--refs=refs/heads/{branch}"),
                format!("--refs=refs/remotes/origin/{branch}"),
            ],
        }
    }
}

/// The ref a name-rev answer names, without its path from the ref (`~2`, `^0`, `~1^2`) and without the namespace git
/// may put before it (`tags/`, `heads/`, `remotes/`); none for `undefined`.
fn ref_of(answer: &str) -> Option<&str> {
    if answer == "undefined" {
        return None;
    }
    let name = answer.split(['~', '^']).next().unwrap_or(answer);
    let name = ["tags/", "heads/", "remotes/"]
        .iter()
        .find_map(|prefix| name.strip_prefix(prefix))
        .unwrap_or(name);
    (!name.is_empty()).then_some(name)
}

/// The commits of a name-rev's output (`<commit as given> <name>`, a line each), each with its name; a commit git
/// doesn't have is left out of the output (`Could not get object …`, on stderr), so out of the answer.
fn parse_names(output: &str) -> HashMap<String, Option<String>> {
    output
        .lines()
        .filter_map(|line| line.split_once(' '))
        .map(|(commit, name)| (commit.to_string(), ref_of(name.trim()).map(String::from)))
        .collect()
}

impl GitVcs {
    /// Each commit's name among `refs`, by the commit as given: `None` when none of them holds it; a commit git
    /// doesn't have isn't in the answer.
    fn names_among(
        &self,
        commits: &[CommitSha],
        refs: &RefSet<'_>,
    ) -> Result<HashMap<String, Option<String>>> {
        let patterns = refs.patterns();
        let mut out = HashMap::new();
        for chunk in commits.chunks(COMMITS_PER_RUN) {
            let mut args: Vec<&str> = vec!["name-rev"];
            args.extend(patterns.iter().map(String::as_str));
            // A commit is hexadecimal digits (`CommitSha`), never an option
            args.extend(chunk.iter().map(CommitSha::as_str));
            out.extend(parse_names(&self.step(&args, false)?));
        }
        Ok(out)
    }

    /// Where each of `commits` is (see the module), by commit; a commit git doesn't have is left out.
    ///
    /// # Errors
    /// When git can't be run, or fails.
    pub fn commit_places(
        &self,
        commits: &[CommitSha],
        base: &BranchName,
    ) -> Result<HashMap<CommitSha, CommitPlace>> {
        if commits.is_empty() {
            return Ok(HashMap::new());
        }
        let branches = self.names_among(commits, &RefSet::Branches)?;
        let in_base = self.names_among(commits, &RefSet::Base(base))?;
        let tags = self.names_among(commits, &RefSet::Tags)?;
        Ok(commits
            .iter()
            .filter_map(|commit| {
                let branch = branches.get(commit.as_str())?;
                let place = CommitPlace {
                    branch: branch.as_deref().and_then(|b| BranchName::parse(b).ok()),
                    in_base: in_base.get(commit.as_str()).is_some_and(Option::is_some),
                    release: tags
                        .get(commit.as_str())
                        .and_then(Option::as_deref)
                        .and_then(|t| TagName::parse(t).ok()),
                };
                Some((commit.clone(), place))
            })
            .collect())
    }
}

#[cfg(test)]
mod tests;
