use std::sync::mpsc::Sender;

use atm_common::WakeUp;
use atm_db::subscription::{OnChange, Subscription, watch_tree_where};

use super::lease::ListeningHeartbeat;
use super::upstream::SharedBranch;
use super::{
    Actor, Arc, Duration, HashMap, HashSet, HeardComment, HeardDecision, HeardTakeover, Lease,
    Ownership, Path, PathBuf, Project, RECHECK, Receiver, Result, ReviewEvent, ReviewFilter,
    ReviewModel, ReviewStore, Status, about_my_work, channel, decided, decision_about_my_work,
    keyed_now, old_seen_key, reviews, save_cursor, seen_key, starting_point, take_key, watch_key,
    watches, work_of,
};
use atm_common::review_watch::WatchReader;

struct Sources {
    told: Receiver<()>,
    sent: Sender<()>,
    _reviews: Subscription,
    _tasks: Option<Subscription>,
    working_copy: Option<Subscription>,
}

pub(super) fn is_task_file(paths: &[PathBuf]) -> bool {
    paths
        .iter()
        .any(|p| p.file_name().is_some_and(|n| n == atm_common::TASKS_FILE))
}

impl Sources {
    fn notice(sent: &Sender<()>) -> OnChange {
        let sent = sent.clone();
        Arc::new(move || {
            let _ = sent.send(());
        })
    }

    fn of(store: &dyn ReviewStore, root: Option<&Path>) -> Result<Self> {
        let (sent, told) = channel();
        let reviews = store.subscribe(Self::notice(&sent))?;
        let tasks = root
            .map(|r| r.join(atm_common::TASK_DIR))
            .filter(|dir| dir.is_dir())
            .map(|dir| watch_tree_where(&[dir], Arc::new(is_task_file), Self::notice(&sent)))
            .transpose()?;
        Ok(Self {
            told,
            sent,
            _reviews: reviews,
            _tasks: tasks,
            working_copy: None,
        })
    }

    fn follow_working_copy(&mut self, project: &Project, store: &dyn ReviewStore) {
        let live = ReviewFilter {
            statuses: vec![Status::Live],
            task: None,
        };
        let any_live = store.list(&live).is_ok_and(|l| !l.is_empty());
        if !any_live {
            self.working_copy = None;
        } else if self.working_copy.is_none() {
            self.working_copy =
                reviews::subscribe_working_copy(project, Self::notice(&self.sent)).ok();
        }
    }
}

/// What a watch is asked for, beyond its time (ATM-624).
#[derive(Debug, Clone, Default)]
pub struct WatchOptions {
    /// Stop once something was told (what it caught up on counts).
    pub once: bool,
    /// Tell what came since this time, whatever the last watch told.
    pub since: Option<atm_common::Instant>,
}

/// The agent's one watch (§3.9): calls `emit` with each comment by a person (not the agent itself, nor another agent)
/// about the agent's work, and each decision on it, until `timeout`; `ready` once it is listening. It starts where the
/// agent's last watch on this project stopped (ATM-624), so what came meanwhile is told first; the first watch ever,
/// or one whose cursor can't be read, from now; `since`, from that time. With `once`, it stops after the first look
/// that told something. What it told, counted.
///
/// # Errors
/// The reviews can't be read or watched.
pub fn watch(
    project: &Project,
    me: &Actor,
    timeout: Duration,
    options: &WatchOptions,
    ready: &mut dyn FnMut(),
    emit: &mut dyn FnMut(ReviewEvent),
) -> Result<usize> {
    let root = project.root().map(Path::to_path_buf);
    let store = reviews::store(project)?;
    let key = watch_key(project, me);
    let kept = watches(project);
    let clock = project.clock();
    let (mut seen, mut statuses) = starting_point(
        &*store,
        kept,
        &key,
        WatchReader::Watch,
        options.since,
        clock.now(),
    )?;
    let mut sources = Sources::of(&*store, root.as_deref())?;
    let lease = Lease::take(kept, key.clone());
    let heartbeat = ListeningHeartbeat::start(project, me);
    ready();
    let mut left = timeout;
    let processes = project.processes();
    let started_by = processes.shell();
    let mut count = 0;
    let mut shared = SharedBranch::of(project);
    let mut first = true;
    loop {
        lease.renew();
        heartbeat.renew();
        if let Some(shared) = shared.as_mut() {
            shared.fetch_when_due(clock.now(), &sources.sent);
        }
        if !first {
            if left.is_zero() {
                return Ok(count);
            }
            let at_most = left.min(RECHECK);
            let woken = clock.wait(&sources.told, at_most);
            left = left.saturating_sub(match woken {
                WakeUp::Told { after } => after,
                WakeUp::TimeUp => at_most,
            });
            if processes.shell() != started_by {
                return Ok(count);
            }
            if woken == WakeUp::TimeUp {
                continue;
            }
        }
        first = false;
        while sources.told.try_recv().is_ok() {}
        let mut news = look(
            project,
            root.as_deref(),
            me,
            &store,
            None,
            &mut seen,
            &mut statuses,
        )?;
        if let Some(shared) = shared.as_mut() {
            news.extend(upstream_look(
                project,
                root.as_deref(),
                me,
                &store,
                shared,
                &mut seen,
                &mut statuses,
            )?);
        }
        sources.follow_working_copy(project, &store);
        let told_now = news.len();
        for heard in news {
            emit(heard);
        }
        count += told_now;
        let now = clock.now();
        save_cursor(
            kept,
            &key,
            WatchReader::Watch,
            &mut seen,
            &mut statuses,
            now,
        );
        if options.once && told_now > 0 {
            save_cursor(
                kept,
                &key,
                WatchReader::Inbox,
                &mut seen,
                &mut statuses,
                now,
            );
            return Ok(count);
        }
    }
}

