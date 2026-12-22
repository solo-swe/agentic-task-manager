//! `comments.md` in ADR-018's model: a `##` heading per chain (what it is about, the round it was made in, its ID), a
//! hidden line with its exact anchor and its resolution, its snippet quoted, then its first comment and, under it, its
//! replies:
//!
//! ```markdown
//! ## src/app.rs:40 · round 2 · t3
//! <!-- chain {"anchor":{"line":{"commit":"<sha>","path":"src/app.rs","line":40}},"resolved":{"by":"Ann","at":"…"}} -->
//! > let total = 0;
//!
//! - [x] **Ann** · 2026-12-01T10:00:00Z · c5
//!   Why zero?
//!   - **claude:1** · 2026-12-01T10:05:00Z · c6
//!     Fixed.
//! ```
//!
//! The first comment's box (`[ ]`, `[x]`, or `[poke]` for a poke) is for people reading the file; the hidden line is
//! what atm reads. A draft is marked `[draft]` before its author. People read and may edit the file: what atm can't
//! read back is kept where it was and reported (for `atm doctor`), never dropped.

use atm_common::review::{ChainId, CommentId};
use atm_common::{Actor, Instant, ProjectPath};
use atm_vcs::{LineNumber, LineOrigin};
use serde::{Deserialize, Serialize};

use crate::code_review::{
    Anchor, Chain, ChainPlace, Comment, CommentContent, CommentKind, CommentState, FileVersion,
    LivePosition, Markdown, Resolution, RoundNumber, Snippet,
};

use super::commit_named;

/// A line atm couldn't read, kept where it was: after the chain it followed (or at the top).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadableLine {
    /// The chain it came after, none at the top of the file.
    pub after: Option<ChainId>,
    /// Its line number in the file read (1-based).
    pub line: usize,
    pub text: String,
}

/// A `comments.md`: its chains, and what couldn't be read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommentsFile {
    /// The chains, in the file's order.
    pub chains: Vec<Chain>,
    pub unread: Vec<UnreadableLine>,
}

impl CommentsFile {
    /// What `atm doctor` says about the file: a line per line it couldn't read.
    #[must_use]
    pub fn problems(&self) -> Vec<String> {
        self.unread
            .iter()
            .map(|u| {
                format!(
                    "comments.md line {}: not a comment atm can read: {}",
                    u.line, u.text
                )
            })
            .collect()
    }
}

const SEP: &str = " · ";
const THE_REVIEW: &str = "(the review)";
const LIVE: &str = "live";
const OPEN: &str = "[ ] ";
const RESOLVED: &str = "[x] ";
const POKE: &str = "[poke] ";
const DRAFT: &str = "[draft] ";
const META_START: &str = "<!-- chain ";
const META_END: &str = " -->";
/// The mark before a body line that would read as a comment's first line (ATM-658).
const ESCAPE: char = '\\';

