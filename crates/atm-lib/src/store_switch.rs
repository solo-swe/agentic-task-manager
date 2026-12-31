use std::sync::Arc;

use atm_common::project_config::{
    DataLocation, ProjectStores, REVIEWS_KEY, ReviewStoreKey, TaskStoreKey,
};
use atm_common::sync_status::SyncUrgency;
use atm_common::{CommitSha, ConfigValues, ObjectId, ProjectConfig, ProjectPath, Result, TASK_DIR};
use atm_db::{LocalRecord, StoreNeed};
use atm_review::ReviewStore as _;
use atm_review::open::DEFAULT_REVIEW_STORE;
use atm_vcs::{Rev, Vcs, VersionControl};

use crate::convert::{carry_reviews, carry_tasks, everything, refuse_unreadable};
use crate::project::{Project, ProjectRuntime};

/// The stores `config` names: its `store` and `reviews`, each's default when it names none, known to this atm or not.
#[must_use]
pub fn named_stores(config: &ProjectConfig) -> ProjectStores {
    ProjectStores {
        store: TaskStoreKey::new(crate::stores::store_key(config)),
        reviews: ReviewStoreKey::new(config.get(REVIEWS_KEY).unwrap_or(DEFAULT_REVIEW_STORE)),
    }
}

/// Which of a project's two stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum StorePart {
    Tasks,
    Reviews,
}

/// Where a clone saw a store switch it can't follow: its branch's upstream, not pulled yet, or its checked-out
/// configuration, pulled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchOrigin {
    Upstream,
    CheckedOut,
}

/// What a store switch this clone can't follow yet says, to people and agents alike.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(transparent)]
pub struct SwitchLine(String);

impl SwitchLine {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A store switch this clone can't follow yet (ADR-022 §9): the stores the project moved to, the one of them that
/// isn't ready, where the clone saw it, and what it needs. The clone stays on its stores and keeps working
/// meanwhile. Served as what it needs and what it says, never as the stores' keys, which come from a config file
/// atm didn't write.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, specta::Type)]
pub struct StoreSwitch {
    #[serde(skip)]
    pub to: ProjectStores,
    #[serde(skip)]
    pub part: StorePart,
    #[serde(skip)]
    pub origin: SwitchOrigin,
    pub needs: StoreNeed,
    pub line: SwitchLine,
}

fn need_of(runtime: &dyn ProjectRuntime, to: &ProjectStores) -> Option<(StorePart, StoreNeed)> {
    let tasks = runtime.stores().need(to.store.as_str());
    let reviews = (!atm_review::open::review_store_keys().contains(&to.reviews.as_str()))
        .then_some(StoreNeed::Atm);
    match (tasks, reviews) {
        (Some(StoreNeed::UserStep(_)) | None, Some(reviews)) => Some((StorePart::Reviews, reviews)),
        (Some(tasks), _) => Some((StorePart::Tasks, tasks)),
        (None, None) => None,
    }
}

impl StoreSwitch {
    /// The switch to `to` seen at `origin`, when one of its stores isn't ready in `runtime`: the task store's need
    /// first, unless it is only the user's step and the review store needs another atm. None when both are ready.
    #[must_use]
    pub fn of(
        runtime: &dyn ProjectRuntime,
        to: &ProjectStores,
        origin: SwitchOrigin,
    ) -> Option<Self> {
        let (part, needs) = need_of(runtime, to)?;
        let line = said(to, part, origin, &needs);
        Some(Self {
            to: to.clone(),
            part,
            origin,
            needs,
            line,
        })
    }

