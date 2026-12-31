use std::collections::{BTreeSet, HashMap, HashSet};

use atm_common::{Error, Result};

use crate::code_review::{Chain as ModelChain, Comment as ModelComment, CommentState, ReviewModel};
use crate::files::comments_md::{self, CommentsFile};
use crate::files::review_md;
use crate::folder::format::{self, comments};
use crate::model::{Chain, ChainId, Comment, CommentId, ReviewHeader};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileFormat {
    Current,
    Older,
    Empty,
}

fn shared_format(sides: [FileFormat; 2]) -> Result<FileFormat> {
    let has = |f: FileFormat| sides.contains(&f);
    match (has(FileFormat::Current), has(FileFormat::Older)) {
        (true, true) => Err(Error::Refused(
            "one branch's review files were written by an older atm: run `atm db migrate` on it first"
                .into(),
        )),
        (true, false) => Ok(FileFormat::Current),
        (false, true) => Ok(FileFormat::Older),
        (false, false) => Ok(FileFormat::Empty),
    }
}

fn comments_format(text: &str) -> FileFormat {
    if text.trim().is_empty() {
        FileFormat::Empty
    } else if comments::is_current(text) {
        FileFormat::Current
    } else {
        FileFormat::Older
    }
}

fn review_format(text: &str) -> FileFormat {
    if format::is_older(text) {
        FileFormat::Older
    } else {
        FileFormat::Current
    }
}

fn number(id: &str) -> u32 {
    id.get(1..).and_then(|n| n.parse().ok()).unwrap_or(0)
}

fn same_comment(a: &Comment, b: &Comment) -> bool {
    a.author == b.author && a.at == b.at && a.body == b.body
}

fn same_chain(a: &Chain, b: &Chain) -> bool {
    let started = |chain: &Chain| chain.comments.first().map(|c| (c.author.clone(), c.at));
    a.anchor == b.anchor && started(a) == started(b)
}

fn three_way<'v, T: PartialEq>(base: Option<&T>, ours: &'v T, theirs: &'v T) -> Option<&'v T> {
    if ours == theirs || base == Some(theirs) {
        Some(ours)
    } else if base == Some(ours) {
        Some(theirs)
    } else {
        None
    }
}

struct Merger {
    base_chains: HashSet<String>,
    base_comments: HashMap<String, Comment>,
    used_comments: HashSet<String>,
    used_chains: HashSet<String>,
    next_comment: u32,
    next_chain: u32,
    conflicts: Vec<String>,
}

impl Merger {
    fn fresh_comment(&mut self) -> CommentId {
        self.next_comment += 1;
        CommentId(format!("c{}", self.next_comment))
    }

    fn adopt(&mut self, comment: &Comment) -> Comment {
        let mut comment = comment.clone();
        if self.used_comments.contains(&comment.id.0) {
            comment.id = self.fresh_comment();
        }
        self.used_comments.insert(comment.id.0.clone());
        comment.replies = comment.replies.iter().map(|r| self.adopt(r)).collect();
        comment
    }

    fn merge_list(&mut self, ours: &mut Vec<Comment>, theirs: &[Comment]) {
        for their in theirs {
            let base = self.base_comments.get(&their.id.0).cloned();
            let at = ours.iter().position(|c| c.id == their.id);
            match at {
                Some(i) if base.is_some() || same_comment(&ours[i], their) => {
                    let mine = &mut ours[i];
                    match three_way(base.as_ref().map(|b| &b.body), &mine.body, &their.body) {
                        Some(body) => mine.body = body.clone(),
                        None => self.conflicts.push(format!(
                            "comments.md {}: its text changed on both branches (this branch's kept)",
                            mine.id
                        )),
                    }
                    mine.resolved = three_way(
                        base.as_ref().map(|b| &b.resolved),
                        &mine.resolved,
                        &their.resolved,
                    )
                    .copied()
                    .unwrap_or(Some(false));
                    let replies = their.replies.clone();
                    let mut mine_replies = std::mem::take(&mut ours[i].replies);
                    self.merge_list(&mut mine_replies, &replies);
                    ours[i].replies = mine_replies;
                }
                _ if base.is_some() => {}
                _ => {
                    let adopted = self.adopt(their);
                    ours.push(adopted);
                }
            }
        }
        ours.sort_by_key(|comment| comment.at);
    }
}

fn all_ids(file: &CommentsFile) -> (Vec<String>, Vec<String>) {
    let chains = file.chains.iter().map(|c| c.id.0.clone()).collect();
    let comments = file
        .chains
        .iter()
        .flat_map(|chain| chain.comments.iter().flat_map(Comment::all))
        .map(|c| c.id.0.clone())
        .collect();
    (chains, comments)
}