/// A chain's hidden line as written.
#[derive(Serialize, Deserialize)]
struct Meta {
    anchor: AnchorJson,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    resolved: Option<ResolutionJson>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum AnchorJson {
    Line {
        commit: String,
        path: String,
        line: u32,
    },
    Live {
        path: String,
        line: u32,
        content: String,
    },
    File {
        commit: String,
        path: String,
    },
    Review,
}

#[derive(Serialize, Deserialize)]
struct ResolutionJson {
    by: Actor,
    at: Instant,
}

fn anchor_json(anchor: &Anchor) -> AnchorJson {
    match anchor {
        Anchor::Line(origin) => AnchorJson::Line {
            commit: origin.commit.to_string(),
            path: origin.path.to_string(),
            line: origin.line.0,
        },
        Anchor::Live(live) => AnchorJson::Live {
            path: live.path.to_string(),
            line: live.line.0,
            content: live.content.clone(),
        },
        Anchor::File(file) => AnchorJson::File {
            commit: file.commit.to_string(),
            path: file.path.to_string(),
        },
        Anchor::Review => AnchorJson::Review,
    }
}

/// The anchor a hidden line names, its commits checked as full IDs and its paths as project paths.
fn anchor_of(json: AnchorJson) -> Option<Anchor> {
    let path = |p: &str| ProjectPath::parse(p).ok();
    let commit = |c: &str| commit_named(c, "comments.md").ok();
    Some(match json {
        AnchorJson::Line {
            commit: c,
            path: p,
            line,
        } => Anchor::Line(LineOrigin {
            commit: commit(&c)?.object().clone(),
            path: path(&p)?,
            line: counted(line)?,
        }),
        AnchorJson::Live {
            path: p,
            line,
            content,
        } => Anchor::Live(LivePosition {
            path: path(&p)?,
            line: counted(line)?,
            content,
        }),
        AnchorJson::File { commit: c, path: p } => Anchor::File(FileVersion {
            commit: commit(&c)?,
            path: path(&p)?,
        }),
        AnchorJson::Review => Anchor::Review,
    })
}

/// A line number read back: lines count from 1.
fn counted(line: u32) -> Option<LineNumber> {
    (line > 0).then_some(LineNumber(line))
}

fn meta_line(chain: &Chain) -> String {
    let json = serde_json::to_string(&Meta {
        anchor: anchor_json(&chain.place.anchor),
        resolved: chain.resolution.as_ref().map(|r| ResolutionJson {
            by: r.by.clone(),
            at: r.at,
        }),
    })
    .expect("a chain's anchor is JSON");
    // `>` only ever appears in JSON's strings: escaped, the line can never close the HTML comment it is in
    format!("{META_START}{}{META_END}", json.replace('>', "\\u003e"))
}

fn read_meta(line: &str) -> Option<(Anchor, Option<Resolution>)> {
    let json = line.strip_prefix(META_START)?.strip_suffix(META_END)?;
    let meta: Meta = serde_json::from_str(json).ok()?;
    Some((
        anchor_of(meta.anchor)?,
        meta.resolved.map(|r| Resolution { by: r.by, at: r.at }),
    ))
}

fn heading(chain: &Chain, live: bool) -> String {
    let what = match &chain.place.anchor {
        Anchor::Line(origin) => format!("{}:{}", origin.path, origin.line.0),
        Anchor::Live(position) => format!("{}:{}", position.path, position.line.0),
        Anchor::File(file) => file.path.to_string(),
        Anchor::Review => THE_REVIEW.to_owned(),
    };
    let made_in = if live {
        LIVE.to_owned()
    } else {
        format!("round {}", chain.place.made_in)
    };
    format!("## {what}{SEP}{made_in}{SEP}{}", chain.id.0)
}

/// A chain's ID: `t4`, or `t4-2` for the second of an older atm's chains with several first comments.
fn chain_id(text: &str) -> Option<ChainId> {
    let rest = text.strip_prefix('t')?;
    let (number, part) = rest.split_once('-').unwrap_or((rest, "1"));
    (number.parse::<u32>().is_ok() && part.parse::<u32>().is_ok()).then(|| ChainId(text.to_owned()))
}

/// A heading's chain ID and the round it was made in (round 1 for a live review's).
fn read_heading(line: &str) -> Option<(ChainId, RoundNumber)> {
    let mut parts: Vec<&str> = line.strip_prefix("## ")?.split(SEP).collect();
    let id = chain_id(parts.pop()?)?;
    let made_in = match parts.pop()? {
        LIVE => RoundNumber::FIRST,
        round => RoundNumber::new(round.strip_prefix("round ")?.parse().ok()?)?,
    };
    (!parts.is_empty()).then_some((id, made_in))
}

/// A comment's first line, as written.
struct CommentLine<'a> {
    depth: usize,
    poke: bool,
    draft: bool,
    author: &'a str,
    at: &'a str,
    id: &'a str,
}

fn comment_line(line: &str) -> Option<CommentLine<'_>> {
    let spaces = line.len() - line.trim_start_matches(' ').len();
    if !spaces.is_multiple_of(2) {
        return None;
    }
    let mut rest = line[spaces..].strip_prefix("- ")?;
    let (mut poke, mut draft) = (false, false);
    loop {
        if let Some(after) = rest
            .strip_prefix(OPEN)
            .or_else(|| rest.strip_prefix(RESOLVED))
        {
            rest = after;
        } else if let Some(after) = rest.strip_prefix(POKE) {
            (poke, rest) = (true, after);
        } else if let Some(after) = rest.strip_prefix(DRAFT) {
            (draft, rest) = (true, after);
        } else {
            break;
        }
    }
    let (author, rest) = rest.strip_prefix("**")?.split_once(&format!("**{SEP}"))?;
    let (at, id) = rest.rsplit_once(SEP)?;
    let numbered = id
        .strip_prefix('c')
        .is_some_and(|n| n.parse::<u32>().is_ok());
    if author.is_empty() || at.is_empty() || !numbered {
        return None;
    }
    Some(CommentLine {
        depth: spaces / 2,
        poke,
        draft,
        author,
        at,
        id,
    })
}