    /// What it says: where the project moved, and what to do to follow it.
    #[must_use]
    pub fn line(&self) -> &str {
        self.line.as_str()
    }
}

fn said(
    to: &ProjectStores,
    part: StorePart,
    origin: SwitchOrigin,
    needs: &StoreNeed,
) -> SwitchLine {
    let store = match part {
        StorePart::Tasks => to.store.plain(),
        StorePart::Reviews => to.reviews.plain(),
    };
    let moved = store.map_or_else(
        || "moved to a store this atm doesn't know".to_owned(),
        |store| format!("moved to {store}"),
    );
    let todo = match needs {
        StoreNeed::Atm => "update atm".to_owned(),
        StoreNeed::UserStep(step) => step.as_str().to_owned(),
    };
    let before = match origin {
        SwitchOrigin::Upstream => ", before you pull",
        SwitchOrigin::CheckedOut => "",
    };
    SwitchLine(format!("this project {moved}: {todo} to follow it{before}"))
}

fn has_store(runtime: &dyn ProjectRuntime, stores: &ProjectStores) -> bool {
    need_of(runtime, stores).is_none()
}

/// What a project opens on (ADR-022 §8), from where the clone's record says its data is and the stores its
/// checked-out configuration names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpeningStep {
    /// The stores the configuration names: the data is there, or has never left git.
    Named,
    /// The stores the configuration names, and the record's commit is set to `HEAD`'s, which names them too: the
    /// record had none, or a rewrite (an amend, a rebase, a squash merge) left its commit out of the history.
    Restamp(CommitSha),
    /// The record's stores: the configuration is older than the clone's move there (an older branch checked out, a
    /// followed switch not pulled yet), the record says no commit to tell, or names stores this atm hasn't.
    Recorded(ProjectStores),
    /// The configuration is newer: the clone follows it, its data carried from the record's stores into its.
    Follow(ProjectStores),
}

/// [`OpeningStep`]'s rule: `newer` says whether a commit is in the checked-out history, whose tip is `head`.
#[must_use]
pub fn opening_step(
    recorded: Option<&DataLocation>,
    named: &ProjectStores,
    newer: &dyn Fn(&CommitSha) -> bool,
    head: Option<&CommitSha>,
    available: bool,
) -> OpeningStep {
    let Some(recorded) = recorded else {
        return OpeningStep::Named;
    };
    let in_history = recorded.since.as_ref().is_some_and(newer);
    if recorded.stores == *named {
        return match head {
            Some(head) if !in_history => OpeningStep::Restamp(head.clone()),
            _ => OpeningStep::Named,
        };
    }
    if !available || !in_history {
        return OpeningStep::Recorded(recorded.stores.clone());
    }
    OpeningStep::Follow(recorded.stores.clone())
}

fn head_of(vcs: Option<&dyn VersionControl>) -> Option<CommitSha> {
    vcs.and_then(VersionControl::head)
        .and_then(|head| sha_of(&head))
}

fn sha_of(id: &ObjectId) -> Option<CommitSha> {
    CommitSha::parse(id.as_str()).ok()
}

fn has_commit(vcs: Option<&dyn VersionControl>, since: &CommitSha) -> bool {
    let Some(vcs) = vcs else {
        return true;
    };
    Rev::new(since.as_str())
        .is_ok_and(|since| vcs.is_ancestor(&since, &Rev::head()).unwrap_or(false))
}

/// The configuration a project opens with (ADR-022 §8): `config`, as checked out, on the stores [`opening_step`]
/// says, and the switch it names that this clone can't follow yet (§9), when it is newer than the clone's move to its
/// stores. Following a newer configuration carries the clone's data into its stores by the merge rule, decided again
/// under the record's lock, the record changed last.
///
/// # Errors
/// A store that can't be opened; the record's lock; what the carrying refuses.
pub fn follow_checked_out(
    config: ProjectConfig,
    runtime: &dyn ProjectRuntime,
    local: &dyn LocalRecord,
    vcs: Option<&Vcs>,
) -> Result<(ProjectConfig, Option<StoreSwitch>)> {
    let history = vcs.map(|vcs| &**vcs);
    let named = named_stores(&config);
    let unready = StoreSwitch::of(runtime, &named, SwitchOrigin::CheckedOut);
    let checked_out = head_of(history);
    let newer = |since: &CommitSha| has_commit(history, since);
    let step = |recorded: Option<&DataLocation>| {
        opening_step(
            recorded,
            &named,
            &newer,
            checked_out.as_ref(),
            unready.is_none(),
        )
    };
    let record = local.read();
    let unlocked = step(record.data());
    if let OpeningStep::Named | OpeningStep::Recorded(_) = unlocked {
        let moved_since = record
            .data()
            .is_some_and(|at| at.stores != named && at.since.as_ref().is_some_and(newer));
        let waiting = unready.filter(|_| moved_since);
        return Ok((opened_on(unlocked, config), waiting));
    }
    drop(record);
    let mut held = local.hold()?;
    let moved_at = commit_of(held.record.data());
    match step(held.record.data()) {
        OpeningStep::Restamp(since) => {
            held.record.set_data(DataLocation {
                stores: named,
                since: Some(since),
            });
            local.write(held)?;
            Ok((config, None))
        }
        OpeningStep::Follow(from) => {
            let base = vcs.zip(moved_at.as_ref());
            carry_data(&config, runtime, (&from, &named), base)?;
            held.record.set_data(DataLocation {
                stores: named,
                since: checked_out,
            });
            local.write(held)?;
            Ok((config, None))
        }
        decided => Ok((opened_on(decided, config), None)),
    }
}