/// `comments.md` merged: the text to write, and the conflicts (each kept as this branch has it).
///
/// # Errors
/// One side is in ADR-018's format and the other in an older atm's.
pub fn merge_comments(base: &str, ours: &str, theirs: &str) -> Result<(String, Vec<String>)> {
    Ok(
        match shared_format([comments_format(ours), comments_format(theirs)])? {
            FileFormat::Older => merge_older_comments(base, ours, theirs),
            FileFormat::Current | FileFormat::Empty => {
                let base = if comments_format(base) == FileFormat::Older {
                    ""
                } else {
                    base
                };
                merge_current_comments(base, ours, theirs)
            }
        },
    )
}

fn same_model_chain(a: &ModelChain, b: &ModelChain) -> bool {
    a.place.anchor == b.place.anchor
        && (&a.first.content.author, a.first.at) == (&b.first.content.author, b.first.at)
}

fn same_model_comment(a: &ModelComment, b: &ModelComment) -> bool {
    a.content.author == b.content.author && a.at == b.at && a.content.body == b.content.body
}

fn ordinal(id: &str) -> u32 {
    let digits: String = id
        .chars()
        .skip(1)
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().unwrap_or(0)
}

struct CommentMerger {
    base_comments: HashMap<String, ModelComment>,
    used_comments: HashSet<String>,
    next_comment: u32,
    conflicts: Vec<String>,
}

impl CommentMerger {
    fn adopt(&mut self, comment: &ModelComment) -> ModelComment {
        let mut comment = comment.clone();
        if self.used_comments.contains(&comment.content.id.0) {
            self.next_comment += 1;
            comment.content.id = CommentId(format!("c{}", self.next_comment));
        }
        self.used_comments.insert(comment.content.id.0.clone());
        comment
    }

    fn merge(&mut self, mine: &mut ModelComment, their: &ModelComment) {
        let base = self
            .base_comments
            .get(&mine.content.id.0)
            .map(|b| b.content.clone());
        let (mine, their) = (&mut mine.content, &their.content);
        match three_way(base.as_ref().map(|b| &b.body), &mine.body, &their.body) {
            Some(body) => mine.body = body.clone(),
            None => self.conflicts.push(format!(
                "comments.md {}: its text changed on both branches (this branch's kept)",
                mine.id
            )),
        }
        mine.state = three_way(base.as_ref().map(|b| &b.state), &mine.state, &their.state)
            .copied()
            .unwrap_or(CommentState::Published);
    }

    fn merge_replies(&mut self, ours: &mut Vec<ModelComment>, theirs: &[ModelComment]) {
        for their in theirs {
            let in_base = self.base_comments.contains_key(&their.content.id.0);
            match ours.iter().position(|c| c.content.id == their.content.id) {
                Some(i) if in_base || same_model_comment(&ours[i], their) => {
                    self.merge(&mut ours[i], their);
                }
                _ if in_base => {}
                _ => {
                    let adopted = self.adopt(their);
                    ours.push(adopted);
                }
            }
        }
        ours.sort_by_key(|comment| comment.at);
    }
}

