//! A watch looking upstream (ATM-1159, docs/review-ownership-design.md §2.5): in a shared project the shared branch
//! is the only way between clones, so a running watch fetches it every five minutes, in the background, and reads the
//! open reviews' files as the fetched branch has them. A decision or comment pushed from another clone reaches this
//! one's watch before anyone pulls; nothing is merged, and the working files stay as they are.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

use atm_common::{BranchName, Instant, ObjectId, TASK_DIR};
use atm_review::files::{comments_md, review_md};
use atm_review::folder::{COMMENTS_FILE, REVIEW_FILE, REVIEWS_DIR, folder_name_of};
use atm_vcs::{Rev, Vcs};

use super::{Arc, Duration, HashSet, Project, Review, ReviewEvent, ReviewHeader};

/// How often a watch fetches the shared branch.
pub(super) const FETCH_EVERY: Duration = Duration::from_secs(300);

/// The shared branch a watch looks at, and how far it has looked.
pub(super) struct SharedBranch {
    vcs: Vcs,
    branch: BranchName,
    /// When its last fetch started; none before the first
    fetched_at: Option<Instant>,
    /// Set while a fetch runs in the background, so no second one starts beside it
    fetching: Arc<AtomicBool>,
    /// The fetched tip last read; none before the first look
    read_tip: Option<ObjectId>,
    /// The decisions told from it, by review and time: this clone's own look sets a review's status back until it is
    /// pulled, so one would be told again at the next tip
    told: HashSet<String>,
}

impl SharedBranch {
    /// The branch checked out, when the project's workflow shares it (`meta.workflow.shared`) and it is in git; none
    /// otherwise, when a watch looks only at this clone.
    pub(super) fn of(project: &Project) -> Option<Self> {
        let workflow = crate::settings::get_workflow(project).ok().flatten()?;
        if workflow.shared() != Some(true) {
            return None;
        }
        Some(Self::on(
            project.vcs().filter(|v| v.in_repository())?,
            project.store().branch()?,
        ))
    }

    /// `branch` of `vcs`'s origin, not fetched yet.
    pub(super) fn on(vcs: Vcs, branch: BranchName) -> Self {
        Self {
            vcs,
            branch,
            fetched_at: None,
            fetching: Arc::new(AtomicBool::new(false)),
            read_tip: None,
            told: HashSet::new(),
        }
    }

    /// Whether `event`, heard from it, is told: a decision once per watch, anything else each time it is heard.
    pub(super) fn tells(&mut self, event: &ReviewEvent) -> bool {
        match event {
            ReviewEvent::Decision(d) => self.told.insert(format!("{} {}", d.review, d.at)),
            _ => true,
        }
    }

    /// A fetch started in the background when one is due (the first at once, then every [`FETCH_EVERY`]) and none is
    /// running: no command waits on the network. `done` is told when it ends, whatever came of it: a failed fetch is
    /// only tried again at the next.
    pub(super) fn fetch_when_due(&mut self, now: Instant, done: &Sender<()>) {
        if !fetch_due(self.fetched_at, now) || self.fetching.swap(true, Ordering::SeqCst) {
            return;
        }
        self.fetched_at = Some(now);
        let (vcs, branch, fetching, done) = (
            self.vcs.clone(),
            self.branch.clone(),
            Arc::clone(&self.fetching),
            done.clone(),
        );
        std::thread::spawn(move || {
            let _ = vcs.fetch_branch(&branch);
            fetching.store(false, Ordering::SeqCst);
            let _ = done.send(());
        });
    }

    /// The reviews of `open` (this clone's, not ended) whose files the fetched branch changed since this clone last
    /// merged it, each as the branch has it (its rounds this clone's): none when the fetched tip is the one read last,
    /// when there is none, or when this clone has it all.
    pub(super) fn changed(&mut self, open: &[Review]) -> Vec<Review> {
        let Some(tip) = self.vcs.resolve(&Rev::remote_branch(&self.branch)) else {
            return Vec::new();
        };
        if self.read_tip.as_ref() == Some(&tip) {
            return Vec::new();
        }
        self.read_tip = Some(tip.clone());
        let Some(base) = self.vcs.merge_base(&Rev::head(), &Rev::of(&tip)) else {
            return Vec::new();
        };
        if base == tip {
            return Vec::new();
        }
        open.iter()
            .filter(|r| !r.header.status.ended())
            .filter_map(|r| self.as_on(r, &base, &tip))
            .collect()
    }

    /// `review` as the commit `tip` has it, when its files there differ from `base`'s.
    fn as_on(&self, review: &Review, base: &ObjectId, tip: &ObjectId) -> Option<Review> {
        let header_file = path_of(&review.header, REVIEW_FILE);
        let comments_file = path_of(&review.header, COMMENTS_FILE);
        let blob =
            |at: &ObjectId, path: &str| self.vcs.blob_in(&Rev::of(at), path).map(|(_, id)| id);
        let moved = [&header_file, &comments_file]
            .into_iter()
            .any(|path| blob(tip, path) != blob(base, path));
        if !moved {
            return None;
        }
        let text = |path: &str| {
            let bytes = self.vcs.blob_bytes(&Rev::of(&blob(tip, path)?)).ok()?;
            Some(String::from_utf8_lossy(&bytes).into_owned())
        };
        let (header, summary) = review_md::read(&text(&header_file)?).ok()?;
        let comments = comments_md::read(&text(&comments_file).unwrap_or_default());
        Some(Review {
            header,
            summary,
            chains: comments.chains,
            rounds: review.rounds.clone(),
        })
    }
}

/// Whether a fetch is due at `now`, the last having started at `last`: the first at once, then once
/// [`FETCH_EVERY`] has gone by (or the clock went back).
pub(super) fn fetch_due(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|at| {
        now.duration_since(at)
            .is_none_or(|gone| gone >= FETCH_EVERY)
    })
}

/// The file `name` of the folder of the review `header` is of, from the repository's root.
fn path_of(header: &ReviewHeader, name: &str) -> String {
    format!("{TASK_DIR}/{REVIEWS_DIR}/{}/{name}", folder_name_of(header))
}
