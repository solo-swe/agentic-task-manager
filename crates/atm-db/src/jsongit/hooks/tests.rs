//! The rewrite hook in a folder of the test's own, git scripted: where it goes, what it keeps, and what it leaves.

use std::sync::Arc;

use atm_common::TASK_DIR;
use atm_common::test_dir::TestDir;
use atm_fs::git::scripted::ScriptedGit;

use super::{HOOK, HookState, PREVIOUS_HOOK, hook_text, install_rewrite_hook, rewrite_hook};
use crate::jsongit::paths::{Paths, find_paths};
use crate::test_support::{outside_git, scripted};

/// git in a repository whose hooks are in `hooks` (relative to the root), a folder git tracks when `committed`
fn git_with_hooks(hooks: &str, committed: bool) -> ScriptedGit {
    let git = ScriptedGit::new()
        .answers(&["rev-parse", "--git-dir"], ".git")
        .answers(&["rev-parse", "--git-path", "hooks"], &format!("{hooks}\n"));
    // Not committed: `ls-files` left unscripted, so it fails, as for a path git doesn't track
    if committed {
        git.answers_starting(&["ls-files", "--error-unmatch"], hooks)
    } else {
        git
    }
}

fn paths_on(dir: &TestDir, git: ScriptedGit) -> Paths {
    std::fs::create_dir_all(dir.path().join(TASK_DIR)).unwrap();
    find_paths(dir.path(), &scripted(&Arc::new(git))).unwrap()
}

fn read(dir: &TestDir, path: &str) -> String {
    std::fs::read_to_string(dir.path().join(path)).unwrap_or_default()
}

#[test]
fn outside_git_there_is_no_hook_to_install() {
    let dir = TestDir::new();
    let paths = find_paths(dir.path(), &outside_git()).unwrap();
    assert_eq!(rewrite_hook(&paths), None);
    assert_eq!(install_rewrite_hook(&paths).unwrap(), None);
}

/// In the clone's own hooks folder: atm's hook, running this atm, executable; once there, it is current and left
#[test]
fn the_hook_goes_in_the_clone_s_hooks_folder_once() {
    let dir = TestDir::new();
    let paths = paths_on(&dir, git_with_hooks(".git/hooks", false));
    let found = install_rewrite_hook(&paths).unwrap().unwrap();
    assert_eq!((found.state, found.committed), (HookState::Missing, false));
    let text = read(&dir, ".git/hooks/post-rewrite");
    assert_eq!(text, hook_text(false));
    assert!(text.contains("vcs rewritten \"$1\""), "{text}");
    assert!(!text.contains("command -v atm"), "this atm, by its path");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.path().join(".git/hooks/post-rewrite"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0o111, "executable");
    }
    assert_eq!(rewrite_hook(&paths).unwrap().state, HookState::Current);
    assert_eq!(
        install_rewrite_hook(&paths).unwrap().unwrap().state,
        HookState::Current
    );
}

/// A committed hooks folder (core.hooksPath): the hook written there, running the atm on the PATH, for the project to
/// commit; it doesn't stage it
#[test]
fn a_committed_hooks_folder_gets_a_hook_running_the_atm_on_the_path() {
    let dir = TestDir::new();
    let paths = paths_on(&dir, git_with_hooks(".githooks", true));
    let found = install_rewrite_hook(&paths).unwrap().unwrap();
    assert!(found.committed);
    assert_eq!(found.folder, dir.path().join(".githooks"));
    let text = read(&dir, ".githooks/post-rewrite");
    assert_eq!(text, hook_text(true));
    assert!(
        text.contains("command -v atm >/dev/null 2>&1 || exit 0"),
        "{text}"
    );
    assert!(text.contains("| atm vcs rewritten"), "{text}");
}