fn comment_shaped(line: &str) -> bool {
    comment_line(line.trim_start_matches(' ').trim_start_matches(ESCAPE)).is_some()
}

/// A body line as written: one of a comment's shape gets an escape mark after its indent (ATM-658, I31).
fn escape(line: &str) -> String {
    if !comment_shaped(line) {
        return line.to_owned();
    }
    let rest = line.trim_start_matches(' ');
    format!("{}{ESCAPE}{rest}", &line[..line.len() - rest.len()])
}

fn unescape(line: &str) -> String {
    let rest = line.trim_start_matches(' ');
    match rest.strip_prefix(ESCAPE) {
        Some(unmarked) if comment_shaped(rest) => {
            format!("{}{unmarked}", &line[..line.len() - rest.len()])
        }
        _ => line.to_owned(),
    }
}

fn write_comment(out: &mut Vec<String>, comment: &Comment, depth: usize, resolved: bool) {
    let at = comment.at;
    let comment = &comment.content;
    let indent = "  ".repeat(depth);
    let mark = match (comment.kind, depth) {
        (CommentKind::Poke, _) => POKE,
        (CommentKind::Remark, 0) if resolved => RESOLVED,
        (CommentKind::Remark, 0) => OPEN,
        (CommentKind::Remark, _) => "",
    };
    let draft = if comment.state == CommentState::Draft {
        DRAFT
    } else {
        ""
    };
    out.push(format!(
        "{indent}- {mark}{draft}**{}**{SEP}{}{SEP}{}",
        comment.author, at, comment.id.0
    ));
    for line in comment.body.as_str().trim_end().lines() {
        out.push(if line.is_empty() {
            String::new()
        } else {
            format!("{indent}  {}", escape(line))
        });
    }
}

/// Whether `text` is a `comments.md` of this format, or empty (as either format writes a review with no chain): an
/// older atm's has no hidden line.
#[must_use]
pub fn is_current(text: &str) -> bool {
    text.trim().is_empty() || text.lines().any(|line| line.starts_with(META_START))
}

/// Whether `text` is a live review's `comments.md`: its chains' headings name no round.
#[must_use]
pub fn is_live(text: &str) -> bool {
    text.lines()
        .filter(|line| line.starts_with("## "))
        .any(|line| line.rsplit(SEP).nth(1) == Some(LIVE))
}

/// The file's text: `chains` (of a live review's, `live`), and the lines kept from what couldn't be read.
#[must_use]
pub fn write(chains: &[Chain], unread: &[UnreadableLine], live: bool) -> String {
    let unread_after = |after: Option<&ChainId>| -> Vec<String> {
        unread
            .iter()
            .filter(|u| u.after.as_ref() == after)
            .map(|u| u.text.clone())
            .collect()
    };
    let mut out: Vec<String> = unread_after(None);
    for chain in chains {
        if !out.is_empty() {
            out.push(String::new());
        }
        out.push(heading(chain, live));
        out.push(meta_line(chain));
        if let Some(snippet) = &chain.place.snippet {
            for line in snippet.text().lines() {
                out.push(if line.is_empty() {
                    ">".into()
                } else {
                    format!("> {line}")
                });
            }
            out.push(String::new());
        }
        write_comment(&mut out, &chain.first, 0, chain.resolution.is_some());
        for reply in &chain.replies {
            write_comment(&mut out, reply, 1, false);
        }
        out.extend(unread_after(Some(&chain.id)));
    }
    if out.is_empty() {
        return String::new();
    }
    out.join("\n") + "\n"
}

/// A chain as far as it is read.
struct PartialChain {
    id: ChainId,
    made_in: RoundNumber,
    anchor: Anchor,
    resolution: Option<Resolution>,
    snippet: Vec<String>,
    /// Each comment with its depth and its body as far as it is read.
    comments: Vec<(usize, Comment, String)>,
}

impl PartialChain {
    /// The chain, if it has its first comment.
    fn finish(self) -> Option<Chain> {
        let mut comments = self.comments.into_iter().map(|(_, mut c, body)| {
            c.content.body = Markdown::new(body.trim_end());
            c
        });
        let first = comments.next()?;
        Some(Chain {
            id: self.id,
            place: ChainPlace {
                anchor: self.anchor,
                made_in: self.made_in,
                snippet: (!self.snippet.is_empty()).then(|| Snippet::new(&self.snippet.join("\n"))),
            },
            first,
            replies: comments.collect(),
            resolution: self.resolution,
        })
    }
}