fn merge_current_comments(base: &str, ours: &str, theirs: &str) -> (String, Vec<String>) {
    let live = [base, ours, theirs].into_iter().any(comments::is_live);
    let [base, ours, theirs] = [base, ours, theirs].map(comments::read);
    let files = [&base, &ours, &theirs];
    let most = |of: &dyn Fn(&comments::CommentsFile) -> Vec<u32>| {
        files.iter().flat_map(|f| of(f)).max().unwrap_or(0)
    };
    let mut merger = CommentMerger {
        base_comments: base
            .chains
            .iter()
            .flat_map(ModelChain::comments)
            .map(|c| (c.content.id.0.clone(), c.clone()))
            .collect(),
        used_comments: ours
            .chains
            .iter()
            .flat_map(ModelChain::comments)
            .map(|c| c.content.id.0.clone())
            .collect(),
        next_comment: most(&|f| {
            f.chains
                .iter()
                .flat_map(ModelChain::comments)
                .map(|c| ordinal(&c.content.id.0))
                .collect()
        }),
        conflicts: Vec::new(),
    };
    let mut used_chains: HashSet<String> = ours.chains.iter().map(|c| c.id.0.clone()).collect();
    let mut next_chain = most(&|f| f.chains.iter().map(|c| ordinal(&c.id.0)).collect());
    let mut result = ours.clone();
    for their in &theirs.chains {
        let base_chain = base.chains.iter().find(|c| c.id == their.id);
        match result.chains.iter().position(|c| c.id == their.id) {
            Some(i) if base_chain.is_some() || same_model_chain(&result.chains[i], their) => {
                let mine = &mut result.chains[i];
                if let Some(anchor) = three_way(
                    base_chain.map(|b| &b.place.anchor),
                    &mine.place.anchor,
                    &their.place.anchor,
                ) {
                    mine.place.anchor = anchor.clone();
                }
                mine.resolution = match three_way(
                    base_chain.map(|b| &b.resolution),
                    &mine.resolution,
                    &their.resolution,
                ) {
                    Some(resolution) => resolution.clone(),
                    None if mine.resolution.is_some() && their.resolution.is_some() => {
                        mine.resolution.clone()
                    }
                    None => None,
                };
                merger.merge(&mut mine.first, &their.first);
                let mut replies = std::mem::take(&mut mine.replies);
                merger.merge_replies(&mut replies, &their.replies);
                mine.replies = replies;
            }
            _ if base_chain.is_some() => {}
            _ => {
                let mut chain = their.clone();
                if used_chains.contains(&chain.id.0) {
                    next_chain += 1;
                    chain.id = ChainId(format!("t{next_chain}"));
                }
                used_chains.insert(chain.id.0.clone());
                chain.first = merger.adopt(&their.first);
                chain.replies = their.replies.iter().map(|r| merger.adopt(r)).collect();
                result.chains.push(chain);
            }
        }
    }
    let kept: HashSet<String> = result.unread.iter().map(|u| u.text.clone()).collect();
    result.unread.extend(
        theirs
            .unread
            .iter()
            .filter(|u| !kept.contains(&u.text))
            .cloned(),
    );
    (
        comments::write(&result.chains, &result.unread, live),
        merger.conflicts,
    )
}

fn merge_older_comments(base: &str, ours: &str, theirs: &str) -> (String, Vec<String>) {
    let [base, ours, theirs] = [base, ours, theirs].map(comments_md::read);
    let (base_chain_ids, _) = all_ids(&base);
    let (our_chains, our_comments) = all_ids(&ours);
    let max = |ids: &[&CommentsFile], chains: bool| {
        ids.iter()
            .flat_map(|f| {
                let (c, m) = all_ids(f);
                if chains { c } else { m }
            })
            .map(|id| number(&id))
            .max()
            .unwrap_or(0)
    };
    let mut merger = Merger {
        base_chains: base_chain_ids.into_iter().collect(),
        base_comments: base
            .chains
            .iter()
            .flat_map(|chain| chain.comments.iter().flat_map(Comment::all))
            .map(|c| (c.id.0.clone(), c.clone()))
            .collect(),
        used_comments: our_comments.into_iter().collect(),
        used_chains: our_chains.into_iter().collect(),
        next_comment: max(&[&base, &ours, &theirs], false),
        next_chain: max(&[&base, &ours, &theirs], true),
        conflicts: Vec::new(),
    };
    let mut result = ours.clone();
    for their in &theirs.chains {
        let in_base = merger.base_chains.contains(&their.id.0);
        match result.chains.iter().position(|c| c.id == their.id) {
            Some(i) if in_base || same_chain(&result.chains[i], their) => {
                let mut comments = std::mem::take(&mut result.chains[i].comments);
                merger.merge_list(&mut comments, &their.comments);
                result.chains[i].comments = comments;
            }
            _ if in_base => {}
            _ => {
                let mut chain = their.clone();
                if merger.used_chains.contains(&chain.id.0) {
                    merger.next_chain += 1;
                    chain.id = ChainId(format!("t{}", merger.next_chain));
                }
                merger.used_chains.insert(chain.id.0.clone());
                chain.comments = their.comments.iter().map(|c| merger.adopt(c)).collect();
                result.chains.push(chain);
            }
        }
    }
    let kept: HashSet<String> = result.unread.iter().map(|u| u.text.clone()).collect();
    result.unread.extend(
        theirs
            .unread
            .iter()
            .filter(|u| !kept.contains(&u.text))
            .cloned(),
    );
    (comments_md::write(&result), merger.conflicts)
}

fn pick<T: PartialEq + Clone>(base: Option<&T>, ours: &T, theirs: &T, theirs_later: bool) -> T {
    three_way(base, ours, theirs)
        .unwrap_or(if theirs_later { theirs } else { ours })
        .clone()
}

