//! What the listeners tell (§3.9): a comment heard, a decision, and what a wait ends with. Printed one object a line
//! with `--json` (I30), and in words for people and for the agent's hook.

use atm_common::review::{ChainId, CommentId, ReviewRef};
use atm_common::{Instant, TaskHandle};
use serde::Serialize;

use super::{Chain, Comment, ReviewHeader, Status};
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
}

impl HeardComment {
    pub(super) fn of(
        review: &ReviewHeader,
        chain: &Chain,
        comment: &Comment,
        reply_to: Option<&Comment>,
        task: Option<&TaskHandle>,
    ) -> Self {
        Self {
            review: review.reference.clone(),
            task: task.cloned(),
            chain: chain.id.clone(),
            comment: comment.id.clone(),
            kind: if comment.poke {
                CommentKind::Poke
            } else {
                CommentKind::Comment
            },
            reply_to: reply_to.map(|c| c.id.clone()),
            author: comment.author.clone(),
            at: comment.at,
            path: chain.anchor.path.clone(),
            lines: chain.anchor.lines,
            body: comment.body.clone(),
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
            "{} {}{}{}, {}: {}",
            self.review,
            self.comment,
            self.task_part(),
            self.place(),
            self.author,
            self.body.replace('\n', " ")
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
}

impl HeardDecision {
    pub(super) fn of(review: &ReviewHeader, task: Option<&TaskHandle>) -> Self {
        Self {
            review: review.reference.clone(),
            task: task.cloned(),
            decision: review.status,
            at: review.updated,
            title: review.title.clone(),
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
    pub(super) fn of(review: &ReviewHeader, take: &super::Takeover) -> Self {
        Self {
            review: review.reference.clone(),
            task: review.tasks.first().cloned(),
            taken_by: take.by.clone(),
            at: take.at,
            title: review.title.clone(),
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
                "{}{}: {}",
                d.review,
                d.task
                    .as_ref()
                    .map(|t| format!(" ({t})"))
                    .unwrap_or_default(),
                d.said()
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