fn commit_of(recorded: Option<&DataLocation>) -> Option<ObjectId> {
    recorded
        .and_then(|at| at.since.as_ref())
        .and_then(|since| ObjectId::parse(since.as_str()).ok())
}

/// The commit the clone's record says its data was last moved at, the ancestor of both copies a conversion merges.
#[must_use]
pub fn recorded_commit(local: &dyn LocalRecord) -> Option<ObjectId> {
    commit_of(local.read().data())
}

fn opened_on(step: OpeningStep, config: ProjectConfig) -> ProjectConfig {
    match step {
        OpeningStep::Recorded(stores) => stores.applied_to(&config),
        OpeningStep::Named | OpeningStep::Restamp(_) | OpeningStep::Follow(_) => config,
    }
}

fn record_upstream_switch(project: &Project, stores: Option<ProjectStores>) -> Result<()> {
    let local = project.local_record();
    let record = local.read();
    let unplaced = stores.is_some() && record.data().is_none();
    if record.upstream_switch() == stores.as_ref() && !unplaced {
        return Ok(());
    }
    drop(record);
    let mut held = local.hold()?;
    if stores.is_some() && held.record.data().is_none() {
        held.record.set_data(DataLocation {
            stores: named_stores(project.config()),
            since: head_of(project.vcs().as_deref()),
        });
    }
    held.record.set_upstream_switch(stores);
    local.write(held)
}

fn record(local: &dyn LocalRecord, at: DataLocation) -> Result<()> {
    let mut held = local.hold()?;
    held.record.set_data(at);
    local.write(held)
}

/// The clone's data is in `stores` now, as a conversion committed at `head` made it (`atm db convert`).
///
/// # Errors
/// The record's lock, or the record can't be written.
pub fn record_conversion(
    local: &dyn LocalRecord,
    stores: ProjectStores,
    head: Option<&ObjectId>,
) -> Result<()> {
    record(
        local,
        DataLocation {
            stores,
            since: head.and_then(sha_of),
        },
    )
}

/// `project`'s data, which just synced with its remote, recorded where it is, when the clone's record says nothing yet:
/// it is no longer all in git, so a switch the clone pulls later is followed from there.
///
/// # Errors
/// The record's lock, or the record can't be written.
pub fn record_first_sync(project: &Project) -> Result<()> {
    let local = project.local_record();
    if local.read().data().is_some() {
        return Ok(());
    }
    let vcs = project.vcs();
    record(
        local,
        DataLocation {
            stores: named_stores(project.config()),
            since: head_of(vcs.as_deref()),
        },
    )
}

fn carry_data(
    config: &ProjectConfig,
    runtime: &dyn ProjectRuntime,
    (from, to): (&ProjectStores, &ProjectStores),
    base: Option<(&Vcs, &ObjectId)>,
) -> Result<Vec<String>> {
    let (source, target) = (from.applied_to(config), to.applied_to(config));
    let stores = runtime.stores();
    let mut left = Vec::new();
    let open = |config: &ProjectConfig| {
        atm_review::open::open(config, Arc::clone(runtime.clock()), runtime.git().clone())
    };
    let source_reviews = if from.reviews == to.reviews {
        None
    } else {
        Some(open(&source)?)
    };
    if from.store != to.store {
        let source_store = stores.open_store(from.store.as_str(), &source, None)?;
        left.extend(source_store.data_files());
        if source_store.store().exists() {
            let record = everything(&source_store, &source)?;
            drop(source_store);
            let mut target_store = stores.open_store(to.store.as_str(), &target, None)?;
            carry_tasks(&record, (&mut target_store, &target), &mut |_| {})?;
        }
    }
    if let Some(source_reviews) = source_reviews {
        left.extend(source_reviews.data_files());
        let mut target_reviews = open(&target)?;
        let _offline_carries_what_it_holds = target_reviews.sync(SyncUrgency::Now);
        let ancestor = |review: &atm_review::code_review::ReviewModel| {
            base.and_then(|(vcs, at)| source_reviews.at_commit(vcs, review, at))
        };
        carry_reviews(&source_reviews, &mut target_reviews, &ancestor, &mut |_| {})?;
    }
    Ok(left)
}

