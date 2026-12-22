//! A review folder in ADR-018's model (§7), written and read back: text only, no files (the folder store reads and
//! writes them).
//!
//! - `review.md`: the header between `+++` lines (`format = 2` marks it this model's, which `atm db migrate` writes
//!   when it converts a folder of an older atm, [`super::convert`]; `kind = "live"` a live review's, whatever its
//!   status), then the summary.
//! - `rounds/N.json`: `{ "commit": "<sha>", "note": …, "by": …, "at": …, "version": 1 }`, or for a round that stored
//!   its change (a review converted from an older atm) `"base"` (none for files reviewed whole) in place of `"commit"`,
//!   the change beside it in `rounds/N.diff`.
//! - `comments.md`: [`comments`].
//!
//! Every commit ID read back is checked as a full object ID before it can reach the VCS (ATM-659).

use atm_common::review::{Patch, ReviewId, Status, Takeover};
use atm_common::{Actor, Error, Instant, ObjectId, ProjectPath, Result, TaskHandle};
use serde::{Deserialize, Serialize};
use toml::value::Datetime;

use crate::code_review::{
    CodeReview, CodeVersion, CommitCodeVersion, CommitId, DiffCodeVersion, LiveReview, Markdown,
    ReviewData, ReviewIdentity, ReviewModel, ReviewTitle, Round, RoundContent, RoundNumber,
};

pub mod comments;

/// The format `review.md`'s header names.
pub const FORMAT: u32 = 2;

/// The version of a round file's shape.
const ROUND_VERSION: u32 = 1;

/// A review as its folder keeps it: the review in the model, and the lines of `comments.md` atm couldn't read, kept to
/// be written back where they were.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewRecord {
    pub review: ReviewModel,
    pub unread: Vec<comments::UnreadableLine>,
}

/// A round's file and, for a round that stored its change, the change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundFile {
    pub number: RoundNumber,
    pub json: String,
    pub diff: Option<String>,
}

/// A review folder's text: `review.md`, `comments.md` and the rounds' files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderText {
    pub review_md: String,
    pub comments_md: String,
    pub rounds: Vec<RoundFile>,
}

/// What kind of review a folder holds: told by the header, never by its status (a live review closed is still live).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ReviewKind {
    #[default]
    Code,
    Live,
}

impl ReviewKind {
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's skip_serializing_if passes a reference"
    )]
    fn is_code(&self) -> bool {
        *self == Self::Code
    }
}

/// `review.md`'s header as written: the dates as TOML dates.
#[derive(Serialize, Deserialize)]
struct Header {
    format: u32,
    /// A code review's is left out
    #[serde(default, skip_serializing_if = "ReviewKind::is_code")]
    kind: ReviewKind,
    id: String,
    number: u32,
    title: String,
    status: String,
    #[serde(default)]
    covers: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    references: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    worker: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    taken_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    taken_at: Option<Datetime>,
    #[serde(default)]
    reviewers: Vec<String>,
    /// The submodule a code review's commits are in; none for the project's own
    #[serde(default, skip_serializing_if = "Option::is_none")]
    submodule: Option<String>,
    /// The commit its work starts from; none for a code review of files reviewed whole, which starts from no files
    #[serde(default, skip_serializing_if = "Option::is_none")]
    baseline: Option<String>,
    created: Datetime,
    updated: Datetime,
}

/// `rounds/N.json` as written.
#[derive(Serialize, Deserialize)]
struct RoundJson {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    base: Option<String>,
    note: String,
    by: Actor,
    at: Instant,
    version: u32,
}

/// Waiting on the reviewers is written `open`, as atm has always written it, so an older atm still lists the review.
fn stored(status: Status) -> &'static str {
    match status {
        Status::Waiting => "open",
        other => other.name(),
    }
}

fn status_of(name: &str) -> Result<Status> {
    if name == "open" {
        return Ok(Status::Waiting);
    }
    Status::EVERY
        .into_iter()
        .find(|s| s.name() == name)
        .ok_or_else(|| invalid(&format!("no status {name}")))
}

fn invalid(what: &str) -> Error {
    Error::Invalid(format!("review.md's header can't be read: {what}"))
}