/// `review.md` merged: field by field, what one side changed since the base; what both changed, the side updated
/// last. Never a conflict.
///
/// # Errors
/// A side whose header can't be read, or one side in ADR-018's format and the other in an older atm's (the merge is
/// then git's, by hand).
pub fn merge_review(base: &str, ours: &str, theirs: &str) -> Result<String> {
    match shared_format([review_format(ours), review_format(theirs)])? {
        FileFormat::Current => merge_current_review(base, ours, theirs),
        FileFormat::Older | FileFormat::Empty => merge_older_review(base, ours, theirs),
    }
}

fn merge_current_review(base: &str, ours: &str, theirs: &str) -> Result<String> {
    let base = format::header_fields(base).ok();
    let (our_fields, our_summary) = format::header_fields(ours)?;
    let (their_fields, their_summary) = format::header_fields(theirs)?;
    let theirs_later = format::updated_of(&their_fields) > format::updated_of(&our_fields);
    let (b_fields, b_summary) = match &base {
        Some((fields, summary)) => (Some(fields), Some(summary)),
        None => (None, None),
    };
    let keys: BTreeSet<&String> = our_fields
        .keys()
        .chain(their_fields.keys())
        .chain(b_fields.into_iter().flat_map(toml::Table::keys))
        .collect();
    let mut fields = toml::Table::new();
    for key in keys {
        let in_base = b_fields.map(|f| f.get(key));
        let picked = pick(
            in_base.as_ref(),
            &our_fields.get(key),
            &their_fields.get(key),
            theirs_later,
        );
        if let Some(value) = picked {
            fields.insert(key.clone(), value.clone());
        }
    }
    let summary = pick(b_summary, &our_summary, &their_summary, theirs_later);
    format::with_fields(fields, &summary)
}

fn merge_older_review(base: &str, ours: &str, theirs: &str) -> Result<String> {
    let base = review_md::read(base).ok();
    let (our_header, our_summary) = review_md::read(ours)?;
    let (their_header, their_summary) = review_md::read(theirs)?;
    let theirs_later = their_header.updated > our_header.updated;
    let (b_header, b_summary) = match &base {
        Some((h, s)) => (Some(h), Some(s)),
        None => (None, None),
    };
    let header = ReviewHeader {
        title: pick(
            b_header.map(|h| &h.title),
            &our_header.title,
            &their_header.title,
            theirs_later,
        ),
        status: pick(
            b_header.map(|h| &h.status),
            &our_header.status,
            &their_header.status,
            theirs_later,
        ),
        tasks: pick(
            b_header.map(|h| &h.tasks),
            &our_header.tasks,
            &their_header.tasks,
            theirs_later,
        ),
        reviewers: pick(
            b_header.map(|h| &h.reviewers),
            &our_header.reviewers,
            &their_header.reviewers,
            theirs_later,
        ),
        worker: pick(
            b_header.map(|h| &h.worker),
            &our_header.worker,
            &their_header.worker,
            theirs_later,
        ),
        updated: if theirs_later {
            their_header.updated
        } else {
            our_header.updated
        },
        ..our_header.clone()
    };
    let summary = pick(b_summary, &our_summary, &their_summary, theirs_later);
    review_md::write(&header, &summary)
}

/// Two copies of one review merged from their common ancestor `base`, by the review folders' own merge
/// ([`merge_review`], [`merge_comments`]; ADR-022 §4, one merge rule): each field as the side that changed it has it,
/// each side's comments kept, an ID both gave renumbered. Without a base, the later copy's header and resolutions win,
/// `theirs` when both were updated at the same time, and both copies' comments are kept. The rounds are `ours`'s,
/// then `theirs`'s past them.
///
/// # Errors
/// A copy that can't be written as a review folder's text, or the merged text that can't be read back.
pub fn merge_copies(
    base: Option<&ReviewModel>,
    ours: &ReviewModel,
    theirs: &ReviewModel,
) -> Result<ReviewModel> {
    let text = |review: &ReviewModel| {
        format::write(&format::ReviewRecord {
            review: review.clone(),
            unread: Vec::new(),
        })
    };
    let (ours_text, theirs_text) = (text(ours)?, text(theirs)?);
    let base_text = base.map(text).transpose()?;
    let (base_review, base_comments) = base_text
        .as_ref()
        .map_or(("", ""), |b| (b.review_md.as_str(), b.comments_md.as_str()));
    let ours_later = ours.data().updated > theirs.data().updated;
    let review_md = if base.is_none() && !ours_later {
        merge_review("", &theirs_text.review_md, &ours_text.review_md)?
    } else {
        merge_review(base_review, &ours_text.review_md, &theirs_text.review_md)?
    };
    let (comments_md, _) = merge_comments(
        base_comments,
        &ours_text.comments_md,
        &theirs_text.comments_md,
    )?;
    let mut rounds = ours_text.rounds;
    let past = rounds.len();
    rounds.extend(theirs_text.rounds.into_iter().skip(past));
    let mut merged = format::read(&format::FolderText {
        review_md,
        comments_md,
        rounds,
    })?
    .review;
    if base.is_none() {
        resolve_as(&mut merged, if ours_later { ours } else { theirs });
    }
    Ok(merged)
}