/// Whether the clone, its data in `here`, follows the upstream's configuration naming `upstream` (ADR-022 §8): only a
/// switch the upstream made that `HEAD` hasn't (its configuration at the two's merge base, `base`, named other
/// stores), to stores the data isn't in already and this atm has. A switch only `HEAD` has is the clone's own newer
/// decision, waiting to be pushed.
#[must_use]
pub fn follows_upstream(
    here: &ProjectStores,
    upstream: &ProjectStores,
    base: Option<&ProjectStores>,
    available: bool,
) -> bool {
    available && upstream != here && base != Some(upstream)
}

/// What `atm sync` does first: when the upstream of the branch checked out switched stores ([`follows_upstream`]), the
/// clone follows it before the pull, without touching git's history: its data carried into those stores by the merge
/// rule, the files of the stores it left put back as `HEAD` has them so the pull goes in cleanly, its record naming
/// the new stores since the upstream's commit, decided again under the record's lock. The stores it followed into;
/// none when there was nothing to follow, or no upstream to read (offline, no branch, no origin).
///
/// # Errors
/// The record's lock; what the carrying refuses; git refusing to put the files back.
pub fn follow_upstream(project: &Project) -> Result<Option<ProjectStores>> {
    let (Some(vcs), Some(branch)) = (project.vcs(), project.here().branch) else {
        return Ok(None);
    };
    if vcs.fetch_branch(&branch).is_err() {
        return Ok(None);
    }
    let remote = Rev::remote_branch(&branch);
    let config_path = format!("{TASK_DIR}/{}", atm_db::open::CONFIG_FILE);
    let stores_at = |rev: &Rev| -> Result<ProjectStores> {
        let text = vcs.file_in(rev, &config_path).unwrap_or_default();
        Ok(named_stores(&ProjectConfig::of(ConfigValues::parse(
            &text,
        )?)))
    };
    let Some(upstream_commit) = vcs.resolve(&remote) else {
        return Ok(None);
    };
    let upstream = stores_at(&remote)?;
    let merge_base = vcs.merge_base(&Rev::head(), &remote);
    let base = match &merge_base {
        Some(base) => Some(stores_at(&Rev::new(base.as_str())?)?),
        None => None,
    };
    let runtime = project.runtime();
    let available = has_store(runtime, &upstream);
    let follows =
        |here: &ProjectStores| follows_upstream(here, &upstream, base.as_ref(), available);
    let switched = follows_upstream(
        &named_stores(project.config()),
        &upstream,
        base.as_ref(),
        true,
    );
    record_upstream_switch(project, (switched && !available).then(|| upstream.clone()))?;
    if !follows(&named_stores(project.config())) {
        return Ok(None);
    }
    let local = project.local_record();
    let mut held = local.hold()?;
    let here = held
        .record
        .data()
        .map_or_else(|| named_stores(project.config()), |at| at.stores.clone());
    if !follows(&here) {
        return Ok(None);
    }
    if here.reviews != upstream.reviews {
        let unreadable = project
            .review_store()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .unreadable()?;
        refuse_unreadable(&unreadable)?;
    }
    let ancestor = merge_base.as_ref().map(|base| (&vcs, base));
    let left = carry_data(project.config(), runtime, (&here, &upstream), ancestor)?;
    let paths: Vec<ProjectPath> = left
        .iter()
        .filter_map(|path| ProjectPath::parse(path).ok())
        .collect();
    vcs.put_back_as_head(&paths)?;
    held.record.set_data(DataLocation {
        stores: upstream.clone(),
        since: sha_of(&upstream_commit),
    });
    local.write(held)?;
    Ok(Some(upstream))
}

#[cfg(test)]
mod tests;