/// A hook there before atm's is kept, renamed, and atm's runs it first; a second install leaves both
#[test]
fn a_hook_there_already_is_kept_and_run_first() {
    let dir = TestDir::new();
    let paths = paths_on(&dir, git_with_hooks(".git/hooks", false));
    std::fs::create_dir_all(dir.path().join(".git/hooks")).unwrap();
    std::fs::write(
        dir.path().join(".git/hooks").join(HOOK),
        "#!/bin/sh\necho mine\n",
    )
    .unwrap();
    assert_eq!(rewrite_hook(&paths).unwrap().state, HookState::Other);
    install_rewrite_hook(&paths).unwrap();
    assert_eq!(
        read(&dir, &format!(".git/hooks/{PREVIOUS_HOOK}")),
        "#!/bin/sh\necho mine\n"
    );
    let text = read(&dir, ".git/hooks/post-rewrite");
    assert!(
        text.contains(&format!("\"$hooks/{PREVIOUS_HOOK}\" \"$@\"")),
        "{text}"
    );
    install_rewrite_hook(&paths).unwrap();
    assert_eq!(
        read(&dir, &format!(".git/hooks/{PREVIOUS_HOOK}")),
        "#!/bin/sh\necho mine\n",
        "kept once"
    );
}

/// Another hook, with one kept already (atm's was replaced since): atm touches neither
#[test]
fn another_hook_with_one_kept_already_is_left_alone() {
    let dir = TestDir::new();
    let paths = paths_on(&dir, git_with_hooks(".git/hooks", false));
    let hooks = dir.path().join(".git/hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    std::fs::write(hooks.join(HOOK), "#!/bin/sh\necho theirs\n").unwrap();
    std::fs::write(hooks.join(PREVIOUS_HOOK), "#!/bin/sh\necho mine\n").unwrap();
    assert_eq!(
        install_rewrite_hook(&paths).unwrap().unwrap().state,
        HookState::OtherWithPrevious
    );
    assert_eq!(
        read(&dir, ".git/hooks/post-rewrite"),
        "#!/bin/sh\necho theirs\n"
    );
    assert_eq!(
        read(&dir, &format!(".git/hooks/{PREVIOUS_HOOK}")),
        "#!/bin/sh\necho mine\n"
    );
}

/// The doctor's warning for each state the hook can be in: none when current, what installs it otherwise
#[test]
fn the_doctor_warns_of_a_hook_that_isn_t_atm_s_current_one() {
    let at = |state| super::RewriteHook {
        folder: std::path::PathBuf::from("/shop/.git/hooks"),
        committed: false,
        state,
    };
    assert_eq!(super::rewrite_hook_warning(&at(HookState::Current)), None);
    for (state, why) in [
        (HookState::Missing, "isn't installed"),
        (HookState::Outdated, "was written by another atm"),
        (HookState::Other, "is another hook"),
    ] {
        let warning = super::rewrite_hook_warning(&at(state)).unwrap();
        assert!(warning.contains(why), "{warning}");
        assert!(
            warning.ends_with("review comments won't follow amends and rebases; `atm vcs hooks install rewrite` installs it"),
            "{warning}"
        );
    }
    let blocked = super::rewrite_hook_warning(&at(HookState::OtherWithPrevious)).unwrap();
    assert!(
        blocked.ends_with(&format!(
            "once {PREVIOUS_HOOK} is gone, `atm vcs hooks install rewrite` installs it"
        )),
        "{blocked}"
    );
}

/// atm's hook as another atm wrote it: rewritten as this one writes it
#[test]
fn an_outdated_atm_hook_is_rewritten() {
    let dir = TestDir::new();
    let paths = paths_on(&dir, git_with_hooks(".git/hooks", false));
    let hooks = dir.path().join(".git/hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    let older = hook_text(false).replace("vcs rewritten", "vcs rewritten --old");
    std::fs::write(hooks.join(HOOK), older).unwrap();
    assert_eq!(rewrite_hook(&paths).unwrap().state, HookState::Outdated);
    install_rewrite_hook(&paths).unwrap();
    assert_eq!(read(&dir, ".git/hooks/post-rewrite"), hook_text(false));
    assert!(!hooks.join(PREVIOUS_HOOK).exists(), "atm's own is not kept");
}
