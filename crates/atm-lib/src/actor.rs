//! Who works on a project (the actor, DM-4.5): the name changes are recorded as.
//!
//! The rules (which harness's markers win, a name given before a session, an agent never acting as a person) read the
//! environment they are given ([`Environment`]); the public functions give them the process's, and add what git says
//! (the linked worktree, the user's name).

use std::path::Path;

use atm_common::{Actor, AgentId, Environment, Harness, SystemEnvironment};
use atm_db::jsongit::paths::{main_worktree, project_root};

/// A Claude Code session's identity: `claude:` and 8 characters of its ID; in a linked git worktree, also
/// `@<worktree folder>`, so agents in separate worktrees have identities of their own.
#[must_use]
pub fn session_identity(session: &str, cwd: &Path) -> Actor {
    harness_session(Harness::Claude, session, cwd)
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
fn harness_session(harness: Harness, session: &str, cwd: &Path) -> Actor {
    let mut part = session_part(session);
    let root = project_root(cwd, &atm_db::git::Git::system());
    if main_worktree(&root, &atm_db::git::Git::system()) != root {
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

/// The identity of the agent harness atm runs in ([`harness_of`] the process's environment), `<harness>:<session>`,
/// per linked worktree. None outside one.
#[must_use]
pub fn harness_identity(cwd: &Path) -> Option<Actor> {
    harness_of(&SystemEnvironment).map(|(harness, session)| harness_session(harness, &session, cwd))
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
pub fn agent_identity(agent: Option<&str>, cwd: &Path) -> Actor {
    named(agent, &SystemEnvironment)
        .or_else(|| harness_identity(cwd))
        .unwrap_or_else(|| user_identity(cwd))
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
pub fn check_named(agent: Option<&str>, cwd: &Path) -> atm_common::Result<()> {
    let Some(session) = harness_identity(cwd) else {
        return Ok(());
    };
    person_named_in_session(&session, named(agent, &SystemEnvironment))
}

/// `user@host` for a person git has no name for: `USER`, else `USERNAME`, else `user`.
fn account_on(host: &str, env: &dyn Environment) -> String {
    let user = env
        .var("USER")
        .or_else(|| env.var("USERNAME"))
        .unwrap_or_else(|| "user".into());
    format!("{user}@{host}")
}

/// The person at the machine, whatever agent's environment atm runs in: their git name, else `user@host`. What the
/// app and the browser act as (docs/code-review-design.md §3.12): a server an agent's shell started must still write
/// as the user, never as that agent.
#[must_use]
pub fn user_identity(cwd: &Path) -> Actor {
    let root = project_root(cwd, &atm_db::git::Git::system());
    if let Some(name) = atm_db::git::Git::system()
        .ask(&["config", "user.name"], &root)
        .filter(|n| !n.is_empty())
    {
        return Actor::from(name);
    }
    machine_user(&SystemEnvironment)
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
    use atm_common::FakeEnvironment;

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
