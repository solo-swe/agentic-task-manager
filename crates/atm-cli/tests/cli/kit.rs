use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::Command;

use atm_common::Task;
use atm_common::review::{ReviewHeader, Status};
use atm_common::test_dir::TestDir;
use serde::Deserialize;

const ATM: &str = env!("CARGO_BIN_EXE_atm");
const AGENT: &str = "claude:kit1";
const HARNESS_MARKERS: [&str; 8] = [
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDECODE",
    "CODEX_THREAD_ID",
    "CODEX_SANDBOX",
    "GEMINI_CLI",
    "GEMINI_SESSION_ID",
    "OPENCODE",
    "AI_AGENT",
];

pub struct CommandOutput {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl CommandOutput {
    pub fn said(&self) -> String {
        format!("{}{}", self.stdout, self.stderr)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Actor {
    Agent,
    Person,
}

pub struct ProjectClone {
    path: PathBuf,
    home: PathBuf,
    remote: PathBuf,
    unreachable: PathBuf,
}

#[derive(Deserialize)]
struct ListedReview {
    review: ReviewHeader,
}

impl ProjectClone {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn run_atm(&self, actor: Actor, args: &[&str]) -> CommandOutput {
        let mut command = Command::new(ATM);
        command
            .args(args)
            .current_dir(&self.path)
            .env("ATM_HOME", &self.home)
            .env("ATM_CONFIG", self.home.join("no-config"))
            .env_remove("ATM_STATE_DIR")
            .env_remove("ATM_NOW")
            .env_remove("ATM_AGENT");
        for marker in HARNESS_MARKERS {
            command.env_remove(marker);
        }
        if actor == Actor::Agent {
            command.env("ATM_AGENT", AGENT);
        }
        let output = command.output().expect("atm runs");
        CommandOutput {
            code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }

    pub fn atm(&self, args: &[&str]) -> String {
        self.atm_as(Actor::Agent, args)
    }

    pub fn atm_as(&self, actor: Actor, args: &[&str]) -> String {
        let output = self.run_atm(actor, args);
        assert_eq!(
            output.code,
            Some(0),
            "atm {} in {}: {}",
            args.join(" "),
            self.path.display(),
            output.stderr
        );
        output.stdout
    }

    pub fn git(&self, args: &[&str]) -> String {
        git_in(&self.path, args)
    }

    pub fn pull(&self) {
        self.git(&["pull", "-q", "--no-rebase", "origin", "main"]);
    }

    pub fn push(&self) {
        self.git(&["push", "-q", "origin", "main"]);
    }

    pub fn commit_everything(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
    }

    pub fn has_uncommitted_changes(&self) -> bool {
        !self.git(&["status", "--porcelain"]).is_empty()
    }

    pub fn take_offline(&self) {
        let unreachable = self.unreachable.to_string_lossy().into_owned();
        self.git(&["remote", "set-url", "origin", &unreachable]);
    }

    pub fn bring_online(&self) {
        let remote = self.remote.to_string_lossy().into_owned();
        self.git(&["remote", "set-url", "origin", &remote]);
    }

    pub fn write(&self, rest: &str, content: &str) {
        let file = self.path.join(rest);
        std::fs::create_dir_all(file.parent().expect("a file in the clone"))
            .expect("the clone is writable");
        std::fs::write(file, content).expect("the clone is writable");
    }

    pub fn read(&self, rest: &str) -> Option<String> {
        std::fs::read_to_string(self.path.join(rest)).ok()
    }

    pub fn tasks(&self) -> Vec<Task> {
        serde_json::from_str(&self.atm(&["task", "list", "--json"]))
            .expect("atm task list --json is tasks")
    }

    pub fn status_of_task_named(&self, name: &str) -> Option<String> {
        self.tasks()
            .iter()
            .find(|task| task.name() == Some(name))
            .and_then(|task| task.status().map(|status| status.as_str().to_owned()))
    }

    pub fn status_of_review(&self, reference: &str) -> Option<Status> {
        let listed: Vec<ListedReview> =
            serde_json::from_str(&self.atm(&["review", "list", "--json"]))
                .expect("atm review list --json is reviews");
        listed
            .into_iter()
            .find(|listed| listed.review.reference.to_string() == reference)
            .map(|listed| listed.review.status)
    }
}

pub struct TwoClones {
    _folder: TestDir,
    pub a: ProjectClone,
    pub b: ProjectClone,
}

pub fn git_in(folder: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(folder)
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {} in {}: {}",
        args.join(" "),
        folder.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn set_identity(folder: &Path, name: &str) {
    git_in(
        folder,
        &["config", "user.email", &format!("{name}@example.com")],
    );
    git_in(folder, &["config", "user.name", &format!("atm {name}")]);
    git_in(folder, &["config", "commit.gpgsign", "false"]);
}

pub fn a_pushed_project_on_task_files_with_tasks_alpha_beta_and_review_cr1_and_a_second_clone()
-> TwoClones {
    let folder = TestDir::new();
    let home = folder.path().join("home");
    let remote = folder.path().join("remote.git");
    let unreachable = folder.path().join("unreachable.git");
    std::fs::create_dir_all(&home).expect("the folder is writable");
    git_in(
        folder.path(),
        &[
            "init",
            "-q",
            "--bare",
            "-b",
            "main",
            &remote.to_string_lossy(),
        ],
    );
    let clone = |name: &str| ProjectClone {
        path: folder.path().join(name),
        home: home.clone(),
        remote: remote.clone(),
        unreachable: unreachable.clone(),
    };
    let a = clone("a");
    std::fs::create_dir_all(a.path()).expect("the folder is writable");
    a.git(&["init", "-q", "-b", "main"]);
    set_identity(a.path(), "a");
    a.git(&["remote", "add", "origin", &remote.to_string_lossy()]);
    a.write(
        "meta.json",
        r#"{"project": "Switch", "key": "SWI", "review": "none"}"#,
    );
    a.atm(&["db", "init", "--meta-file", "meta.json"]);
    a.atm(&["db", "migrate"]);
    std::fs::remove_file(a.path().join("meta.json")).expect("meta.json was written");
    a.atm(&["task", "add", "--name", "Alpha", "--type", "feature"]);
    a.atm(&["task", "add", "--name", "Beta", "--type", "feature"]);
    a.write("a.txt", "one\n");
    a.commit_everything("setup");
    a.write("a.txt", "one\ntwo\n");
    a.commit_everything("a change");
    a.atm(&[
        "review",
        "create",
        "--title",
        "A change",
        "--range",
        "HEAD~1..HEAD",
    ]);
    a.commit_everything("its review");
    a.push();
    let b = clone("b");
    git_in(
        folder.path(),
        &[
            "clone",
            "-q",
            &remote.to_string_lossy(),
            &b.path().to_string_lossy(),
        ],
    );
    set_identity(b.path(), "b");
    TwoClones {
        _folder: folder,
        a,
        b,
    }
}

pub fn known_failure(task: &str, scenario: impl FnOnce()) {
    let outcome = catch_unwind(AssertUnwindSafe(scenario));
    assert!(
        outcome.is_err(),
        "this scenario passes now: remove known_failure(\"{task}\") from it"
    );
    eprintln!("known failure, until {task}: the scenario above still fails");
}
