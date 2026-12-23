//! Whether anyone listens to an open review (ATM-1157, docs/review-ownership-design.md §2.4): its worker's watch holds
//! its lease, or everyone is told no one does (`atm status`, the nudge to every agent, `watch.orphaned`, the dashboard).
//! Known on this machine only: another clone's watches aren't.

use serde::Serialize;

use atm_common::review::ReviewRef;
use atm_common::review_watch::WatchReader;

use atm_review::code_review::{ReviewData, ReviewModel};

use super::{Actor, Project, Result, ReviewFilter, listens, reviews, watch_key, watches};

/// Who answers an open review, and whether they listen, as this machine knows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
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

/// Who answers the review `data` is of (its worker, else its author), and whether they listen.
#[must_use]
pub fn listener(project: &Project, data: &ReviewData) -> ReviewListener {
    let Some(who) = data.answered_by() else {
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

/// [`listener`] of an open review ([`ReviewData::answerable`]); none for a live or ended one, which no one takes over:
/// what the dashboard's list and page show (ATM-1157).
#[must_use]
pub fn open_listener(project: &Project, data: &ReviewData) -> Option<ReviewListener> {
    data.answerable().then(|| listener(project, data))
}

/// The project's open reviews no one listens to ([`ReviewListener::unheard`]), by number, each with its listener.
///
/// # Errors
/// The reviews can't be read.
pub fn unlistened(project: &Project) -> Result<Vec<(ReviewModel, ReviewListener)>> {
    let mut found: Vec<(ReviewModel, ReviewListener)> = reviews::store(project)?
        .list(&ReviewFilter::default())?
        .into_iter()
        .filter(|review| review.data().answerable())
        .map(|review| {
            let heard = listener(project, review.data());
            (review, heard)
        })
        .filter(|(_, heard)| heard.unheard())
        .collect();
    found.sort_by_key(|(review, _)| review.identity().number);
    Ok(found)
}

/// The references of `found`, as status lines and `watch.orphaned` list them.
#[must_use]
pub fn references(found: &[(ReviewModel, ReviewListener)]) -> Vec<ReviewRef> {
    found
        .iter()
        .map(|(review, _)| review.identity().reference.clone())
        .collect()
}
