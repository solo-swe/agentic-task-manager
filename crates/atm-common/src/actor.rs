//! Who works on a project (DM-4.5): a user, by name, or an agent, by the identity atm gave its harness's session
//! (ATM-660). Stored and served as that name: `Hakan Serce`, `claude:0f56a916`, `codex:abc@feature`.

use std::cmp::Ordering;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The prefixes of the identities atm gives agents, one per [`Harness`]. The dashboard's `actors.ts` lists the same
/// (`cross-checks.test.ts` reads them here).
pub const AGENT_PREFIXES: [&str; 5] = ["claude:", "codex:", "gemini:", "opencode:", "agent:"];

/// An agent harness atm recognizes (ATM-660), by the markers it puts in a command's environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Harness {
    Claude,
    Codex,
    Gemini,
    OpenCode,
    /// One that names itself in `AI_AGENT`.
    Other,
}

impl Harness {
    /// In [`AGENT_PREFIXES`]' order.
    pub const ALL: [Self; 5] = [
        Self::Claude,
        Self::Codex,
        Self::Gemini,
        Self::OpenCode,
        Self::Other,
    ];

    /// Its identities' prefix, without the colon: `claude`, …, `agent` for [`Harness::Other`].
    #[must_use]
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Gemini => "gemini",
            Self::OpenCode => "opencode",
            Self::Other => "agent",
        }
    }
}

/// An agent's identity: its harness and the session's part, 8 characters of the session's ID (the name `AI_AGENT`
/// gives, for [`Harness::Other`]), with `@<worktree folder>` in a linked git worktree.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AgentId {
    pub harness: Harness,
    pub session: String,
}

/// Who did something. Read from any name, losslessly: a name with an agent's prefix is an agent's, any other a user's.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Actor {
    /// A person, by name (their git name, or `user@host`): never one with an agent's prefix, which would be read back
    /// as that agent (build an actor from a name with [`Actor::named`]).
    User(String),
    Agent(AgentId),
}

impl Actor {
    /// The actor `name` is.
    #[must_use]
    pub fn named(name: &str) -> Self {
        Harness::ALL
            .into_iter()
            .find_map(|harness| {
                name.strip_prefix(harness.prefix())
                    .and_then(|rest| rest.strip_prefix(':'))
                    .map(|session| {
                        Self::Agent(AgentId {
                            harness,
                            session: session.to_owned(),
                        })
                    })
            })
            .unwrap_or_else(|| Self::User(name.to_owned()))
    }

    #[must_use]
    pub fn is_agent(&self) -> bool {
        matches!(self, Self::Agent(_))
    }
}

/// Whether `name` is an agent's; none (no one named) is no agent.
#[must_use]
pub fn is_agent(name: Option<&str>) -> bool {
    name.is_some_and(|n| Actor::named(n).is_agent())
}

impl From<&str> for Actor {
    fn from(name: &str) -> Self {
        Self::named(name)
    }
}

impl From<String> for Actor {
    fn from(name: String) -> Self {
        Self::named(&name)
    }
}

impl fmt::Display for Actor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::User(name) => f.write_str(name),
            Self::Agent(id) => write!(f, "{}:{}", id.harness.prefix(), id.session),
        }
    }
}

impl PartialEq<str> for Actor {
    fn eq(&self, name: &str) -> bool {
        match self {
            Self::User(own) => own == name,
            Self::Agent(id) => name
                .strip_prefix(id.harness.prefix())
                .and_then(|rest| rest.strip_prefix(':'))
                .is_some_and(|session| session == id.session),
        }
    }
}

impl PartialEq<&str> for Actor {
    fn eq(&self, name: &&str) -> bool {
        self == *name
    }
}

/// By name, as the names sort.
impl Ord for Actor {
    fn cmp(&self, other: &Self) -> Ordering {
        self.to_string().cmp(&other.to_string())
    }
}

impl PartialOrd for Actor {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Serialize for Actor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

// Its TypeScript type: its text
impl specta::Type for Actor {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        <String as specta::Type>::definition(types)
    }
}

impl<'de> Deserialize<'de> for Actor {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self::from)
    }
}

#[cfg(test)]
mod tests;