fn resolve_as(merged: &mut ReviewModel, later: &ReviewModel) {
    let (ReviewModel::Code(merged), ReviewModel::Code(later)) = (merged, later) else {
        return;
    };
    let resolutions: Vec<_> = merged
        .chains()
        .iter()
        .filter_map(|chain| {
            let theirs = later.chains().iter().find(|l| same_model_chain(l, chain))?;
            Some((chain.id.clone(), theirs.resolution.clone()))
        })
        .collect();
    for (id, resolution) in resolutions {
        if let Ok(chain) = merged.chain_mut(&id) {
            chain.resolution = resolution;
        }
    }
}

#[cfg(test)]
mod current_tests;

#[cfg(test)]
mod copies_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Actor, Anchor, ReviewId, ReviewRef, Status};
    use atm_common::Instant;

    fn at_time(text: &str) -> Instant {
        Instant::parse(text).unwrap()
    }

    fn comment(id: &str, author: &str, at: &str, body: &str, resolved: Option<bool>) -> Comment {
        Comment {
            id: CommentId(id.into()),
            author: Actor::from(author),
            at: at_time(at),
            body: body.into(),
            resolved,
            poke: false,
            replies: Vec::new(),
        }
    }

    fn chain(id: &str, path: Option<&str>, comments: Vec<Comment>) -> Chain {
        Chain {
            id: ChainId(id.into()),
            anchor: Anchor {
                round: Some(1),
                path: path.map(String::from),
                lines: path.map(|_| (1, 2)),
                ..Anchor::default()
            },
            comments,
        }
    }

    fn file(chains: Vec<Chain>) -> String {
        comments_md::write(&CommentsFile {
            chains,
            unread: Vec::new(),
        })
    }

    const T1: &str = "2026-11-17T10:00:00Z";
    const T2: &str = "2026-11-17T11:00:00Z";
    const T3: &str = "2026-11-17T12:00:00Z";

    #[test]
    fn comments_added_on_both_branches_are_all_kept_the_others_renumbered() {
        let first = comment("c1", "Hakan", T1, "Why?", Some(false));
        let base = file(vec![chain("t1", Some("a.rs"), vec![first.clone()])]);
        let mut ours_first = first.clone();
        ours_first
            .replies
            .push(comment("c2", "claude:A", T2, "Because.", None));
        let ours = file(vec![
            chain("t1", Some("a.rs"), vec![ours_first]),
            chain(
                "t2",
                Some("b.rs"),
                vec![comment("c3", "Hakan", T2, "On b.", Some(false))],
            ),
        ]);
        let mut their_first = first.clone();
        their_first
            .replies
            .push(comment("c2", "Ana", T3, "Agreed.", None));
        their_first.resolved = Some(true);
        let theirs = file(vec![
            chain("t1", Some("a.rs"), vec![their_first]),
            chain(
                "t2",
                None,
                vec![comment("c3", "Ana", T3, "Overall fine.", Some(false))],
            ),
        ]);
        let (text, conflicts) = merge_comments(&base, &ours, &theirs).unwrap();
        assert!(conflicts.is_empty(), "{conflicts:?}");
        let merged = comments_md::read(&text);
        assert!(merged.unread.is_empty(), "{text}");
        let ids: Vec<(String, Vec<(String, String)>)> = merged
            .chains
            .iter()
            .map(|c| {
                (
                    c.id.0.clone(),
                    c.comments
                        .iter()
                        .flat_map(Comment::all)
                        .map(|x| (x.id.0.clone(), x.body.clone()))
                        .collect(),
                )
            })
            .collect();
        assert_eq!(
            ids,
            [
                (
                    "t1".into(),
                    vec![
                        ("c1".into(), "Why?".into()),
                        ("c2".into(), "Because.".into()),
                        ("c4".into(), "Agreed.".into())
                    ]
                ),
                ("t2".into(), vec![("c3".into(), "On b.".into())]),
                ("t3".into(), vec![("c5".into(), "Overall fine.".into())]),
            ]
        );
        assert_eq!(
            merged.chains[0].comments[0].resolved,
            Some(true),
            "resolved on theirs, untouched on ours"
        );
    }

    #[test]
    fn the_same_text_edited_on_both_is_a_conflict_and_ours_stays_and_open_wins() {
        let base = file(vec![chain(
            "t1",
            None,
            vec![comment("c1", "Hakan", T1, "One.", Some(true))],
        )]);
        let ours = file(vec![chain(
            "t1",
            None,
            vec![comment("c1", "Hakan", T1, "One, ours.", Some(false))],
        )]);
        let theirs = file(vec![chain(
            "t1",
            None,
            vec![comment("c1", "Hakan", T1, "One, theirs.", Some(true))],
        )]);
        let (text, conflicts) = merge_comments(&base, &ours, &theirs).unwrap();
        assert_eq!(conflicts.len(), 1);
        let merged = comments_md::read(&text);
        assert_eq!(merged.chains[0].comments[0].body, "One, ours.");
        assert_eq!(merged.chains[0].comments[0].resolved, Some(false));
        let same = file(vec![chain(
            "t1",
            None,
            vec![
                comment("c1", "Hakan", T1, "One.", Some(true)),
                comment("c2", "Ana", T2, "Two.", Some(false)),
            ],
        )]);
        let (text, _) = merge_comments(&base, &same, &same).unwrap();
        assert_eq!(comments_md::read(&text).chains[0].comments.len(), 2);
    }

    fn header(status: Status, title: &str, updated: &str) -> ReviewHeader {
        ReviewHeader {
            id: ReviewId("0193a8f2-0000-7000-8000-000000003fa1".into()),
            reference: ReviewRef::numbered(7),
            number: 7,
            title: title.into(),
            status,
            tasks: vec![atm_common::TaskHandle::parse("ATM-1").unwrap()],
            author: Some(Actor::from("claude:A")),
            worker: None,
            reviewers: Vec::new(),
            baseline: None,
            created: at_time(T1),
            updated: at_time(updated),
        }
    }

    #[test]
    fn the_header_takes_each_sides_change_and_on_both_the_later() {
        let base = review_md::write(&header(Status::Waiting, "Title", T1), "Summary.").unwrap();
        let ours =
            review_md::write(&header(Status::Waiting, "Better title", T2), "Summary.").unwrap();
        let theirs =
            review_md::write(&header(Status::Approved, "Title", T3), "Summary, theirs.").unwrap();
        let (merged, summary) =
            review_md::read(&merge_review(&base, &ours, &theirs).unwrap()).unwrap();
        assert_eq!(
            (
                merged.title.as_str(),
                merged.status,
                merged.updated,
                summary.as_str()
            ),
            (
                "Better title",
                Status::Approved,
                at_time(T3),
                "Summary, theirs."
            )
        );
        let ours =
            review_md::write(&header(Status::ChangesRequested, "Title", T2), "Summary.").unwrap();
        let (merged, _) = review_md::read(&merge_review(&base, &ours, &theirs).unwrap()).unwrap();
        assert_eq!(merged.status, Status::Approved);
        assert!(merge_review(&base, "no header", &theirs).is_err());
    }

    #[test]
    fn a_take_on_one_side_reaches_the_merge() {
        let base = review_md::write(&header(Status::Waiting, "Title", T1), "Summary.").unwrap();
        let take = crate::model::Takeover {
            by: Actor::from("claude:B"),
            from: Some(Actor::from("claude:A")),
            at: at_time(T2),
        };
        let taken = ReviewHeader {
            worker: Some(take.clone()),
            ..header(Status::Waiting, "Title", T2)
        };
        let ours = review_md::write(&taken, "Summary.").unwrap();
        let theirs = review_md::write(&header(Status::Approved, "Title", T3), "Summary.").unwrap();
        let (merged, _) = review_md::read(&merge_review(&base, &ours, &theirs).unwrap()).unwrap();
        assert_eq!(
            (merged.worker, merged.status),
            (Some(take), Status::Approved)
        );
    }

    fn shape(text: &str) -> Vec<(String, Vec<(String, String)>)> {
        comments_md::read(text)
            .chains
            .iter()
            .map(|c| {
                (
                    c.id.0.clone(),
                    c.comments
                        .iter()
                        .flat_map(Comment::all)
                        .map(|x| (x.id.0.clone(), x.body.clone()))
                        .collect(),
                )
            })
            .collect()
    }

    fn with_replies(mut comment: Comment, replies: Vec<Comment>) -> Comment {
        comment.replies = replies;
        comment
    }

    #[test]
    fn what_ours_deleted_since_the_base_stays_deleted() {
        let first = comment("c1", "Hakan", T1, "Why?", Some(false));
        let reply = comment("c3", "Ana", T2, "Because.", None);
        let base = file(vec![
            chain(
                "t1",
                Some("a.rs"),
                vec![with_replies(first.clone(), vec![reply.clone()])],
            ),
            chain(
                "t2",
                None,
                vec![comment("c2", "Hakan", T1, "Overall.", Some(false))],
            ),
        ]);
        let ours = file(vec![chain("t1", Some("a.rs"), vec![first.clone()])]);
        let mut edited_reply = reply;
        edited_reply.body = "Because, edited.".into();
        let theirs = file(vec![
            chain(
                "t1",
                Some("a.rs"),
                vec![with_replies(first, vec![edited_reply])],
            ),
            chain(
                "t2",
                None,
                vec![comment("c2", "Hakan", T1, "Overall, edited.", Some(false))],
            ),
        ]);
        let (text, conflicts) = merge_comments(&base, &ours, &theirs).unwrap();
        assert!(conflicts.is_empty(), "{conflicts:?}");
        assert_eq!(
            shape(&text),
            [("t1".into(), vec![("c1".into(), "Why?".into())])]
        );
    }

    #[test]
    fn a_text_edited_on_one_side_only_is_taken_from_that_side() {
        let base = file(vec![chain(
            "t1",
            None,
            vec![
                comment("c1", "Hakan", T1, "One.", Some(false)),
                comment("c2", "Ana", T2, "Two.", Some(false)),
            ],
        )]);
        let ours = file(vec![chain(
            "t1",
            None,
            vec![
                comment("c1", "Hakan", T1, "One, ours.", Some(false)),
                comment("c2", "Ana", T2, "Two.", Some(false)),
            ],
        )]);
        let theirs = file(vec![chain(
            "t1",
            None,
            vec![
                comment("c1", "Hakan", T1, "One.", Some(false)),
                comment("c2", "Ana", T2, "Two, theirs.", Some(false)),
            ],
        )]);
        let (text, conflicts) = merge_comments(&base, &ours, &theirs).unwrap();
        assert!(conflicts.is_empty(), "{conflicts:?}");
        assert_eq!(
            shape(&text),
            [(
                "t1".into(),
                vec![
                    ("c1".into(), "One, ours.".into()),
                    ("c2".into(), "Two, theirs.".into())
                ]
            )]
        );
    }

    #[test]
    fn lines_atm_could_not_read_on_theirs_are_added_once() {
        let unread = |texts: &[&str]| {
            texts
                .iter()
                .enumerate()
                .map(|(i, t)| comments_md::UnreadableLine {
                    after: None,
                    line: i + 1,
                    text: (*t).into(),
                })
                .collect()
        };
        let chains = vec![chain(
            "t1",
            None,
            vec![comment("c1", "Hakan", T1, "One.", Some(false))],
        )];
        let side = |texts: &[&str]| {
            comments_md::write(&CommentsFile {
                chains: chains.clone(),
                unread: unread(texts),
            })
        };
        let base = side(&["stray A"]);
        let ours = side(&["stray A"]);
        let theirs = side(&["stray A", "stray B"]);
        let (text, _) = merge_comments(&base, &ours, &theirs).unwrap();
        let texts: Vec<String> = comments_md::read(&text)
            .unread
            .into_iter()
            .map(|u| u.text)
            .collect();
        assert_eq!(texts, ["stray A", "stray B"], "{text}");
        assert_eq!(shape(&text).len(), 1);
    }

    #[test]
    fn a_chain_new_on_both_with_the_same_id_anchor_and_first_comment_is_one_chain() {
        let first = comment("c1", "Hakan", T1, "Hi.", Some(false));
        let ours = file(vec![chain("t1", Some("a.rs"), vec![first.clone()])]);
        let theirs = file(vec![chain(
            "t1",
            Some("a.rs"),
            vec![with_replies(
                first,
                vec![comment("c2", "Ana", T2, "Hello.", None)],
            )],
        )]);
        let (text, conflicts) = merge_comments("", &ours, &theirs).unwrap();
        assert!(conflicts.is_empty(), "{conflicts:?}");
        assert_eq!(
            shape(&text),
            [(
                "t1".into(),
                vec![("c1".into(), "Hi.".into()), ("c2".into(), "Hello.".into())]
            )]
        );
    }

    #[test]
    fn comments_are_kept_oldest_first() {
        let first = comment("c1", "Hakan", T1, "One.", Some(false));
        let base = file(vec![chain("t1", None, vec![first.clone()])]);
        let ours = file(vec![chain(
            "t1",
            None,
            vec![
                first.clone(),
                comment("c2", "Hakan", T3, "Late.", Some(false)),
            ],
        )]);
        let theirs = file(vec![chain(
            "t1",
            None,
            vec![first, comment("c2", "Ana", T2, "Early.", Some(false))],
        )]);
        let (text, _) = merge_comments(&base, &ours, &theirs).unwrap();
        assert_eq!(
            shape(&text),
            [(
                "t1".into(),
                vec![
                    ("c1".into(), "One.".into()),
                    ("c3".into(), "Early.".into()),
                    ("c2".into(), "Late.".into())
                ]
            )]
        );
    }

    #[test]
    fn with_no_base_both_sides_chains_are_kept() {
        assert_eq!(
            merge_comments("", "", "").unwrap(),
            (String::new(), Vec::new())
        );
        let ours = file(vec![chain(
            "t1",
            Some("a.rs"),
            vec![comment("c1", "Hakan", T1, "Ours.", Some(false))],
        )]);
        let theirs = file(vec![chain(
            "t1",
            Some("a.rs"),
            vec![comment("c1", "Ana", T2, "Theirs.", Some(false))],
        )]);
        let (text, conflicts) = merge_comments("", &ours, &theirs).unwrap();
        assert!(conflicts.is_empty(), "{conflicts:?}");
        assert_eq!(
            shape(&text),
            [
                ("t1".into(), vec![("c1".into(), "Ours.".into())]),
                ("t2".into(), vec![("c2".into(), "Theirs.".into())]),
            ]
        );
        assert_eq!(
            shape(&merge_comments("", "", &theirs).unwrap().0),
            shape(&theirs)
        );
        assert_eq!(
            shape(&merge_comments("", &ours, "").unwrap().0),
            shape(&ours)
        );
    }

    fn merged(base: &str, ours: &str, theirs: &str) -> (ReviewHeader, String) {
        review_md::read(&merge_review(base, ours, theirs).unwrap()).unwrap()
    }

    #[test]
    fn with_an_unreadable_base_both_changed_and_the_later_side_wins() {
        let ours = review_md::write(&header(Status::Waiting, "Ours", T2), "Ours.").unwrap();
        let theirs = review_md::write(&header(Status::Approved, "Theirs", T3), "Theirs.").unwrap();
        let (h, s) = merged("not a review", &ours, &theirs);
        assert_eq!(
            (h.title.as_str(), h.status, h.updated, s.as_str()),
            ("Theirs", Status::Approved, at_time(T3), "Theirs.")
        );
        let ours = review_md::write(
            &header(Status::Waiting, "Ours", "2026-11-17T13:00:00Z"),
            "Ours.",
        )
        .unwrap();
        let (h, s) = merged("", &ours, &theirs);
        assert_eq!(
            (h.title.as_str(), h.status, s.as_str()),
            ("Ours", Status::Waiting, "Ours.")
        );
    }

    #[test]
    fn both_changed_and_updated_at_the_same_time_keeps_ours() {
        let base = review_md::write(&header(Status::Waiting, "Title", T1), "Summary.").unwrap();
        let ours =
            review_md::write(&header(Status::ChangesRequested, "Title", T2), "Summary.").unwrap();
        let theirs = review_md::write(&header(Status::Approved, "Title", T2), "Summary.").unwrap();
        let (h, _) = merged(&base, &ours, &theirs);
        assert_eq!(
            (h.status, h.updated),
            (Status::ChangesRequested, at_time(T2))
        );
    }

    #[test]
    fn tasks_reviewers_and_summary_are_merged_field_by_field() {
        let base = review_md::write(&header(Status::Waiting, "Title", T1), "Summary.").unwrap();
        let mut our_header = header(Status::Waiting, "Title", T2);
        our_header.tasks = vec![
            atm_common::TaskHandle::parse("ATM-1").unwrap(),
            atm_common::TaskHandle::parse("ATM-2").unwrap(),
        ];
        let ours = review_md::write(&our_header, "Summary, ours.").unwrap();
        let mut their_header = header(Status::Waiting, "Retitled", T3);
        their_header.reviewers = vec![Actor::from("Ana")];
        let theirs = review_md::write(&their_header, "Summary.").unwrap();
        let (h, s) = merged(&base, &ours, &theirs);
        assert_eq!(
            h.tasks,
            ["ATM-1", "ATM-2"].map(|t| atm_common::TaskHandle::parse(t).unwrap())
        );
        assert_eq!(h.reviewers, [Actor::from("Ana")]);
        assert_eq!(h.title, "Retitled");
        assert_eq!(s, "Summary, ours.");
        assert_eq!(h.updated, at_time(T3));
    }

    #[test]
    fn an_unreadable_theirs_is_an_error() {
        let base = review_md::write(&header(Status::Waiting, "Title", T1), "Summary.").unwrap();
        assert!(merge_review(&base, &base, "no header").is_err());
    }
}