fn date(at: Instant) -> Result<Datetime> {
    at.to_string()
        .parse()
        .map_err(|e| Error::failed(format!("the time {at}: {e}")))
}

fn instant(date: &Datetime, what: &str) -> Result<Instant> {
    Instant::parse_rfc3339(&date.to_string())
        .ok_or_else(|| invalid(&format!("its {what} ({date}) isn't a time")))
}

/// A commit a file names, checked as a full object ID (ATM-659): never a name git could read as an option.
pub(crate) fn commit_named(id: &str, file: &str) -> Result<CommitId> {
    ObjectId::parse(id)
        .map(CommitId::new)
        .map_err(|_| Error::Invalid(format!("{file}: {id:?} isn't a commit's full ID")))
}

fn tasks(handles: &[TaskHandle]) -> Vec<String> {
    handles.iter().map(ToString::to_string).collect()
}

fn handles(names: &[String], what: &str) -> Result<Vec<TaskHandle>> {
    names
        .iter()
        .map(|n| {
            TaskHandle::parse(n)
                .map_err(|_| invalid(&format!("{what} {n:?} is no task's key or ID")))
        })
        .collect()
}

/// A code review's baseline as the header writes it: a commit, or none for no files.
fn baseline_written(baseline: &dyn CodeVersion) -> Result<Option<String>> {
    if let Some(commit) = baseline.commit() {
        return Ok(Some(commit.to_string()));
    }
    let nothing = DiffCodeVersion {
        base: None,
        patch: Patch::default(),
    };
    if baseline.same_as(&nothing) {
        return Ok(None);
    }
    Err(Error::failed(
        "a review that starts from a stored change can't be written",
    ))
}

fn header_of(record: &ReviewRecord) -> Result<Header> {
    let (kind, data, covers, references, submodule, baseline) = match &record.review {
        ReviewModel::Code(code) => (
            ReviewKind::Code,
            &code.data,
            tasks(&code.covers),
            tasks(&code.references),
            code.submodule.as_ref().map(ToString::to_string),
            baseline_written(code.baseline())?,
        ),
        ReviewModel::Live(live) => (
            ReviewKind::Live,
            &live.data,
            Vec::new(),
            Vec::new(),
            None,
            Some(live.baseline.to_string()),
        ),
    };
    Ok(Header {
        format: FORMAT,
        kind,
        id: record.review.identity().id.0.clone(),
        number: record.review.identity().number,
        title: data.title.as_str().to_owned(),
        status: stored(data.status).to_owned(),
        covers,
        references,
        author: data.author.as_ref().map(ToString::to_string),
        worker: data.worker.as_ref().map(|t| t.by.to_string()),
        taken_from: data
            .worker
            .as_ref()
            .and_then(|t| t.from.as_ref())
            .map(ToString::to_string),
        taken_at: data.worker.as_ref().map(|t| date(t.at)).transpose()?,
        reviewers: data.reviewers.iter().map(ToString::to_string).collect(),
        submodule,
        baseline,
        created: date(data.created)?,
        updated: date(data.updated)?,
    })
}

fn round_file(kept: &Round) -> Result<RoundFile> {
    let round = &kept.content;
    let version = &*round.version;
    let (commit, base, diff) =
        if let Some(diff) = version.as_any().downcast_ref::<DiffCodeVersion>() {
            (
                None,
                diff.base.as_ref().map(ToString::to_string),
                Some(diff.patch.0.clone()),
            )
        } else {
            let commit = version.commit().ok_or_else(|| {
                Error::failed(format!("round {}'s version can't be written", round.number))
            })?;
            (Some(commit.to_string()), None, None)
        };
    let json = serde_json::to_string_pretty(&RoundJson {
        commit,
        base,
        note: round.note.as_str().to_owned(),
        by: round.by.clone(),
        at: kept.at,
        version: ROUND_VERSION,
    })
    .map_err(|e| Error::failed(format!("round {}: {e}", round.number)))?;
    Ok(RoundFile {
        number: round.number,
        json: json + "\n",
        diff,
    })
}