pub(super) fn look(
    project: &Project,
    root: Option<&Path>,
    me: &Actor,
    store: &dyn ReviewStore,
    changed_since: Option<atm_common::Instant>,
    seen: &mut HashSet<String>,
    statuses: &mut HashMap<String, Status>,
) -> Result<Vec<ReviewEvent>> {
    let reading = atm_common::timings::phase("review look: read the reviews");
    let reviews: Vec<ReviewModel> = store
        .list(&ReviewFilter::default())?
        .into_iter()
        .filter(|r| changed_since.is_none_or(|since| r.data().updated >= since))
        .collect();
    drop(reading);
    Ok(judge(project, root, me, store, &reviews, seen, statuses))
}

fn judge(
    project: &Project,
    root: Option<&Path>,
    me: &Actor,
    store: &dyn ReviewStore,
    listed: &[ReviewModel],
    seen: &mut HashSet<String>,
    statuses: &mut HashMap<String, Status>,
) -> Vec<ReviewEvent> {
    if listed.is_empty() {
        return Vec::new();
    }
    let opening = atm_common::timings::phase("review look: open the project again");
    let fresh = root.and_then(|r| {
        project
            .runtime()
            .open_project(&atm_common::ProjectAddress::of_folder(r))
            .ok()
    });
    drop(opening);
    let now = fresh.as_ref().unwrap_or(project);
    let working = atm_common::timings::phase("review look: the agent's work");
    let work = work_of(now, me);
    drop(working);
    let _judging = atm_common::timings::phase("review look: judge the comments");
    let reviews: Vec<ReviewModel> = listed
        .iter()
        .map(|review| keyed_now(now, store, review))
        .collect();
    let mut news: Vec<(atm_common::Instant, u32, HeardComment)> = Vec::new();
    for review in &reviews {
        let identity = review.identity();
        for chain in review.chains() {
            for (comment, answered) in chain.published() {
                let key = seen_key(identity, comment);
                if seen.contains(&key) || seen.contains(&old_seen_key(identity, comment)) {
                    continue;
                }
                if comment.content.author == *me
                    || comment.content.author.is_agent()
                    || review.data().status.ended()
                {
                    seen.insert(key);
                    continue;
                }
                if let Ownership::About(task) = about_my_work(&work, me, review, chain, comment) {
                    seen.insert(key);
                    let ordinal = comment
                        .content
                        .id
                        .0
                        .get(1..)
                        .and_then(|n| n.parse().ok())
                        .unwrap_or(0);
                    news.push((
                        comment.at,
                        ordinal,
                        HeardComment::of(identity, chain, comment, answered, task.as_ref()),
                    ));
                }
            }
        }
    }
    news.sort_by_key(|(at, ordinal, _)| (*at, *ordinal));
    let mut told: Vec<ReviewEvent> = news
        .into_iter()
        .map(|(_, _, heard)| ReviewEvent::Comment(heard))
        .collect();
    for review in &reviews {
        let status = review.data().status;
        let id = review.identity().id.0.clone();
        if statuses.get(&id) == Some(&status) {
            continue;
        }
        if !decided(status) {
            statuses.insert(id, status);
            continue;
        }
        if let Ownership::About(task) = decision_about_my_work(&work, me, review) {
            statuses.insert(id, status);
            told.push(ReviewEvent::Decision(HeardDecision::of(
                review,
                task.as_ref(),
            )));
        }
    }
    for review in &reviews {
        let Some(take) = review
            .data()
            .worker
            .as_ref()
            .filter(|t| t.from.as_ref() == Some(me) && t.by != *me)
        else {
            continue;
        };
        if seen.insert(take_key(review.identity(), take)) {
            told.push(ReviewEvent::Takeover(HeardTakeover::of(review, take)));
        }
    }
    told
}

pub(super) fn upstream_look(
    project: &Project,
    root: Option<&Path>,
    me: &Actor,
    store: &dyn ReviewStore,
    shared: &mut SharedBranch,
    seen: &mut HashSet<String>,
    statuses: &mut HashMap<String, Status>,
) -> Result<Vec<ReviewEvent>> {
    let open: Vec<ReviewModel> = store
        .list(&ReviewFilter::default())?
        .into_iter()
        .filter(|r| !r.data().status.ended())
        .collect();
    let there = shared.changed(store, &open);
    Ok(judge(project, root, me, store, &there, seen, statuses)
        .into_iter()
        .filter_map(ReviewEvent::upstream)
        .filter(|event| shared.tells(event))
        .collect())
}
