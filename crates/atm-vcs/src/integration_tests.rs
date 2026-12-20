//! atm-vcs' integration tests, through git on throwaway repositories, by the concern of the code they test: the shared
//! fixtures, and the tests of the crate as a whole, are here. What it works out without git is `tests`.

use super::*;
use atm_common::ObjectId;

mod blame;
mod changes;
mod commit;
mod files;
mod history;
mod keep;
mod merge;
mod range_comparison;
mod remote;

/// A folder of its own, removed when the test ends.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch() -> Scratch {
    // A count too: tests run at once, and two can start in the same nanosecond
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let count = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "atm-vcs-git-{}-{count}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    // Without Windows' `\\?\` prefix, as atm and git name the folder
    Scratch(atm_common::pathtext::canonical(&dir).unwrap())
}

/// The version control of the working copy at `dir`, on the machine's git: what these tests go through.
pub(crate) fn on_system_git(dir: &Path) -> GitVcs {
    GitVcs::with_git(dir, Git::system())
}

/// Run git in `cwd`, which must work: its output.
fn git(cwd: &Path, args: &[&str]) -> String {
    on_system_git(cwd).step(args, false).unwrap()
}

/// A repository at `dir`, with a committer of its own (commit runs git as users do, without `-c`).
fn init(dir: &Path) -> GitVcs {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q", "-b", "main"]);
    for (key, value) in [
        ("user.name", "t"),
        ("user.email", "t@example.com"),
        ("commit.gpgsign", "false"),
        ("protocol.file.allow", "always"),
    ] {
        git(dir, &["config", key, value]);
    }
    on_system_git(dir)
}

fn write(vcs: &GitVcs, relative: &str, text: &str) {
    let path = vcs.root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn commit_all(vcs: &GitVcs, message: &str) -> ObjectId {
    git(&vcs.root, &["add", "-A"]);
    git(&vcs.root, &["commit", "-q", "-m", message]);
    object(&git(&vcs.root, &["rev-parse", "HEAD"]))
}

/// What git answered with, as the object it names.
fn object(id: &str) -> ObjectId {
    ObjectId::parse(id).unwrap()
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(ToString::to_string).collect()
}

/// The paths in the repository `names` are.
fn project_paths(names: &[&str]) -> Vec<atm_common::ProjectPath> {
    names
        .iter()
        .map(|name| atm_common::ProjectPath::parse(name).unwrap())
        .collect()
}

/// A revision, by a name or ID the test has.
fn r(name: &str) -> Rev {
    Rev::new(name).unwrap()
}

#[test]
fn outside_a_repository_git_answers_nothing() {
    let dir = scratch();
    std::fs::write(dir.0.join("a.txt"), "a").unwrap();
    let vcs = on_system_git(&dir.0);
    assert!(!vcs.in_repository());
    assert_eq!(vcs.head(), None);
    assert_eq!(vcs.tracked("a.txt"), None);
    assert!(!vcs.ignored("a.txt"));
    assert_eq!(vcs.submodule_of("a.txt"), None);
    assert_eq!(vcs.remote_url(), None);
    assert_eq!(vcs.default_base(), "main");
    assert_eq!(vcs.resolve(&Rev::head()), None);
}
