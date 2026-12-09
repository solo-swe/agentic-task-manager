//! Who works on a project (the actor, DM-4.5): the name changes are recorded as.
//!
//! The rules (which harness's markers win, a name given before a session, an agent never acting as a person) read the
//! environment they are given ([`Environment`]); the public functions give them the process's, and add what git says
//! (the linked worktree, the user's name).

use std::path::Path;

use atm_common::{Environment, SystemEnvironment};
use atm_db::jsongit::paths::{main_worktree, project_root};

/// A Claude Code session's identity: `claude:` and 8 characters of its ID; in a linked git worktree, also
/// `@<worktree folder>`, so agents in separate worktrees have identities of their own.
#[must_use]
pub fn session_identity(session: &str, cwd: &Path) -> String {
    harness_session("claude", session, cwd)
}

/// `<harness>:` and 8 characters of `session` (letters, digits, `-` and `_` only; `session` when none are left).
fn session_name(harness: &str, session: &str) -> String {
    let id: String = session
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(8)
        .collect();
    format!("{harness}:{}", if id.is_empty() { "session" } else { &id })
}

/// A harness's session identity: [`session_name`], and `@<worktree folder>` in a linked git worktree.
fn harness_session(harness: &str, session: &str, cwd: &Path) -> String {
    let mut identity = session_name(harness, session);
    let root = project_root(cwd);
    if main_worktree(&root) != root {
        identity.push('@');
        identity.push_str(
            &root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
    }
    identity
}

/// The agent harness `env` is a command's environment in, as (harness, session), from the markers each puts there
/// (ATM-660), the first found in this order: Claude Code (`CLAUDE_CODE_SESSION_ID`, else `CLAUDECODE`), Codex
/// (`CODEX_THREAD_ID`, else `CODEX_SANDBOX`), Gemini CLI (`GEMINI_CLI`, with `GEMINI_SESSION_ID` when it has one),
/// `OpenCode` (`OPENCODE`) and any harness naming itself in `AI_AGENT`. None outside one.
fn harness_of(env: &dyn Environment) -> Option<(&'static str, String)> {
    if let Some(session) = env.var("CLAUDE_CODE_SESSION_ID") {
        return Some(("claude", session));
    }
    if env.var("CLAUDECODE").is_some() {
        return Some(("claude", String::new()));
    }
    if let Some(thread) = env.var("CODEX_THREAD_ID") {
        return Some(("codex", thread));
    }
    if env.var("CODEX_SANDBOX").is_some() {
        return Some(("codex", String::new()));
    }
    if env.var("GEMINI_CLI").is_some() {
        return Some(("gemini", env.var("GEMINI_SESSION_ID").unwrap_or_default()));
    }
    if env.var("OPENCODE").is_some() {
        return Some(("opencode", String::new()));
    }
    env.var("AI_AGENT").map(|name| ("agent", name))
}

/// The identity of the agent harness atm runs in ([`harness_of`] the process's environment), `<harness>:<session>`,
/// per linked worktree. None outside one.
#[must_use]
pub fn harness_identity(cwd: &Path) -> Option<String> {
    harness_of(&SystemEnvironment).map(|(harness, session)| harness_session(harness, &session, cwd))
}

/// The name a command was given to act as: `agent` (`--agent`), else `ATM_AGENT`.
fn named(agent: Option<&str>, env: &dyn Environment) -> Option<String> {
    agent
        .filter(|a| !a.is_empty())
        .map(String::from)
        .or_else(|| env.var("ATM_AGENT"))
}

/// Who runs a command: `agent` (`--agent`), else `ATM_AGENT`, else the agent harness's session ([`harness_identity`],
/// per linked worktree), else git's user name (a person in a terminal), else `user@host`.
#[must_use]
pub fn agent_identity(agent: Option<&str>, cwd: &Path) -> String {
    named(agent, &SystemEnvironment)
        .or_else(|| harness_identity(cwd))
        .unwrap_or_else(|| user_identity(cwd))
}

/// The refusal when `session`, an agent harness's, acts under `name` and that is a person's (ATM-660); none otherwise.
fn person_named_in_session(session: &str, name: Option<String>) -> atm_common::Result<()> {
    match name {
        Some(name) if !atm_common::edits::is_agent(Some(&name)) => {
            Err(atm_common::Error::Invalid(format!(
                "{session} is an agent's session: it can't act as {name}, a person (--agent or ATM_AGENT); \
             leave it out, or name an agent ({})",
                atm_common::edits::AGENT_PREFIXES.join(" ")
            )))
        }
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
pub fn user_identity(cwd: &Path) -> String {
    let root = project_root(cwd);
    if let Some(name) = atm_db::git::git(&["config", "user.name"], &root).filter(|n| !n.is_empty())
    {
        return name;
    }
    account_on(
        &sysinfo::System::host_name().unwrap_or_default(),
        &SystemEnvironment,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use atm_common::FakeEnvironment;

    #[test]
    fn a_session_name_is_the_harness_and_eight_safe_characters() {
        assert_eq!(session_name("claude", "04f0ee31-aaaa"), "claude:04f0ee31");
        assert_eq!(session_name("codex", "a b$c_d-e"), "codex:abc_d-e");
        assert_eq!(session_name("gemini", ""), "gemini:session");
        assert_eq!(session_name("agent", "!!!"), "agent:session");
    }

    /// Variables set, and the (harness, session) they make
    type HarnessCase<'a> = (&'a [(&'a str, &'a str)], Option<(&'a str, &'a str)>);

    #[test]
    fn each_harness_is_known_by_its_markers_in_order() {
        let cases: &[HarnessCase] = &[
            (&[], None),
            (
                &[("CLAUDE_CODE_SESSION_ID", "abc"), ("CLAUDECODE", "1")],
                Some(("claude", "abc")),
            ),
            (
                &[("CLAUDECODE", "1"), ("CODEX_THREAD_ID", "t")],
                Some(("claude", "")),
            ),
            (
                &[("CODEX_THREAD_ID", "t"), ("CODEX_SANDBOX", "x")],
                Some(("codex", "t")),
            ),
            (&[("CODEX_SANDBOX", "seatbelt")], Some(("codex", ""))),
            (
                &[("GEMINI_CLI", "1"), ("GEMINI_SESSION_ID", "g")],
                Some(("gemini", "g")),
            ),
            (&[("GEMINI_CLI", "1")], Some(("gemini", ""))),
            (
                &[("OPENCODE", "1"), ("AI_AGENT", "other")],
                Some(("opencode", "")),
            ),
            (&[("AI_AGENT", "aider")], Some(("agent", "aider"))),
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
            named(Some("claude:flag"), &env).as_deref(),
            Some("claude:flag")
        );
        assert_eq!(named(Some(""), &env).as_deref(), Some("claude:env"));
        assert_eq!(named(None, &env).as_deref(), Some("claude:env"));
        assert_eq!(named(None, &FakeEnvironment::default()), None);
    }

    #[test]
    fn an_agents_session_may_name_only_an_agent() {
        assert!(person_named_in_session("claude:abc", None).is_ok());
        assert!(person_named_in_session("claude:abc", Some("codex:x".into())).is_ok());
        let refused = person_named_in_session("claude:abc", Some("Hakan".into())).unwrap_err();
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
