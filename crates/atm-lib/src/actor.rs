//! Who works on a project (the actor, DM-4.5): the name changes are recorded as.
//!
//! The rules (which harness's markers win, a name given before a session, an agent never acting as a person) read the
//! environment they are given ([`Environment`]); the public functions give them the runtime's, and add what its git
//! says (the linked worktree, the user's name): a real run's the process's and the machine's, a test's its own.

use std::path::Path;

use atm_common::{Actor, AgentId, Environment, Harness};
use atm_db::jsongit::paths::{main_worktree, project_root};
use atm_fs::git::Git;
use atm_vcs::GitVcs;

use crate::project::ProjectRuntime;

/// A Claude Code session's identity: `claude:` and 8 characters of its ID; in a linked git worktree, also
/// `@<worktree folder>`, so agents in separate worktrees have identities of their own.
#[must_use]
pub fn session_identity(runtime: &dyn ProjectRuntime, session: &str, cwd: &Path) -> Actor {
    harness_session(runtime.git(), Harness::Claude, session, cwd)
}

/// 8 characters of `session` (letters, digits, `-` and `_` only; `session` when none are left).
fn session_part(session: &str) -> String {
    let id: String = session
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(8)
        .collect();
    if id.is_empty() { "session".into() } else { id }
}

/// A harness's session identity: [`session_part`], and `@<worktree folder>` in a linked git worktree.
fn harness_session(git: &Git, harness: Harness, session: &str, cwd: &Path) -> Actor {
    let mut part = session_part(session);
    let root = project_root(cwd, git);
    if main_worktree(&root, git) != root {
        part.push('@');
        part.push_str(
            &root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
    }
    Actor::Agent(AgentId {
        harness,
        session: part,
    })
}

/// The agent harness `env` is a command's environment in, as (harness, session), from the markers each puts there
/// (ATM-660), the first found in this order: Claude Code (`CLAUDE_CODE_SESSION_ID`, else `CLAUDECODE`), Codex
/// (`CODEX_THREAD_ID`, else `CODEX_SANDBOX`), Gemini CLI (`GEMINI_CLI`, with `GEMINI_SESSION_ID` when it has one),
/// `OpenCode` (`OPENCODE`) and any harness naming itself in `AI_AGENT`. None outside one.
fn harness_of(env: &dyn Environment) -> Option<(Harness, String)> {
    if let Some(session) = env.var("CLAUDE_CODE_SESSION_ID") {
        return Some((Harness::Claude, session));
    }
    if env.var("CLAUDECODE").is_some() {
        return Some((Harness::Claude, String::new()));
    }
    if let Some(thread) = env.var("CODEX_THREAD_ID") {
        return Some((Harness::Codex, thread));
    }
    if env.var("CODEX_SANDBOX").is_some() {
        return Some((Harness::Codex, String::new()));
    }
    if env.var("GEMINI_CLI").is_some() {
        return Some((
            Harness::Gemini,
            env.var("GEMINI_SESSION_ID").unwrap_or_default(),
        ));
    }
    if env.var("OPENCODE").is_some() {
        return Some((Harness::OpenCode, String::new()));
    }
    env.var("AI_AGENT").map(|name| (Harness::Other, name))
}

/// The identity of the agent harness atm runs in ([`harness_of`] the runtime's environment), `<harness>:<session>`,
/// per linked worktree. None outside one.
#[must_use]
pub fn harness_identity(runtime: &dyn ProjectRuntime, cwd: &Path) -> Option<Actor> {
    harness_of(runtime.environment().as_ref())
        .map(|(harness, session)| harness_session(runtime.git(), harness, &session, cwd))
}

/// The actor a command was told to act as: `agent` (`--agent`), else `ATM_AGENT`.
fn named(agent: Option<&str>, env: &dyn Environment) -> Option<Actor> {
    agent
        .filter(|a| !a.is_empty())
        .map(Actor::from)
        .or_else(|| env.var("ATM_AGENT").map(Actor::from))
}

/// Who runs a command: `agent` (`--agent`), else `ATM_AGENT`, else the agent harness's session ([`harness_identity`],
/// per linked worktree), else git's user name (a person in a terminal), else `user@host`.
#[must_use]
pub fn agent_identity(runtime: &dyn ProjectRuntime, agent: Option<&str>, cwd: &Path) -> Actor {
    named(agent, runtime.environment().as_ref())
        .or_else(|| harness_identity(runtime, cwd))
        .unwrap_or_else(|| user_identity(runtime, cwd))
}

/// The refusal when `session`, an agent harness's, acts as `named` and that is a person (ATM-660); none otherwise.
fn person_named_in_session(session: &Actor, named: Option<Actor>) -> atm_common::Result<()> {
    match named {
        Some(Actor::User(name)) => Err(atm_common::Error::Invalid(format!(
            "{session} is an agent's session: it can't act as {name}, a person (--agent or ATM_AGENT); \
             leave it out, or name an agent ({})",
            atm_common::actor::AGENT_PREFIXES.join(" ")
        ))),
        _ => Ok(()),
    }
}

/// Inside an agent harness's session ([`harness_identity`]), a name given with `--agent` or `ATM_AGENT` must be an
/// agent's (ATM-660): an agent can't run a command as a person, which would let it finish a task a review must decide.
/// Outside one, any name is taken.
///
/// # Errors
/// `Invalid`, naming the person and the session, when a harness's agent names a person.
pub fn check_named(
    runtime: &dyn ProjectRuntime,
    agent: Option<&str>,
    cwd: &Path,
) -> atm_common::Result<()> {
    let Some(session) = harness_identity(runtime, cwd) else {
        return Ok(());
    };
    person_named_in_session(&session, named(agent, runtime.environment().as_ref()))
}

/// `user@host` for a person git has no name for: `USER`, else `USERNAME`, else `user`.
fn account_on(host: &str, env: &dyn Environment) -> String {
    let user = env
        .var("USER")
        .or_else(|| env.var("USERNAME"))
        .unwrap_or_else(|| "user".into());
    format!("{user}@{host}")
}

/// The person at the machine, whatever agent's environment atm runs in: the name of the user their version control
/// commits as (ATM-900); outside a repository, git's name for the machine's user; else `user@host`. What the app and
/// the browser act as (docs/code-review-design.md §3.12): a server an agent's shell started must still write as the
/// user, never as that agent.
#[must_use]
pub fn user_identity(runtime: &dyn ProjectRuntime, cwd: &Path) -> Actor {
    let git = runtime.git();
    let root = project_root(cwd, git);
    let name = GitVcs::with_git(&root, git.clone())
        .user()
        .map(|person| person.name().to_owned())
        .or_else(|| {
            git.ask(&["config", "user.name"], &root)
                .filter(|n| !n.trim().is_empty())
        });
    match name {
        Some(name) => Actor::from(name),
        None => machine_user(runtime.environment().as_ref()),
    }
}

/// The person at the machine as their account names them, `user@host` (`USER`, else `USERNAME`, else `user`, in
/// `environment`): who acts as the user on a project without a folder for git to name them in.
#[must_use]
pub fn machine_user(environment: &dyn Environment) -> Actor {
    Actor::from(account_on(
        &sysinfo::System::host_name().unwrap_or_default(),
        environment,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AtmRuntime;
    use crate::runtime::MemoryRuntime;
    use atm_common::FakeEnvironment;
    use atm_common::test_dir::TestDir;
    use atm_fs::git::scripted::ScriptedGit;

    /// An atm in an environment of `vars`, asking `git`
    fn runtime(vars: &[(&str, &str)], git: ScriptedGit) -> AtmRuntime {
        MemoryRuntime::default()
            .in_environment(FakeEnvironment::of(vars))
            .asking(git)
            .runtime()
    }

    /// git placing a folder in the worktree `top`, whose repository's folder is `common`, its user `name`
    fn placing(top: &Path, common: &str, name: &str) -> ScriptedGit {
        ScriptedGit::new()
            .answers(&["rev-parse", "--show-toplevel"], &top.to_string_lossy())
            .answers(&["rev-parse", "--git-common-dir"], common)
            .answers(&["config", "user.name"], name)
    }

    /// A session is its harness's and its ID's first 8 characters; in a linked worktree, `@` and the worktree's folder
    #[test]
    fn a_session_in_a_linked_worktree_is_one_of_its_own() {
        let dir = TestDir::new();
        let main = atm_common::pathtext::real(&dir.path().join("main"));
        let linked = atm_common::pathtext::real(&dir.path().join("wt"));
        for folder in [&main, &linked] {
            std::fs::create_dir_all(folder.join(atm_common::TASK_DIR)).unwrap();
        }
        let in_main = runtime(&[], placing(&main, ".git", ""));
        assert_eq!(
            session_identity(&in_main, "04f0ee31-aaaa", &main).to_string(),
            "claude:04f0ee31"
        );
        let common = main.join(".git").to_string_lossy().into_owned();
        let in_linked = runtime(&[], placing(&linked, &common, ""));
        assert_eq!(
            session_identity(&in_linked, "04f0ee31-aaaa", &linked).to_string(),
            "claude:04f0ee31@wt"
        );
        // Another harness's session, by its markers
        let codex = runtime(&[("CODEX_THREAD_ID", "t-1")], placing(&main, ".git", ""));
        assert_eq!(
            harness_identity(&codex, &main).map(|a| a.to_string()),
            Some("codex:t-1".into())
        );
        assert_eq!(
            harness_identity(&runtime(&[], ScriptedGit::new()), &main),
            None
        );
    }

    /// Who runs a command: the name given, else `ATM_AGENT`, else the harness's session, else git's user, else the
    /// account on the machine; the person at the machine is git's user or the account, whatever harness atm runs in
    #[test]
    fn who_runs_atm_is_the_first_of_what_names_them() {
        let dir = TestDir::new();
        let cwd = dir.path();
        let git = || placing(cwd, ".git", "Ana Lima");
        let session = [("CLAUDE_CODE_SESSION_ID", "abcdefgh-1")];
        let named = vec![("ATM_AGENT", "codex:env")];
        let cases = [
            (named.clone(), Some("claude:given"), "claude:given"),
            (named, None, "codex:env"),
            (session.to_vec(), None, "claude:abcdefgh"),
            (Vec::new(), None, "Ana Lima"),
        ];
        for (vars, agent, expected) in &cases {
            let atm = runtime(vars, git());
            assert_eq!(
                agent_identity(&atm, *agent, cwd).to_string(),
                *expected,
                "{vars:?}"
            );
        }
        let in_session = runtime(&session, git());
        assert_eq!(user_identity(&in_session, cwd).to_string(), "Ana Lima");
        // In a repository, the user its version control commits as (ATM-900)
        let repository =
            placing(cwd, ".git", "Bo Reis").answers(&["rev-parse", "--git-dir"], ".git");
        assert_eq!(
            user_identity(&runtime(&[], repository), cwd).to_string(),
            "Bo Reis"
        );
        // No name from git, or an empty one: the account on the machine
        for nameless in [ScriptedGit::new(), placing(cwd, ".git", "")] {
            let atm = runtime(&[("USER", "ana")], nameless);
            assert!(
                agent_identity(&atm, None, cwd)
                    .to_string()
                    .starts_with("ana@")
            );
        }
    }

    /// In a harness's session a person can't be named, by `--agent` or `ATM_AGENT`; outside one anyone can
    #[test]
    fn a_session_is_refused_a_persons_name() {
        let cwd = atm_common::test_path::absolute("no/project/here");
        let cwd = cwd.as_path();
        let session = [("CLAUDE_CODE_SESSION_ID", "abc")];
        let atm = runtime(&session, ScriptedGit::new());
        let refused = check_named(&atm, Some("Hakan"), cwd).unwrap_err();
        assert!(
            refused
                .to_string()
                .starts_with("claude:abc is an agent's session"),
            "{refused}"
        );
        assert!(check_named(&atm, Some("codex:x"), cwd).is_ok());
        assert!(check_named(&atm, None, cwd).is_ok());
        let named_person = runtime(
            &[("CLAUDE_CODE_SESSION_ID", "abc"), ("ATM_AGENT", "Hakan")],
            ScriptedGit::new(),
        );
        assert!(check_named(&named_person, None, cwd).is_err());
        assert!(check_named(&runtime(&[], ScriptedGit::new()), Some("Hakan"), cwd).is_ok());
    }

    #[test]
    fn a_session_part_is_eight_safe_characters() {
        assert_eq!(session_part("04f0ee31-aaaa"), "04f0ee31");
        assert_eq!(session_part("a b$c_d-e"), "abc_d-e");
        assert_eq!(session_part(""), "session");
        assert_eq!(session_part("!!!"), "session");
    }

    /// Variables set, and the (harness, session) they make
    type HarnessCase<'a> = (&'a [(&'a str, &'a str)], Option<(Harness, &'a str)>);

    #[test]
    fn each_harness_is_known_by_its_markers_in_order() {
        let cases: &[HarnessCase] = &[
            (&[], None),
            (
                &[("CLAUDE_CODE_SESSION_ID", "abc"), ("CLAUDECODE", "1")],
                Some((Harness::Claude, "abc")),
            ),
            (
                &[("CLAUDECODE", "1"), ("CODEX_THREAD_ID", "t")],
                Some((Harness::Claude, "")),
            ),
            (
                &[("CODEX_THREAD_ID", "t"), ("CODEX_SANDBOX", "x")],
                Some((Harness::Codex, "t")),
            ),
            (&[("CODEX_SANDBOX", "seatbelt")], Some((Harness::Codex, ""))),
            (
                &[("GEMINI_CLI", "1"), ("GEMINI_SESSION_ID", "g")],
                Some((Harness::Gemini, "g")),
            ),
            (&[("GEMINI_CLI", "1")], Some((Harness::Gemini, ""))),
            (
                &[("OPENCODE", "1"), ("AI_AGENT", "other")],
                Some((Harness::OpenCode, "")),
            ),
            (&[("AI_AGENT", "aider")], Some((Harness::Other, "aider"))),
            // An empty marker is no marker
            (&[("CLAUDE_CODE_SESSION_ID", ""), ("CLAUDECODE", "")], None),
        ];
        for (vars, expected) in cases {
            let found = harness_of(&FakeEnvironment::of(vars));
            assert_eq!(
                found.as_ref().map(|(h, s)| (*h, s.as_str())),
                *expected,
                "{vars:?}"
            );
        }
    }

    #[test]
    fn a_name_given_comes_before_atm_agent() {
        let env = FakeEnvironment::of(&[("ATM_AGENT", "claude:env")]);
        assert_eq!(
            named(Some("claude:flag"), &env),
            Some(Actor::named("claude:flag"))
        );
        assert_eq!(named(Some(""), &env), Some(Actor::named("claude:env")));
        assert_eq!(named(None, &env), Some(Actor::named("claude:env")));
        assert_eq!(named(None, &FakeEnvironment::default()), None);
        // A person's name is a person
        let person = FakeEnvironment::of(&[("ATM_AGENT", "Hakan")]);
        assert_eq!(named(None, &person), Some(Actor::User("Hakan".into())));
    }

    #[test]
    fn an_agents_session_may_name_only_an_agent() {
        let session = Actor::named("claude:abc");
        assert!(person_named_in_session(&session, None).is_ok());
        assert!(person_named_in_session(&session, Some("codex:x".into())).is_ok());
        let refused = person_named_in_session(&session, Some("Hakan".into())).unwrap_err();
        assert_eq!(refused.code(), 2);
        assert!(
            refused
                .to_string()
                .starts_with("claude:abc is an agent's session: it can't act as Hakan, a person"),
            "{refused}"
        );
    }

    #[test]
    fn a_person_without_a_git_name_is_their_account_on_the_host() {
        let both = FakeEnvironment::of(&[("USER", "ana"), ("USERNAME", "ANA")]);
        assert_eq!(account_on("mac", &both), "ana@mac");
        assert_eq!(
            account_on("pc", &FakeEnvironment::of(&[("USERNAME", "ANA")])),
            "ANA@pc"
        );
        assert_eq!(account_on("", &FakeEnvironment::default()), "user@");
    }
}