/// The folder's text for `record`.
///
/// # Errors
/// A time TOML can't write, or a version this format has no way to write (a baseline that is a stored change).
pub fn write(record: &ReviewRecord) -> Result<FolderText> {
    let toml = toml::to_string(&header_of(record)?)
        .map_err(|e| Error::failed(format!("the review's header: {e}")))?;
    let (summary, chains, rounds) = match &record.review {
        ReviewModel::Code(code) => (
            &code.data.summary,
            code.chains(),
            code.rounds()
                .iter()
                .map(round_file)
                .collect::<Result<_>>()?,
        ),
        ReviewModel::Live(live) => (&live.data.summary, live.chains.as_slice(), Vec::new()),
    };
    let live = matches!(record.review, ReviewModel::Live(_));
    Ok(FolderText {
        review_md: review_text(&toml, summary.as_str()),
        comments_md: comments::write(chains, &record.unread, live),
        rounds,
    })
}

/// `review.md`: its header's TOML between `+++` lines, then the summary, if any.
fn review_text(toml: &str, summary: &str) -> String {
    let summary = summary.trim_end();
    if summary.is_empty() {
        format!("+++\n{toml}+++\n")
    } else {
        format!("+++\n{toml}+++\n\n{summary}\n")
    }
}

/// A header's fields as this format's header, or why they aren't one.
fn header_from(fields: toml::Table) -> Result<Header> {
    toml::Value::Table(fields)
        .try_into()
        .map_err(|e: toml::de::Error| invalid(&e.to_string()))
}

/// `review.md`'s header as its fields, and its summary: what the merge driver merges field by field.
///
/// # Errors
/// `Invalid` when the text has no header of this format.
pub(crate) fn header_fields(text: &str) -> Result<(toml::Table, String)> {
    let (toml, summary) = split_header(text)?;
    let fields: toml::Table = toml::from_str(&toml).map_err(|e| invalid(&e.to_string()))?;
    let header = header_from(fields.clone())?;
    if header.format != FORMAT {
        return Err(invalid(&format!(
            "it is of format {}, not {FORMAT}",
            header.format
        )));
    }
    Ok((fields, summary))
}

/// When the review whose header has `fields` last changed; none when they aren't a header.
pub(crate) fn updated_of(fields: &toml::Table) -> Option<Instant> {
    let header = header_from(fields.clone()).ok()?;
    instant(&header.updated, "update time").ok()
}

/// `review.md`'s text from its header's fields and its summary, the fields in the order atm writes them.
///
/// # Errors
/// `Invalid` when the fields aren't a header of this format.
pub(crate) fn with_fields(fields: toml::Table, summary: &str) -> Result<String> {
    let toml = toml::to_string(&header_from(fields)?)
        .map_err(|e| Error::failed(format!("the review's header: {e}")))?;
    Ok(review_text(&toml, summary))
}

/// Whether `review.md`'s text is of this format: an older atm's is converted first (`atm db migrate`).
#[must_use]
pub fn is_current(review_md: &str) -> bool {
    split_header(review_md)
        .ok()
        .and_then(|(toml, _)| toml::from_str::<toml::Table>(&toml).ok())
        .and_then(|table| table.get("format").and_then(toml::Value::as_integer))
        == Some(i64::from(FORMAT))
}

/// Whether `review.md` is an older atm's: a header that reads, with no `format` (`atm db migrate` converts it). A file
/// that is neither this nor the current format is broken, and [`read`] says how.
#[must_use]
pub fn is_older(review_md: &str) -> bool {
    split_header(review_md)
        .ok()
        .and_then(|(toml, _)| toml::from_str::<toml::Table>(&toml).ok())
        .is_some_and(|table| !table.contains_key("format"))
}

/// The header's TOML and the summary.
fn split_header(text: &str) -> Result<(String, String)> {
    let text = text.replace("\r\n", "\n");
    let rest = text
        .strip_prefix("+++\n")
        .ok_or_else(|| Error::Invalid("review.md doesn't start with its header (+++)".into()))?;
    let (head, after) = match rest.find("\n+++\n") {
        Some(at) => (&rest[..=at], &rest[at + 5..]),
        None => match rest.strip_suffix("\n+++") {
            Some(head) => (&rest[..=head.len()], ""),
            None => {
                return Err(Error::Invalid(
                    "review.md's header has no closing +++".into(),
                ));
            }
        },
    };
    let summary = after.strip_prefix('\n').unwrap_or(after).trim_end();
    Ok((head.to_owned(), summary.to_owned()))
}

