/// `review.md`: the header between `+++` lines, then the author's summary.
pub mod review_md {
    use atm_common::{Error, Instant, ObjectId, Result, TaskHandle};
    use serde::{Deserialize, Serialize};
    use toml::value::Datetime;

    use crate::model::{Actor, ReviewHeader, ReviewId, ReviewRef, Status, Takeover};

    #[derive(Serialize, Deserialize)]
    struct Header {
        id: String,
        number: u32,
        title: String,
        status: String,
        #[serde(default)]
        tasks: Vec<String>,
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
        #[serde(default, skip_serializing_if = "Option::is_none")]
        baseline: Option<String>,
        created: Datetime,
        updated: Datetime,
    }

    fn stored(status: Status) -> &'static str {
        match status {
            Status::Waiting => "open",
            other => other.name(),
        }
    }

    fn status_of(name: &str) -> Result<Status> {
        if name == "open" || name == "waiting" {
            return Ok(Status::Waiting);
        }
        Status::EVERY
            .into_iter()
            .find(|s| s.name() == name)
            .ok_or_else(|| {
                Error::Invalid(format!(
                    "review.md's header can't be read: no status {name}"
                ))
            })
    }

    fn task_of(name: &str) -> Result<TaskHandle> {
        TaskHandle::parse(name.strip_prefix('~').unwrap_or(name)).map_err(|_| {
            Error::Invalid(format!(
                "review.md's header can't be read: its task {name:?} is no task's key or ID"
            ))
        })
    }

    fn date(at: Instant, what: &str) -> Result<Datetime> {
        at.to_string()
            .parse()
            .map_err(|e| Error::failed(format!("the review's {what} ({at}): {e}")))
    }

    fn instant(date: &Datetime, what: &str) -> Result<Instant> {
        Instant::parse_rfc3339(&date.to_string()).ok_or_else(|| {
            Error::Invalid(format!(
                "review.md's header can't be read: its {what} ({date}) isn't a date"
            ))
        })
    }

    /// The file's text.
    ///
    /// # Errors
    /// The header can't be written as TOML.
    pub fn write(header: &ReviewHeader, summary: &str) -> Result<String> {
        let toml = toml::to_string(&Header {
            id: header.id.0.clone(),
            number: header.number,
            title: header.title.clone(),
            status: stored(header.status).to_string(),
            tasks: header.tasks.iter().map(ToString::to_string).collect(),
            author: header.author.as_ref().map(ToString::to_string),
            worker: header.worker().map(ToString::to_string),
            taken_from: header
                .worker
                .as_ref()
                .and_then(|t| t.from.as_ref())
                .map(ToString::to_string),
            taken_at: header
                .worker
                .as_ref()
                .map(|t| date(t.at, "take time"))
                .transpose()?,
            reviewers: header.reviewers.iter().map(ToString::to_string).collect(),
            baseline: header.baseline.as_ref().map(ToString::to_string),
            created: date(header.created, "creation time")?,
            updated: date(header.updated, "update time")?,
        })
        .map_err(|e| Error::failed(format!("the review's header: {e}")))?;
        let summary = summary.trim_end();
        Ok(if summary.is_empty() {
            format!("+++\n{toml}+++\n")
        } else {
            format!("+++\n{toml}+++\n\n{summary}\n")
        })
    }

    /// The header and the summary, from the file's text; the reference is `CR-<number>` (the store makes it
    /// `CR-<number>.<n>` when two reviews share the number).
    ///
    /// # Errors
    /// No header, or one that can't be read: the review can't be known without it.
    pub fn read(text: &str) -> Result<(ReviewHeader, String)> {
        let text = text.replace("\r\n", "\n");
        let rest = text.strip_prefix("+++\n").ok_or_else(|| {
            Error::Invalid("review.md doesn't start with its header (+++)".into())
        })?;
        let end = rest
            .find("\n+++\n")
            .map(|at| (at + 1, at + 5))
            .or_else(|| {
                rest.strip_suffix("\n+++")
                    .map(|head| (head.len() + 1, rest.len()))
            })
            .ok_or_else(|| Error::Invalid("review.md's header has no closing +++".into()))?;
        let header: Header = toml::from_str(&rest[..end.0])
            .map_err(|e| Error::Invalid(format!("review.md's header can't be read: {e}")))?;
        let after = &rest[end.1..];
        let summary = after
            .strip_prefix('\n')
            .unwrap_or(after)
            .trim_end()
            .to_string();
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
        Ok((
            ReviewHeader {
                id: ReviewId(header.id),
                reference: ReviewRef::numbered(header.number),
                number: header.number,
                title: header.title,
                status: status_of(&header.status)?,
                tasks: header
                    .tasks
                    .iter()
                    .map(|t| task_of(t))
                    .collect::<Result<_>>()?,
                author: header.author.map(Actor::from),
                worker,
                reviewers: header.reviewers.into_iter().map(Actor::from).collect(),
                baseline: header
                    .baseline
                    .map(|b| {
                        ObjectId::parse(&b).map_err(|_| {
                            Error::Invalid(format!(
                                "review.md's header can't be read: its baseline {b:?} isn't a commit's full ID"
                            ))
                        })
                    })
                    .transpose()?,
                created: instant(&header.created, "creation time")?,
                updated,
            },
            summary,
        ))
    }
}

