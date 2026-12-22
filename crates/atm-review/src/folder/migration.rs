//! The folder store's migration (CR-520 c15): every review folder an older atm wrote, converted once into ADR-018's
//! model ([`super::convert`]) and written back in [`super::format`], by `atm db migrate`. A folder written in this
//! format already is left as it is, so running it again changes nothing; one that can't be converted is left as it was
//! and said why, the others converted all the same.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use atm_common::home::write_text_atomic;
use atm_common::review::{CommentId, Patch, Review, Round};
use atm_common::{Actor, Error, PathText, ProjectPath, Result};
use atm_vcs::{Rev, VersionControl};

use super::convert::{self, LegacyReview};
use super::format::{self, ReviewRecord};
use super::{COMMENTS_FILE, FileStore, REVIEW_FILE, ROUNDS_DIR, io, is_symlink, read_file};
use crate::code_review::Resolution;
use crate::files::{comments_md, review_md};
use crate::store::ReviewConversion;

/// The `[x]` top-level comments of an older atm's `comments.md`, by the line each is on (0-based): the line whose blame
/// says who checked the box.
fn checked_boxes(text: &str) -> Vec<(usize, CommentId)> {
    text.lines()
        .enumerate()
        .filter_map(|(at, line)| {
            let rest = line.strip_prefix("- [x] **")?;
            let (_, id) = rest.rsplit_once(" · ")?;
            let numbered = id
                .strip_prefix('c')
                .is_some_and(|n| n.parse::<u32>().is_ok());
            numbered.then(|| (at, CommentId(id.to_owned())))
        })
        .collect()
}

impl FileStore {
    /// Converts every review folder an older atm wrote into ADR-018's format, its lines blamed in `vcs`: what was done
    /// with each, in the folders' order. Folders in this format already are left out.
    ///
    /// # Errors
    /// The reviews' folder can't be listed.
    pub fn migrate_folders(&self, vcs: &dyn VersionControl) -> Result<Vec<ReviewConversion>> {
        let mut names = self.folder_names()?;
        names.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        let mut done = Vec::new();
        for (name, _) in names {
            let folder = self.reviews_dir.join(&name);
            let review_md = read_file(&folder.join(REVIEW_FILE)).ok().flatten();
            if review_md.as_deref().is_some_and(format::is_current) {
                continue;
            }
            done.push(match self.migrate_folder(&folder, vcs) {
                Ok(()) => ReviewConversion::Converted(name),
                Err(e) => ReviewConversion::Refused {
                    review: name,
                    reason: e.to_string(),
                },
            });
        }
        Ok(done)
    }