fn round_of(file: &RoundFile) -> Result<Round> {
    let name = format!("rounds/{}.json", file.number);
    let json: RoundJson =
        serde_json::from_str(&file.json).map_err(|e| Error::Invalid(format!("{name}: {e}")))?;
    let version: Box<dyn CodeVersion> = match (&json.commit, &file.diff) {
        (Some(commit), _) => Box::new(CommitCodeVersion {
            commit: commit_named(commit, &name)?,
        }),
        (None, Some(diff)) => Box::new(DiffCodeVersion {
            base: json
                .base
                .as_deref()
                .map(|b| commit_named(b, &name))
                .transpose()?,
            patch: Patch(diff.clone()),
        }),
        (None, None) => {
            return Err(Error::Invalid(format!(
                "{name} names no commit, and rounds/{}.diff isn't there",
                file.number
            )));
        }
    };
    Ok(Round {
        content: RoundContent {
            number: file.number,
            version,
            note: Markdown::new(json.note),
            by: json.by,
        },
        at: json.at,
    })
}

/// The review a folder's text holds; its reference is `CR-<number>` (the store makes it `CR-<number>.<n>` when two
/// reviews share a number).
///
/// # Errors
/// `Invalid` when `review.md` has no header this format reads, a round file can't be read, or a chain's round isn't
/// there; the review can't be known without them. What `comments.md` has that atm can't read is kept, not refused.
pub fn read(text: &FolderText) -> Result<ReviewRecord> {
    let (toml, summary) = split_header(&text.review_md)?;
    let header: Header = toml::from_str(&toml).map_err(|e| invalid(&e.to_string()))?;
    if header.format != FORMAT {
        return Err(invalid(&format!(
            "it is of format {}, not {FORMAT}",
            header.format
        )));
    }
    let updated = instant(&header.updated, "update time")?;
    let worker = header
        .worker
        .map(|by| -> Result<Takeover> {
            Ok(Takeover {
                by: Actor::from(by),
                from: header.taken_from.map(Actor::from),
                at: header
                    .taken_at
                    .as_ref()
                    .map(|at| instant(at, "take time"))
                    .transpose()?
                    .unwrap_or(updated),
            })
        })
        .transpose()?;
    let status = status_of(&header.status)?;
    let data = ReviewData {
        title: ReviewTitle::new(header.title),
        summary: Markdown::new(summary),
        status,
        author: header.author.map(Actor::from),
        worker,
        reviewers: header.reviewers.into_iter().map(Actor::from).collect(),
        created: instant(&header.created, "creation time")?,
        updated,
    };
    let identity = ReviewIdentity::numbered(ReviewId(header.id), header.number);
    let baseline = header
        .baseline
        .as_deref()
        .map(|b| commit_named(b, "review.md"))
        .transpose()?;
    let file = comments::read(&text.comments_md);
    let review = if header.kind == ReviewKind::Live {
        let baseline = baseline.ok_or_else(|| invalid("a live review needs its baseline"))?;
        ReviewModel::Live(LiveReview {
            identity,
            data,
            baseline,
            chains: file.chains,
        })
    } else {
        let start: Box<dyn CodeVersion> = match baseline {
            Some(commit) => Box::new(CommitCodeVersion { commit }),
            None => Box::new(DiffCodeVersion {
                base: None,
                patch: Patch::default(),
            }),
        };
        let mut code = CodeReview::starting_at(
            identity,
            data,
            handles(&header.covers, "its covered task")?,
            start,
        );
        code.references = handles(&header.references, "its referenced task")?;
        code.submodule = header
            .submodule
            .map(|s| {
                ProjectPath::parse(&s)
                    .map_err(|_| invalid(&format!("its submodule {s:?} isn't a path")))
            })
            .transpose()?;
        let mut rounds = text.rounds.clone();
        rounds.sort_by_key(|r| r.number);
        for round in &rounds {
            code.restore_round(round_of(round)?)?;
        }
        for chain in file.chains {
            code.add_chain(chain)?;
        }
        ReviewModel::Code(code)
    };
    Ok(ReviewRecord {
        review,
        unread: file.unread,
    })
}

#[cfg(test)]
mod tests;
