//! A project's root in a repository with a submodule, made with git for real.

use std::fs;
use std::path::Path;

use atm_common::{TASK_DIR, TASKS_FILE};

use super::project_root;
use atm_common::test_dir::TestDir;

/// ATM-583: in a submodule, the project is the superproject's, unless the submodule is an atm project itself
#[test]
fn in_a_submodule_the_root_is_the_superprojects_unless_it_has_its_own_tasks() {
    let run = |args: &[&str], cwd: &Path| {
        let mut all = vec!["-c", "user.name=t", "-c", "user.email=t@example.com"];
        all.extend_from_slice(args);
        assert!(
            atm_fs::git::Git::system().ask(&all, cwd).is_some(),
            "git {args:?}"
        );
    };
    let sub = TestDir::new();
    run(&["init", "-q"], sub.path());
    fs::write(sub.path().join("b.txt"), "b\n").unwrap();
    run(&["add", "-A"], sub.path());
    run(&["commit", "-q", "-m", "b"], sub.path());
    let project = TestDir::new();
    let root = atm_common::pathtext::real(project.path());
    run(&["init", "-q"], &root);
    fs::create_dir(root.join(TASK_DIR)).unwrap();
    fs::write(root.join(TASK_DIR).join(TASKS_FILE), "{}\n").unwrap();
    let source = sub.path().to_string_lossy().into_owned();
    run(
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            &source,
            "lib",
        ],
        &root,
    );
    fs::create_dir(root.join("lib/deeper")).unwrap();
    assert_eq!(
        project_root(&root.join("lib"), &crate::git::Git::system()),
        root
    );
    assert_eq!(
        project_root(&root.join("lib/deeper"), &crate::git::Git::system()),
        root
    );
    assert_eq!(project_root(&root, &crate::git::Git::system()), root);
    // A submodule with a task folder of its own is a project of its own
    fs::create_dir(root.join("lib").join(TASK_DIR)).unwrap();
    assert_eq!(
        project_root(&root.join("lib/deeper"), &crate::git::Git::system()),
        root.join("lib")
    );
    // A repository nobody includes stays its own root, task folder or not
    assert_eq!(
        project_root(sub.path(), &crate::git::Git::system()),
        atm_common::pathtext::real(sub.path())
    );
}
