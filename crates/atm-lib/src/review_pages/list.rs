//! The reviews list: which reviews a page's query keeps, the latest activity first (ATM-574).

use std::collections::HashMap;
use std::path::PathBuf;

use atm_review::folder::UnreadableFolder;
use serde::Serialize;

use super::{
    Actor, Deserialize, Error, FileStore, Project, Result, Review, ReviewFilter, ReviewHeader,
    ReviewStore, Status, TASK_DIR, me, needs, reviews, waiting_for,
};

/// Which reviews a page lists (`…/reviews?q=&status=&author=&reviewer=&task=&branch=`): each one given must fit.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewQuery {
    /// Every word in its title, summary or comments, in any case.
    #[serde(default)]
    pub q: String,
    /// One of these statuses (none: any).
    #[serde(default)]
    pub status: Vec<String>,
    /// Its author.
    #[serde(default)]
    pub author: Option<String>,
    /// One of its reviewers.
    #[serde(default)]
    pub reviewer: Option<String>,
    /// It reviews this task (its key).
    #[serde(default)]
    pub task: Option<String>,
    /// It is on this branch.
    #[serde(default)]
    pub branch: Option<String>,
}

/// The statuses a query's `status=` stands for: `open`, every review not decided yet (ATM-613: the list's *Open*);
/// any other, its own.
pub(super) fn status_named(name: &str) -> Result<Vec<Status>> {
    Status::filter_named(name).ok_or_else(|| {
        Error::Invalid(format!(
            "{name}: not a review status (open, draft, waiting, live, changes_requested, approved, closed)"
        ))
    })
}

/// Whether a review found on `branch` fits the query's author, reviewer and branch (the store has done its statuses
/// and task).
pub(super) fn fits(header: &ReviewHeader, branch: Option<&str>, query: &ReviewQuery) -> bool {
    let named = |wanted: &Option<String>, actual: Option<&str>| {
        wanted
            .as_deref()
            .is_none_or(|w| w.is_empty() || actual == Some(w))
    };
    let author = header.author.as_ref().map(ToString::to_string);
    named(&query.author, author.as_deref())
        && query
            .reviewer
            .as_deref()
            .is_none_or(|r| r.is_empty() || header.reviewers.iter().any(|x| *x == *r))
        && named(&query.branch, branch)
}

/// The query's words, in lower case.
pub(super) fn words(q: &str) -> Vec<String> {
    q.split_whitespace().map(str::to_lowercase).collect()
}

/// Whether every word is in the review's title, summary or a comment.
pub(super) fn mentions(review: &Review, words: &[String]) -> bool {
    let mut text = format!("{} {}", review.header.title, review.summary);
    for comment in review.comments() {
        text.push(' ');
        text.push_str(&comment.body);
    }
    let text = text.to_lowercase();
    words.iter().all(|w| text.contains(w))
}

/// The working copies' reviews, whole, by ID: each copy's read once, when a review found there is first asked for
/// (ATM-775). Reading one review from its store reads the whole folder to find it, so a list asking for each in turn
/// read n² of them.
#[derive(Default)]
pub(super) struct Wholes(HashMap<PathBuf, HashMap<String, Review>>);

impl Wholes {
    /// A review found in one of the working copies, read from that copy (else the project's own store).
    pub(super) fn of(
        &mut self,
        found: &reviews::ReviewLocation,
        store: &dyn ReviewStore,
    ) -> Result<Review> {
        let copy = self.0.entry(found.working_copy.clone()).or_insert_with(|| {
            FileStore::open(&found.working_copy.join(TASK_DIR))
                .and_then(|s| s.reviews())
                .map(|all| {
                    all.into_iter()
                        .map(|r| (r.header.id.0.clone(), r))
                        .collect()
                })
                .unwrap_or_default()
        });
        match copy.get(&found.header.id.0) {
            Some(review) => Ok(review.clone()),
            None => store.get_review(&found.header.reference),
        }
    }
}

/// A review in the reviews list, served in this order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListedReview {
    pub review: ReviewHeader,
    /// The branch it was found on; none in the project's own working copy.
    pub branch: Option<String>,
    /// How many comment chains it has.
    pub chains: usize,
    /// How many comments are open.
    pub open: usize,
    /// Whether its decision or round is the reader's ([`needs`]).
    pub needs_you: bool,
    /// What it waits on the reader for ([`waiting_for`]), if anything.
    pub waiting: Option<&'static str>,
    /// When it began waiting on its reviewers: its latest round's time (ATM-610, the list's "waited 3 days").
    pub waiting_since: Option<String>,
    /// Decided, approved or closed (ATM-714): atm's rule, which the list's groups read instead of their own copy.
    pub ended: bool,
}

/// The reviews list a page shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReviewList {
    /// The latest activity first.
    pub reviews: Vec<ListedReview>,
    /// The reviews' folders atm can't read (ATM-617), whatever the query: such a review has no status or task to
    /// filter by, and left out it would only be missing.
    pub unreadable: Vec<UnreadableFolder>,
    /// Who the reader is.
    pub you: Actor,
}

/// The reviews of every working copy the query keeps.
///
/// # Errors
/// A status that isn't one; the project has neither a folder nor reviews given; a review that can't be read.
pub fn list_reviews(project: &Project, query: &ReviewQuery) -> Result<ReviewList> {
    let statuses = query
        .status
        .iter()
        .map(|s| status_named(s))
        .collect::<Result<Vec<_>>>()?
        .concat();
    if project.root().is_none() && project.given_reviews().is_none() {
        return Err(Error::NotFound(
            "this project has no folder with reviews".into(),
        ));
    }
    let store = reviews::store(project)?;
    let filter = ReviewFilter {
        statuses,
        task: query
            .task
            .as_deref()
            .filter(|t| !t.is_empty())
            .map(|t| reviews::task_reference(project, t)),
    };
    // A project in a folder has its reviews in each of its working copies; one without (a project in memory) has its
    // store's only, on no branch
    let (found, mut wholes) = match project.root() {
        Some(root) => (
            reviews::list_naming(project, root, &filter)?,
            Some(Wholes::default()),
        ),
        None => (
            store
                .list_reviews(&filter)?
                .into_iter()
                .map(|header| reviews::ReviewLocation {
                    header,
                    branch: None,
                    working_copy: PathBuf::new(),
                })
                .collect(),
            None,
        ),
    };
    let (me, words) = (me(project), words(&query.q));
    let mut listed: Vec<ListedReview> = Vec::new();
    for found in found {
        if !fits(&found.header, found.branch.as_deref(), query) {
            continue;
        }
        let review = match &mut wholes {
            Some(wholes) => wholes.of(&found, &store)?,
            None => store.get_review(&found.header.reference)?,
        };
        if !mentions(&review, &words) {
            continue;
        }
        listed.push(ListedReview {
            branch: found.branch.clone(),
            chains: review.chains.len(),
            open: review.open_comments().count(),
            needs_you: needs(&review.header, &me),
            waiting: waiting_for(&review, &me),
            waiting_since: review.rounds.last().map(|r| r.at.clone()),
            ended: review.header.status.ended(),
            review: review.header,
        });
    }
    listed.sort_by(|a, b| b.review.updated.cmp(&a.review.updated));
    Ok(ReviewList {
        reviews: listed,
        unreadable: store.unreadable()?,
        you: me,
    })
}
