//! What the listeners tell (§3.9): a comment heard, a decision, and what a wait ends with. Printed one object a line
//! with `--json` (I30), and in words for people and for the agent's hook.

use atm_common::review::{ChainId, CommentId, ReviewRef};
use atm_common::{Instant, TaskHandle};
use serde::Serialize;

use super::{Chain, Comment, ReviewHeader, ReviewIdentity, ReviewModel, Status};
use crate::reviews::Actor;

/// How a comment was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CommentKind {
    Comment,
    /// A person's nudge on the review (ATM-611), which the agent answers by saying where the review stands.
    Poke,
}

impl CommentKind {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Comment => "comment",
            Self::Poke => "poke",
        }
    }
}

/// Where a watch heard something (ATM-1159): in this clone's review folders, or on the shared branch, fetched but
/// not pulled yet. Served as `"upstream": true` for the latter, and not at all for the former.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Arrival {
    #[default]
    Here,
    /// On the shared branch: pull before acting on it.
    Upstream,
}

impl Arrival {
    #[allow(clippy::trivially_copy_pass_by_ref)] // reason: serde's skip_serializing_if passes a reference
    fn is_here(&self) -> bool {
        *self == Self::Here
    }

    /// ` (upstream: pull first)`, or nothing.
    fn note(self) -> &'static str {
        match self {
            Self::Here => "",
            Self::Upstream => " (upstream: pull first)",
        }
    }
}

impl Serialize for Arrival {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(*self == Self::Upstream)
    }
}

/// A comment heard, served in this order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HeardComment {
    /// The review's reference, `CR-12`.
    pub review: ReviewRef,
    /// The task of the agent's it is about, when a watch knows it.
    pub task: Option<TaskHandle>,
    pub chain: ChainId,
    pub comment: CommentId,
    pub kind: CommentKind,
    /// The comment it answers; none for one that starts its chain.
    pub reply_to: Option<CommentId>,
    pub author: Actor,
    pub at: Instant,
    pub path: Option<String>,
    pub lines: Option<(u32, u32)>,
    pub body: String,
    #[serde(rename = "upstream", skip_serializing_if = "Arrival::is_here")]
    pub arrival: Arrival,
}

impl HeardComment {
    /// `comment` of `chain` in review `review`, answering `reply_to`, about the agent's `task`: where it was made as
    /// atm serves its chain's anchor.
    pub(super) fn of(
        review: &ReviewIdentity,
        chain: &Chain,
        comment: &Comment,
        reply_to: Option<&Comment>,
        task: Option<&TaskHandle>,
    ) -> Self {
        let place = atm_review::wire::anchor(chain, false);
        Self {
            review: review.reference.clone(),
            task: task.cloned(),
            chain: chain.id.clone(),
            comment: comment.content.id.clone(),
            kind: match comment.content.kind {
                atm_review::code_review::CommentKind::Poke => CommentKind::Poke,
                atm_review::code_review::CommentKind::Remark => CommentKind::Comment,
            },
            reply_to: reply_to.map(|c| c.content.id.clone()),
            author: comment.content.author.clone(),
            at: comment.at,
            path: place.path,
            lines: place.lines,
            body: comment.content.body.as_str().to_owned(),
            arrival: Arrival::Here,
        }
    }

    /// ` (T-1)`, or nothing.
    fn task_part(&self) -> String {
        self.task
            .as_ref()
            .map(|t| format!(" ({t})"))
            .unwrap_or_default()
    }

    /// Where it was made: ` on a.rs:3-5`, ` on a.rs`, or nothing (the review as a whole).
    #[must_use]
    pub fn place(&self) -> String {
        match (&self.path, self.lines) {
            (Some(path), Some((from, to))) => format!(" on {path}:{from}-{to}"),
            (Some(path), None) => format!(" on {path}"),
            (None, _) => String::new(),
        }
    }