/// `comments.md`: a `##` heading per chain (what it is about, the round, its ID), the quote, then its comments as a
/// nested list: a top-level comment starts with its resolved box (`[ ]`, `[x]`), a reply has none; then the author,
/// the time and the ID in bold and `·`s, and the text indented under it.
pub mod comments_md {
    use atm_common::{Instant, ObjectId, ProjectPath};

    use crate::model::{Actor, Anchor, BlameOrigin, Chain, ChainId, Comment, CommentId, Side};

    /// A line atm couldn't read, kept where it was: after the chain it followed (or at the top).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct UnreadableLine {
        /// The chain it came after, none at the top of the file.
        pub after: Option<ChainId>,
        /// Its line number in the file read (1-based).
        pub line: usize,
        /// The line, as it was.
        pub text: String,
    }

    /// A review's `comments.md`: its chains, and what couldn't be read.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct CommentsFile {
        /// The chains, in the file's order.
        pub chains: Vec<Chain>,
        /// The lines atm couldn't read, kept.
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
    const POKE: &str = "[poke] ";
    const OLD_SIDE: &str = "old side";
    const LIVE: &str = "live";

    fn heading(chain: &Chain) -> String {
        let anchor = &chain.anchor;
        let what = match &anchor.path {
            None => THE_REVIEW.to_string(),
            Some(path) => match anchor.lines {
                Some((first, last)) if first == last => format!("{path}:{first}"),
                Some((first, last)) => format!("{path}:{first}-{last}"),
                None => path.clone(),
            },
        };
        let side = if anchor.side == Side::Old {
            format!("{SEP}{OLD_SIDE}")
        } else {
            String::new()
        };
        let made_in = match anchor.round {
            Some(round) => format!("round {round}"),
            None => LIVE.to_string(),
        };
        format!("## {what}{SEP}{made_in}{side}{SEP}{}", chain.id.0)
    }

    const ESCAPE: char = '\\';

    fn comment_shaped(line: &str) -> bool {
        comment_line(line.trim_start_matches(' ').trim_start_matches(ESCAPE)).is_some()
    }

    fn escape_body_line(line: &str) -> String {
        if !comment_shaped(line) {
            return line.to_string();
        }
        let rest = line.trim_start_matches(' ');
        format!("{}{ESCAPE}{rest}", &line[..line.len() - rest.len()])
    }

    fn unescape_body_line(line: &str) -> String {
        let rest = line.trim_start_matches(' ');
        match rest.strip_prefix(ESCAPE) {
            Some(unmarked) if comment_shaped(rest) => {
                format!("{}{unmarked}", &line[..line.len() - rest.len()])
            }
            _ => line.to_string(),
        }
    }

    fn write_comment(out: &mut Vec<String>, comment: &Comment, depth: usize) {
        let indent = "  ".repeat(depth);
        let resolved = match comment.resolved {
            Some(true) => "[x] ",
            Some(false) => "[ ] ",
            None if comment.poke => POKE,
            None => "",
        };
        out.push(format!(
            "{indent}- {resolved}**{}**{SEP}{}{SEP}{}",
            comment.author, comment.at, comment.id.0
        ));
        for line in comment.body.trim_end().lines() {
            out.push(if line.is_empty() {
                String::new()
            } else {
                format!("{indent}  {}", escape_body_line(line))
            });
        }
        for reply in &comment.replies {
            write_comment(out, reply, depth + 1);
        }
    }

    /// The file's text.
    #[must_use]
    pub fn write(file: &CommentsFile) -> String {
        fn unread_after(file: &CommentsFile, after: Option<&ChainId>) -> Vec<String> {
            file.unread
                .iter()
                .filter(|u| u.after.as_ref() == after)
                .map(|u| u.text.clone())
                .collect()
        }
        let mut out: Vec<String> = unread_after(file, None);
        for chain in &file.chains {
            if !out.is_empty() {
                out.push(String::new());
            }
            out.push(heading(chain));
            if let Some(origin) = &chain.anchor.origin {
                out.push(origin_line(origin));
            }
            if let Some(quote) = &chain.anchor.quote {
                for line in quote.lines() {
                    out.push(if line.is_empty() {
                        ">".into()
                    } else {
                        format!("> {line}")
                    });
                }
                out.push(String::new());
            }
            for comment in &chain.comments {
                write_comment(&mut out, comment, 0);
            }
            out.extend(unread_after(file, Some(&chain.id)));
        }
        if out.is_empty() {
            return String::new();
        }
        out.join("\n") + "\n"
    }

    const ORIGIN_START: &str = "<!-- origin ";
    const ORIGIN_END: &str = " -->";

    fn origin_line(origin: &BlameOrigin) -> String {
        format!(
            "{ORIGIN_START}{} {}:{}{ORIGIN_END}",
            origin.commit, origin.path, origin.line
        )
    }

    fn read_origin(line: &str) -> Option<BlameOrigin> {
        let inner = line.strip_prefix(ORIGIN_START)?.strip_suffix(ORIGIN_END)?;
        let (commit, rest) = inner.split_once(' ')?;
        let (path, number) = rest.rsplit_once(':')?;
        Some(BlameOrigin {
            commit: ObjectId::parse(commit).ok()?,
            path: ProjectPath::parse(path).ok()?,
            line: number.parse().ok()?,
        })
    }

    fn read_heading(line: &str) -> Option<(Anchor, ChainId)> {
        let mut parts: Vec<&str> = line.strip_prefix("## ")?.split(SEP).collect();
        let id = parts.pop()?;
        if !id.starts_with('t') || id[1..].parse::<u32>().is_err() {
            return None;
        }
        let side = if parts.last() == Some(&OLD_SIDE) {
            parts.pop();
            Side::Old
        } else {
            Side::New
        };
        let round = match parts.pop()? {
            LIVE => None,
            made_in => Some(made_in.strip_prefix("round ")?.parse::<u32>().ok()?),
        };
        let what = parts.join(SEP);
        let (path, lines) = if what == THE_REVIEW {
            (None, None)
        } else {
            let lines = what.rsplit_once(':').and_then(|(path, range)| {
                let (first, last) = range.split_once('-').unwrap_or((range, range));
                Some((
                    path.to_string(),
                    (first.parse::<u32>().ok()?, last.parse::<u32>().ok()?),
                ))
            });
            if lines
                .as_ref()
                .is_some_and(|(_, (first, last))| *first == 0 || last < first)
            {
                return None;
            }
            match lines {
                Some((path, lines)) => (Some(path), Some(lines)),
                None => (Some(what), None),
            }
        };
        if path.as_deref().is_some_and(str::is_empty) {
            return None;
        }
        Some((
            Anchor {
                round,
                path,
                side,
                lines,
                quote: None,
                origin: None,
            },
            ChainId(id.to_string()),
        ))
    }

    struct CommentLine<'a> {
        depth: usize,
        resolved: Option<bool>,
        poke: bool,
        author: &'a str,
        at: &'a str,
        id: &'a str,
    }

    fn read_item(line: &str) -> Option<(usize, Comment)> {
        let item = comment_line(line)?;
        Some((
            item.depth,
            Comment {
                id: CommentId(item.id.to_string()),
                author: Actor::from(item.author),
                at: Instant::parse(item.at)?,
                body: String::new(),
                resolved: item.resolved,
                poke: item.poke,
                replies: Vec::new(),
            },
        ))
    }

    fn comment_line(line: &str) -> Option<CommentLine<'_>> {
        let spaces = line.len() - line.trim_start_matches(' ').len();
        if !spaces.is_multiple_of(2) {
            return None;
        }
        let rest = line[spaces..].strip_prefix("- ")?;
        let (resolved, poke, rest) = if let Some(rest) = rest.strip_prefix("[ ] ") {
            (Some(false), false, rest)
        } else if let Some(rest) = rest.strip_prefix("[x] ") {
            (Some(true), false, rest)
        } else if let Some(rest) = rest.strip_prefix(POKE) {
            (None, true, rest)
        } else {
            (None, false, rest)
        };
        let (author, rest) = rest.strip_prefix("**")?.split_once(&format!("**{SEP}"))?;
        let (at, id) = rest.rsplit_once(SEP)?;
        if author.is_empty()
            || at.is_empty()
            || !id.starts_with('c')
            || id[1..].parse::<u32>().is_err()
        {
            return None;
        }
        Some(CommentLine {
            depth: spaces / 2,
            resolved,
            poke,
            author,
            at,
            id,
        })
    }

    fn nest(
        items: &mut std::iter::Peekable<std::vec::IntoIter<(usize, Comment)>>,
        depth: usize,
    ) -> Vec<Comment> {
        let mut out = Vec::new();
        while let Some((d, _)) = items.peek() {
            if *d != depth {
                break;
            }
            let (_, mut comment) = items.next().expect("peeked");
            comment.replies = nest(items, depth + 1);
            out.push(comment);
        }
        out
    }

    struct PartialChain {
        anchor: Anchor,
        id: ChainId,
        quote: Vec<String>,
        items: Vec<(usize, Comment)>,
    }

    impl PartialChain {
        fn finish(mut self) -> Chain {
            for (_, comment) in &mut self.items {
                comment.body = comment.body.trim_end().to_string();
            }
            if !self.quote.is_empty() {
                self.anchor.quote = Some(self.quote.join("\n"));
            }
            Chain {
                id: self.id,
                anchor: self.anchor,
                comments: nest(&mut self.items.into_iter().peekable(), 0),
            }
        }
    }

    /// The chains in a file's text, and the lines atm couldn't read (kept, with where they were).
    #[must_use]
    pub fn read(text: &str) -> CommentsFile {
        let text = text.replace("\r\n", "\n");
        let mut file = CommentsFile::default();
        let mut current: Option<PartialChain> = None;
        let mut last_chain: Option<ChainId> = None;
        for (number, line) in text.lines().enumerate().map(|(i, l)| (i + 1, l)) {
            let unread = |file: &mut CommentsFile, after: Option<ChainId>| {
                file.unread.push(UnreadableLine {
                    after,
                    line: number,
                    text: line.to_string(),
                });
            };
            if line.starts_with("## ") {
                if let Some(done) = current.take() {
                    file.chains.push(done.finish());
                }
                match read_heading(line) {
                    Some((anchor, id)) => {
                        last_chain = Some(id.clone());
                        current = Some(PartialChain {
                            anchor,
                            id,
                            quote: Vec::new(),
                            items: Vec::new(),
                        });
                    }
                    None => unread(&mut file, last_chain.clone()),
                }
                continue;
            }
            let Some(chain) = current.as_mut() else {
                if !line.is_empty() {
                    unread(&mut file, last_chain.clone());
                }
                continue;
            };
            if chain.items.is_empty()
                && chain.quote.is_empty()
                && chain.anchor.origin.is_none()
                && let Some(origin) = read_origin(line)
            {
                chain.anchor.origin = Some(origin);
                continue;
            }
            if chain.items.is_empty() && (line == ">" || line.starts_with("> ")) {
                chain
                    .quote
                    .push(line.strip_prefix("> ").unwrap_or("").to_string());
                continue;
            }
            let previous_depth = chain.items.last().map(|(d, _)| *d);
            if comment_line(line).is_some() && read_item(line).is_none() {
                unread(&mut file, Some(chain.id.clone()));
                continue;
            }
            if let Some((depth, comment)) = read_item(line) {
                let fits = match previous_depth {
                    None => depth == 0,
                    Some(previous) => depth <= previous + 1,
                };
                let top_level = comment.resolved.is_some() || comment.poke;
                if fits && (depth == 0) == top_level {
                    chain.items.push((depth, comment));
                    continue;
                }
            }
            if let Some((depth, comment)) = chain.items.last_mut() {
                let indent = "  ".repeat(*depth + 1);
                if line.is_empty() {
                    comment.body.push('\n');
                    continue;
                }
                if let Some(body) = line.strip_prefix(&indent) {
                    comment.body.push_str(&unescape_body_line(body));
                    comment.body.push('\n');
                    continue;
                }
            } else if line.is_empty() {
                continue;
            }
            unread(&mut file, Some(chain.id.clone()));
        }
        if let Some(done) = current.take() {
            file.chains.push(done.finish());
        }
        file
    }
}

#[cfg(test)]
mod tests;
