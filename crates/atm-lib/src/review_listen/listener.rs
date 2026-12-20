//! Whether anyone listens to an open review (ATM-1157, docs/review-ownership-design.md §2.4): its worker's watch holds
//! its lease, or everyone is told no one does (`atm status`, the nudge to every agent, `watch.orphaned`, the dashboard).
//! Known on this machine only: another clone's watches aren't.

use serde::Serialize;

use atm_common::review::ReviewRef;
use atm_common::review_watch::WatchReader;

use super::{
    Actor, Project, Result, ReviewFilter, ReviewHeader, listens, reviews, watch_key, watches,
};

/// Who answers an open review, and whether they listen, as this machine knows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "actor", rename_all = "snake_case")]
pub enum ReviewListener {
    /// Its worker's (else its author's) watch holds its lease: told at once.
    Watching(Actor),
    /// An agent that has run atm on this project here, whose watch doesn't run: told at its next command.
    Away(Actor),
    /// An agent never seen on this project here: on another clone, perhaps; whether it listens isn't known here.
    Elsewhere(Actor),
    /// A person answers it, and acts on it themselves.
    Person(Actor),
    /// No one answers it: neither a worker nor an author is known.
    NoOne,
}

impl ReviewListener {
    /// Whether nothing will act on the review until someone takes it over: no one answers it, or an agent known here
    /// whose watch doesn't run.
    #[must_use]
    pub fn unheard(&self) -> bool {
        matches!(self, Self::Away(_) | Self::NoOne)
    }

    /// Who answers it, if anyone.
    #[must_use]
    pub fn actor(&self) -> Option<&Actor> {
        match self {
            Self::Watching(a) | Self::Away(a) | Self::Elsewhere(a) | Self::Person(a) => Some(a),
            Self::NoOne => None,
        }
    }
}

/// Who answers `header`'s review (its worker, else its author), and whether they listen.
#[must_use]
pub fn listener(project: &Project, header: &ReviewHeader) -> ReviewListener {
    let Some(who) = header.answerer() else {
        return ReviewListener::NoOne;
    };
    let who = who.clone();
    if !who.is_agent() {
        return ReviewListener::Person(who);
    }
    if listens(project, &who) {
        return ReviewListener::Watching(who);
    }
    // Known here: every command of an agent keeps its inbox's place, and a watch its own
    let key = watch_key(project, &who);
    let store = watches(project);
    if store.cursor(&key, WatchReader::Inbox).is_some()
        || store.cursor(&key, WatchReader::Watch).is_some()
    {
        ReviewListener::Away(who)
    } else {
        ReviewListener::Elsewhere(who)
    }
}

/// [`listener`] of an open review ([`answerable`]); none for a live or ended one, which no one takes over: what the
/// dashboard's list and page show (ATM-1157).
#[must_use]
pub fn open_listener(project: &Project, header: &ReviewHeader) -> Option<ReviewListener> {
    answerable(header).then(|| listener(project, header))
}

/// Whether `header`'s review is open to answer: neither ended nor live (a live review follows the working copy it was
/// opened on, and its own session answers it).
#[must_use]
pub fn answerable(header: &ReviewHeader) -> bool {
    !header.status.ended() && header.status != atm_common::review::Status::Live
}

/// The project's open reviews no one listens to ([`ReviewListener::unheard`]), by number, each with its listener.
///
/// # Errors
/// The reviews can't be read.
pub fn unlistened(project: &Project) -> Result<Vec<(ReviewHeader, ReviewListener)>> {
    let mut found: Vec<(ReviewHeader, ReviewListener)> = reviews::store(project)?
        .list_reviews(&ReviewFilter::default())?
        .into_iter()
        .filter(answerable)
        .map(|h| {
            let heard = listener(project, &h);
            (h, heard)
        })
        .filter(|(_, heard)| heard.unheard())
        .collect();
    found.sort_by_key(|(h, _)| h.number);
    Ok(found)
}

/// The references of `found`, as status lines and `watch.orphaned` list them.
#[must_use]
pub fn references(found: &[(ReviewHeader, ReviewListener)]) -> Vec<ReviewRef> {
    found.iter().map(|(h, _)| h.reference.clone()).collect()
}