    /// For people, on one line: `CR-1 c2 (T-1) on a.rs:3-5, Hakan: its text`.
    #[must_use]
    pub fn line(&self) -> String {
        format!(
            "{} {}{}{}, {}: {}{}",
            self.review,
            self.comment,
            self.task_part(),
            self.place(),
            self.author,
            self.body.replace('\n', " "),
            self.arrival.note()
        )
    }
}

/// A decision heard: the review's new status; its words, if it had some, came as a comment just before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HeardDecision {
    pub review: ReviewRef,
    pub task: Option<TaskHandle>,
    /// `approved`, `changes_requested` or `closed`.
    pub decision: Status,
    pub at: Instant,
    pub title: String,
    #[serde(rename = "upstream", skip_serializing_if = "Arrival::is_here")]
    pub arrival: Arrival,
}

impl HeardDecision {
    pub(super) fn of(review: &ReviewModel, task: Option<&TaskHandle>) -> Self {
        let data = review.data();
        Self {
            review: review.identity().reference.clone(),
            task: task.cloned(),
            decision: data.status,
            at: data.updated,
            title: data.title.as_str().to_owned(),
            arrival: Arrival::Here,
        }
    }

    /// `changes requested`.
    #[must_use]
    pub fn said(&self) -> String {
        self.decision.name().replace('_', " ")
    }
}

/// A review taken over from the agent (ATM-1156): it no longer answers it, and hears no more of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HeardTakeover {
    pub review: ReviewRef,
    pub task: Option<TaskHandle>,
    pub taken_by: Actor,
    pub at: Instant,
    pub title: String,
}

impl HeardTakeover {
    pub(super) fn of(review: &ReviewModel, take: &super::Takeover) -> Self {
        Self {
            review: review.identity().reference.clone(),
            task: review.covers().first().cloned(),
            taken_by: take.by.clone(),
            at: take.at,
            title: review.data().title.as_str().to_owned(),
        }
    }
}

/// What a watch and the inbox tell: each comment heard, then each decision, then each review taken from the agent.
/// Served as the one it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum ReviewEvent {
    Comment(HeardComment),
    Decision(HeardDecision),
    Takeover(HeardTakeover),
}

impl ReviewEvent {
    /// The same comment or decision, heard on the shared branch (ATM-1159); none for a takeover, which a watch tells
    /// only once it is pulled.
    pub(super) fn upstream(self) -> Option<Self> {
        match self {
            Self::Comment(c) => Some(Self::Comment(HeardComment {
                arrival: Arrival::Upstream,
                ..c
            })),
            Self::Decision(d) => Some(Self::Decision(HeardDecision {
                arrival: Arrival::Upstream,
                ..d
            })),
            Self::Takeover(_) => None,
        }
    }

    /// In a few words, for the line every command says while some are unread: `CR-34 approved`, `CR-35 comment by
    /// Hakan`.
    #[must_use]
    pub fn headline(&self) -> String {
        match self {
            Self::Comment(c) => format!("{} {} by {}", c.review, c.kind.name(), c.author),
            Self::Decision(d) => format!("{} {}", d.review, d.said()),
            Self::Takeover(t) => format!("{} taken over by {}", t.review, t.taken_by),
        }
    }

    /// For people, on one line: a comment's [`HeardComment::line`], or `CR-34 (T-1): approved`.
    #[must_use]
    pub fn line(&self) -> String {
        match self {
            Self::Comment(c) => c.line(),
            Self::Decision(d) => format!(
                "{}{}: {}{}",
                d.review,
                d.task
                    .as_ref()
                    .map(|t| format!(" ({t})"))
                    .unwrap_or_default(),
                d.said(),
                d.arrival.note()
            ),
            Self::Takeover(t) => format!(
                "{}{}: taken over by {}",
                t.review,
                t.task
                    .as_ref()
                    .map(|task| format!(" ({task})"))
                    .unwrap_or_default(),
                t.taken_by
            ),
        }
    }
}

/// What a wait ends with: the review as it is now, and the comments others added meanwhile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReviewSubmission {
    pub review: ReviewHeader,
    pub comments: Vec<HeardComment>,
}