    /// One folder, under its lock: read as an older atm wrote it, converted, its files written in this format.
    fn migrate_folder(&self, folder: &Path, vcs: &dyn VersionControl) -> Result<()> {
        let _lock = atm_fs::lock::lock(folder, None)?;
        let review = Self::read_legacy(folder)?;
        let legacy = LegacyReview {
            diffs: Self::stored_diffs(folder)?,
            resolutions: self.resolutions(folder, vcs),
            fallback: Resolution {
                by: vcs
                    .user()
                    .map_or_else(|| Actor::named("atm"), |p| Actor::named(p.name())),
                at: review.header.updated,
            },
            review,
        };
        let record = ReviewRecord {
            id: legacy.review.header.id.clone(),
            number: legacy.review.header.number,
            review: convert::convert(&legacy, vcs)?,
            unread: Vec::new(),
        };
        let text = format::write(&record)?;
        // The rounds first, then the review: stopped between them, the folder still reads as an older atm's, and is
        // converted again from its untouched review.md and comments.md
        let rounds_dir = folder.join(ROUNDS_DIR);
        for round in &text.rounds {
            let diff_path = rounds_dir.join(format!("{}.diff", round.number));
            match &round.diff {
                Some(diff) => write_text_atomic(&diff_path, diff).map_err(io(&diff_path))?,
                None => match std::fs::remove_file(&diff_path) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                        return Err(io(&diff_path)(e));
                    }
                    _ => {}
                },
            }
            let json_path = rounds_dir.join(format!("{}.json", round.number));
            write_text_atomic(&json_path, &round.json).map_err(io(&json_path))?;
        }
        let comments_path = folder.join(COMMENTS_FILE);
        write_text_atomic(&comments_path, &text.comments_md).map_err(io(&comments_path))?;
        let review_path = folder.join(REVIEW_FILE);
        write_text_atomic(&review_path, &text.review_md).map_err(io(&review_path))
    }

    /// A folder as an older atm wrote it: its header, summary, comments and rounds, in the shapes it kept them in.
    fn read_legacy(folder: &Path) -> Result<Review> {
        if is_symlink(folder) {
            return Err(Error::Refused(format!(
                "{} is a symlink; atm reads reviews only from real folders",
                folder.shown()
            )));
        }
        let text = read_file(&folder.join(REVIEW_FILE))?
            .ok_or_else(|| Error::failed(format!("{} has no {REVIEW_FILE}", folder.shown())))?;
        let (header, summary) = review_md::read(&text)
            .map_err(|e| Error::failed(format!("{}: {e}", folder.join(REVIEW_FILE).shown())))?;
        let comments =
            comments_md::read(&read_file(&folder.join(COMMENTS_FILE))?.unwrap_or_default());
        let rounds_dir = folder.join(ROUNDS_DIR);
        if is_symlink(&rounds_dir) {
            return Err(Error::Refused(format!(
                "{} is a symlink",
                rounds_dir.shown()
            )));
        }
        let mut rounds: Vec<Round> = Vec::new();
        for entry in std::fs::read_dir(&rounds_dir)
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(number) = name
                .strip_suffix(".json")
                .and_then(|n| n.parse::<u32>().ok())
            {
                let text = read_file(&entry.path())?.unwrap_or_default();
                let round: Round = serde_json::from_str(&text)
                    .map_err(|e| Error::failed(format!("{}: {e}", entry.path().shown())))?;
                if round.number != number {
                    return Err(Error::failed(format!(
                        "{} says it is round {}",
                        entry.path().shown(),
                        round.number
                    )));
                }
                // Its commits reach git: full IDs only, never a name git could read as an option (ATM-659)
                round
                    .kind
                    .check()
                    .map_err(|e| Error::failed(format!("{}: {e}", entry.path().shown())))?;
                rounds.push(round);
            }
        }
        rounds.sort_by_key(|r| r.number);
        Ok(Review {
            header,
            summary,
            chains: comments.chains,
            rounds,
        })
    }

    /// The diffs an older atm stored beside its rounds (`rounds/N.diff`), by round number.
    fn stored_diffs(folder: &Path) -> Result<BTreeMap<u32, Patch>> {
        let rounds_dir = folder.join(ROUNDS_DIR);
        if is_symlink(&rounds_dir) {
            return Err(Error::Refused(format!(
                "{} is a symlink",
                rounds_dir.shown()
            )));
        }
        let mut diffs = BTreeMap::new();
        for entry in std::fs::read_dir(&rounds_dir)
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(number) = name.strip_suffix(".diff").and_then(|n| n.parse().ok())
                && let Some(text) = read_file(&entry.path())?
            {
                diffs.insert(number, Patch(text));
            }
        }
        Ok(diffs)
    }

    /// Who checked each `[x]` box of the folder's `comments.md`, and when: the author of the commit its line came from.
    /// A box checked and not committed yet, or a file the history can't blame, is left to the fallback.
    fn resolutions(
        &self,
        folder: &Path,
        vcs: &dyn VersionControl,
    ) -> HashMap<CommentId, Resolution> {
        let comments_path = folder.join(COMMENTS_FILE);
        let Some(text) = read_file(&comments_path).ok().flatten() else {
            return HashMap::new();
        };
        let relative = comments_path
            .strip_prefix(self.project_root())
            .ok()
            .and_then(|p| ProjectPath::parse(&p.to_string_lossy().replace('\\', "/")).ok());
        let origins = relative
            .and_then(|path| vcs.working_line_origins(&path).ok())
            .unwrap_or_default();
        checked_boxes(&text)
            .into_iter()
            .filter_map(|(at, comment)| {
                let origin = origins.get(at)?.as_ref()?;
                let author = vcs.author(&Rev::of(&origin.commit)).ok()?;
                Some((
                    comment,
                    Resolution {
                        by: Actor::named(author.person.name()),
                        at: author.at,
                    },
                ))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
