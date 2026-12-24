use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

use atm_common::{BranchName, Instant, ObjectId};
use atm_review::ReviewStore;
use atm_review::code_review::ReviewModel;
use atm_vcs::{Rev, Vcs};

use super::{Arc, Duration, HashSet, Project, ReviewEvent};

pub(super) const FETCH_EVERY: Duration = Duration::from_secs(300);

pub(super) struct SharedBranch {
    vcs: Vcs,
    branch: BranchName,
    fetched_at: Option<Instant>,
    fetching: Arc<AtomicBool>,
    read_tip: Option<ObjectId>,
    told: HashSet<String>,
}

impl SharedBranch {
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

    pub(super) fn tells(&mut self, event: &ReviewEvent) -> bool {
        match event {
            ReviewEvent::Decision(d) => self.told.insert(format!("{} {}", d.review, d.at)),
            _ => true,
        }
    }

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

    pub(super) fn changed(
        &mut self,
        store: &dyn ReviewStore,
        open: &[ReviewModel],
    ) -> Vec<ReviewModel> {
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
            .filter(|r| !r.data().status.ended())
            .filter_map(|r| store.as_committed(&self.vcs, r, &base, &tip))
            .collect()
    }
}

pub(super) fn fetch_due(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|at| {
        now.duration_since(at)
            .is_none_or(|gone| gone >= FETCH_EVERY)
    })
}