fn comment_of(line: &CommentLine) -> Option<Comment> {
    Some(Comment {
        content: CommentContent {
            id: CommentId(line.id.to_owned()),
            kind: if line.poke {
                CommentKind::Poke
            } else {
                CommentKind::Remark
            },
            author: Actor::from(line.author),
            body: Markdown::new(String::new()),
            state: if line.draft {
                CommentState::Draft
            } else {
                CommentState::Published
            },
        },
        at: Instant::parse(line.at)?,
    })
}

/// Where the reader is in the file.
enum Place {
    /// Before the first chain.
    Top,
    /// After a heading, before its hidden line.
    Heading(ChainId, RoundNumber, usize, String),
    /// In a chain.
    Chain(PartialChain),
    /// In a chain that couldn't be read: its lines are kept as they are.
    Unreadable(Option<ChainId>),
}

/// The chains in a file's text, and the lines atm couldn't read (kept, with where they were).
#[must_use]
pub fn read(text: &str) -> CommentsFile {
    let text = text.replace("\r\n", "\n");
    let mut file = CommentsFile::default();
    let mut place = Place::Top;
    let mut last: Option<ChainId> = None;
    let keep = |file: &mut CommentsFile, after: &Option<ChainId>, line: usize, text: &str| {
        file.unread.push(UnreadableLine {
            after: after.clone(),
            line,
            text: text.to_owned(),
        });
    };
    let close = |file: &mut CommentsFile, place: Place| {
        if let Place::Chain(chain) = place
            && let Some(done) = chain.finish()
        {
            file.chains.push(done);
        }
    };
    for (number, line) in text.lines().enumerate().map(|(i, l)| (i + 1, l)) {
        if line.starts_with("## ") {
            let previous = std::mem::replace(&mut place, Place::Top);
            if let Place::Heading(_, _, at, heading) = &previous {
                keep(&mut file, &last, *at, heading);
            }
            close(&mut file, previous);
            place = if let Some((id, made_in)) = read_heading(line) {
                Place::Heading(id, made_in, number, line.to_owned())
            } else {
                keep(&mut file, &last, number, line);
                Place::Unreadable(last.clone())
            };
            continue;
        }
        match &mut place {
            Place::Top => {
                if !line.is_empty() {
                    keep(&mut file, &None, number, line);
                }
            }
            Place::Unreadable(after) => {
                let after = after.clone();
                keep(&mut file, &after, number, line);
            }
            Place::Heading(id, made_in, at, heading) => {
                if let Some((anchor, resolution)) = read_meta(line) {
                    last = Some(id.clone());
                    place = Place::Chain(PartialChain {
                        id: id.clone(),
                        made_in: *made_in,
                        anchor,
                        resolution,
                        snippet: Vec::new(),
                        comments: Vec::new(),
                    });
                } else {
                    let (at, heading) = (*at, heading.clone());
                    keep(&mut file, &last, at, &heading);
                    keep(&mut file, &last, number, line);
                    place = Place::Unreadable(last.clone());
                }
            }
            Place::Chain(chain) => read_chain_line(&mut file, chain, number, line),
        }
    }
    if let Place::Heading(_, _, at, heading) = &place {
        keep(&mut file, &last, *at, heading);
    }
    close(&mut file, place);
    file
}

fn read_chain_line(file: &mut CommentsFile, chain: &mut PartialChain, number: usize, line: &str) {
    let kept = |file: &mut CommentsFile| {
        file.unread.push(UnreadableLine {
            after: Some(chain.id.clone()),
            line: number,
            text: line.to_owned(),
        });
    };
    if chain.comments.is_empty() && (line == ">" || line.starts_with("> ")) {
        chain
            .snippet
            .push(line.strip_prefix("> ").unwrap_or("").to_owned());
        return;
    }
    if let Some(item) = comment_line(line) {
        // The first comment, then its replies under it; a second first comment, or a time that isn't one, is kept
        let fits = (item.depth == 0) == chain.comments.is_empty() && item.depth <= 1;
        match comment_of(&item).filter(|_| fits) {
            Some(comment) => chain.comments.push((item.depth, comment, String::new())),
            None => kept(file),
        }
        return;
    }
    match chain.comments.last_mut() {
        Some((depth, _, body)) => {
            let indent = "  ".repeat(*depth + 1);
            if line.is_empty() {
                body.push('\n');
            } else if let Some(text) = line.strip_prefix(&indent) {
                body.push_str(&unescape(text));
                body.push('\n');
            } else {
                kept(file);
            }
        }
        None if line.is_empty() => {}
        None => kept(file),
    }
}
