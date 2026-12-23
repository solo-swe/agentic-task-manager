//! The fields of a task that hold one of a fixed set of words, and the settings that choose one: each an enum written
//! as its word. A stored word atm doesn't know reads as absent, as a field of the wrong type does (`atm db doctor`
//! names it), and is written back as the file had it until the task changes it.

use std::fmt;

/// An enum of words: its word (`name`), the word read back (`parse`), every one (`ALL`), written as its word.
macro_rules! fixed_value {
    (
        $(#[$meta:meta])*
        $name:ident { $($(#[$variant_meta:meta])* $variant:ident = $word:literal),+ $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $($(#[$variant_meta])* $variant),+
        }

        // Its TypeScript type, its words: a twin written with serde's derive, which specta reads the words from
        #[cfg(feature = "specta")]
        const _: () = {
            mod words {
                #[derive(serde::Serialize, specta::Type)]
                #[expect(dead_code, reason = "only its type is read, for TypeScript")]
                pub enum $name {
                    $(#[serde(rename = $word)] $variant),+
                }
            }
            impl specta::Type for $name {
                fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
                    <words::$name as specta::Type>::definition(types)
                }
            }
        };

        impl $name {
            /// Every one, in the order the task file's schema lists them.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// Its word, as the task file, the commands and `--json` have it.
            #[must_use]
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $word),+
                }
            }

            /// The one `word` names, exactly; none for any other word.
            #[must_use]
            pub fn parse(word: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|value| value.name() == word)
            }

            /// The words, joined with `, `, as the messages list them.
            #[must_use]
            pub fn names() -> String {
                Self::ALL
                    .iter()
                    .map(|value| value.name())
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.pad(self.name())
            }
        }

        impl PartialEq<&str> for $name {
            fn eq(&self, other: &&str) -> bool {
                self.name() == *other
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.name())
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let word = <String as serde::Deserialize>::deserialize(deserializer)?;
                Self::parse(&word).ok_or_else(|| {
                    serde::de::Error::custom(format!(
                        "{}: expected one of {}",
                        crate::quote::quoted(&word),
                        Self::names()
                    ))
                })
            }
        }
    };
}

fixed_value! {
    /// How a task's work is reviewed (SR-3.8): its own mode (`review`), a component's or the project's.
    ReviewMode {
        /// The task waits in review until it is decided.
        Blocker = "blocker",
        /// Reviewed while work goes on.
        Async = "async",
        /// Reviewed with its sprint, at the end of it.
        Batch = "batch",
        /// Not reviewed.
        None = "none",
    }
}

fixed_value! {
    /// How new sprints are named (`meta.sprint_names`).
    SprintNaming {
        /// After people.
        People = "people",
        /// After the time they start.
        Time = "time",
    }
}

fixed_value! {
    /// Where a task's review stands (`review_state`): asked for, then decided.
    ReviewState {
        /// Asked for, not decided yet.
        Waiting = "waiting",
        Approved = "approved",
        ChangesRequested = "changes_requested",
        Rejected = "rejected",
    }
}

impl ReviewState {
    /// The decisions a review ends with.
    pub const DECISIONS: [Self; 3] = [Self::Approved, Self::ChangesRequested, Self::Rejected];

    /// Whether the review is back with its agent (SR-3.9; ATM-681: the one rule): approved (the agent finishes it) or
    /// sent back (the agent reworks it). A rejection is the user's, and a review asked for still waits.
    #[must_use]
    pub fn awaits_agent(self) -> bool {
        matches!(self, Self::Approved | Self::ChangesRequested)
    }
}

fixed_value! {
    /// Where a `batch` task done stands with its sprint's end-of-sprint review (`sprint_review`).
    SprintReviewState {
        /// Not looked at yet.
        Pending = "pending",
        Reviewed = "reviewed",
    }
}

fixed_value! {
    /// Who a task's work is done together with (`with`, SR-6.5).
    Collaborator {
        User = "user",
    }
}

fixed_value! {
    /// How a finished task ended (`resolution`, SR-2.8), stored when it isn't its kind's default.
    TaskResolution {
        Done = "done",
        WontDo = "wont_do",
        Duplicate = "duplicate",
        Obsolete = "obsolete",
    }
}

fixed_value! {
    /// Who a blocked task waits on (`waiting_on`, `--on`; a block's `on` in its history).
    BlockedOn {
        /// The user decides.
        User = "user",
        /// An agent decides.
        Agent = "agent",
    }
}

fixed_value! {
    /// How an attempt or a review round ended (a history entry's `outcome`).
    Outcome {
        /// The attempt's claim ran out.
        Lapsed = "lapsed",
        Approved = "approved",
        ChangesRequested = "changes_requested",
        Rejected = "rejected",
    }
}

impl ReviewState {
    /// The outcome a review round ends with in this state: its decision; none while it waits.
    #[must_use]
    pub fn outcome(self) -> Option<Outcome> {
        match self {
            Self::Waiting => None,
            Self::Approved => Some(Outcome::Approved),
            Self::ChangesRequested => Some(Outcome::ChangesRequested),
            Self::Rejected => Some(Outcome::Rejected),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_written_and_read_as_its_word_and_an_unknown_word_is_none() {
        for mode in ReviewMode::ALL {
            assert_eq!(ReviewMode::parse(mode.name()), Some(*mode));
            assert_eq!(serde_json::json!(mode), serde_json::json!(mode.name()));
        }
        assert_eq!(ReviewMode::names(), "blocker, async, batch, none");
        assert_eq!(ReviewMode::parse("Batch"), None);
        assert!(serde_json::from_value::<ReviewState>(serde_json::json!("later")).is_err());
        assert_eq!(
            serde_json::from_value::<TaskResolution>(serde_json::json!("wont_do")).unwrap(),
            TaskResolution::WontDo
        );
        assert_eq!(format!("{:>6}", Collaborator::User), "  user");
        assert!(ReviewState::Approved.awaits_agent() && !ReviewState::Rejected.awaits_agent());
        assert_eq!(
            ReviewState::ChangesRequested.outcome(),
            Some(Outcome::ChangesRequested)
        );
        assert_eq!(ReviewState::Waiting.outcome(), None);
    }

    #[test]
    fn a_task_in_review_is_back_with_its_agent_once_approved_or_sent_back() {
        for (state, back) in [
            (ReviewState::Approved, true),
            (ReviewState::ChangesRequested, true),
            (ReviewState::Rejected, false),
            (ReviewState::Waiting, false),
        ] {
            assert_eq!(state.awaits_agent(), back, "{state}");
        }
    }
}
