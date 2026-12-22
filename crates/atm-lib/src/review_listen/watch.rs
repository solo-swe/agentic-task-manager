//! The agent's one watch (§3.9): each person's comment and decision about its work, as it comes.

use std::sync::mpsc::Sender;

use atm_common::WakeUp;
use atm_db::subscription::{OnChange, Subscription, watch_tree_where};

use super::upstream::SharedBranch;
use super::{
    Actor, Arc, Duration, HashMap, HashSet, HeardComment, HeardDecision, HeardTakeover, Lease,
    Ownership, Path, PathBuf, Project, RECHECK, Receiver, Result, Review, ReviewEvent,
    ReviewFilter, ReviewStore, Status, about_my_work, channel, decided, decision_about_my_work,
    keyed_now, old_seen_key, reviews, save_cursor, seen_key, starting_point, take_key, watch_key,
    watches, with_parents, work_of,
};
use atm_common::review_watch::WatchReader;
use atm_review::code_review::ReviewModel;

/// What a look reads, each watched for changes (ATM-727: a watch looks only when told, never on a timer; a look reads
/// every review, the tasks and git's working copy):
/// - the reviews, every comment and decision;
/// - the task file: a task the agent takes or finishes changes which comments are its work (ATM-663, R5);
/// - the working copy, while a live review is open: a file the agent edits makes a comment on it the agent's. Without
///   one, nothing there matters to a watch, and building in it (`target/`) would wake it for nothing.
struct Sources {
    told: Receiver<()>,
    sent: Sender<()>,
    _reviews: Subscription,
    _tasks: Option<Subscription>,
    working_copy: Option<Subscription>,
}

/// Whether a change to `paths` is to the task file: atm's lock files come and go beside it on every command.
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
        // The task file alone: atm's lock files come and go beside it on every command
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

    /// The working copy watched while a live review is open, not otherwise (a project outside git has none to watch).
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
    // Known to be running while it does (ATM-642): renewed on every wake, removed when it ends
    let lease = Lease::take(kept, key.clone());
    ready();
    let mut left = timeout;
    // The shell that ran it, while it runs (ATM-727): once it is gone, the watch is another process's (the
    // system's), and nothing reads what it prints
    let processes = project.processes();
    let started_by = processes.shell();
    let mut count = 0;
    // In a shared project, the shared branch too (ATM-1159): fetched in the background, its fetch waking the watch
    let mut shared = SharedBranch::of(project);
    // The first look is at once: what came while no watch ran
    let mut first = true;
    loop {
        lease.renew();
        if let Some(shared) = shared.as_mut() {
            shared.fetch_when_due(clock.now(), &sources.sent);
        }
        if !first {
            if left.is_zero() {
                return Ok(count);
            }
            // Woken by a change, or by its timer only to see whether its time is up or its shell gone
            let at_most = left.min(RECHECK);
            let woken = clock.wait(&sources.told, at_most);
            left = left.saturating_sub(match woken {
                WakeUp::Told { after } => after,
                WakeUp::TimeUp => at_most,
            });
            // Its shell gone (stopped by its harness): no one reads it any more (ATM-727)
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
        // A live review opened or ended meanwhile: the working copy watched as long as one is open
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
            // A watch with --once ends to be read: the harness tells the agent when it does (Claude Code tells of a
            // background command only then), so what it told is read, and isn't unread in the inbox (ATM-708)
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

/// One look at the reviews from where `seen` and `statuses` say the agent is: each person's comment about its work
/// not told yet, in the order they were written, then each decision on its work, after the words that came with it.
/// `seen` and `statuses` move past what it tells and what it passes over for good. With `changed_since`, only the
/// reviews changed since then are read (a comment or a decision changes its review): the inbox's look on every
/// command, cheap while nothing changed.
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

/// What of `reviews` (this clone's, or as the shared branch has them) the agent hasn't been told: each person's
/// comment about its work, in the order they were written, then each decision on its work, then each review taken
/// from it. `seen` and `statuses` move past what it tells and what it passes over for good.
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
    // The tasks as they are now: the agent may have taken another meanwhile
    let opening = atm_common::timings::phase("review look: open the project again");
    let fresh = root.and_then(|r| {
        project
            .runtime()
            .open_project(&atm_common::ProjectAddress::of_folder(r), false)
            .ok()
    });
    drop(opening);
    let now = fresh.as_ref().unwrap_or(project);
    let working = atm_common::timings::phase("review look: the agent's work");
    let work = work_of(now, me);
    drop(working);
    let _judging = atm_common::timings::phase("review look: judge the comments");
    // As they are told: in atm's shapes, each naming its tasks by their keys now
    let reviews: Vec<Review> = listed
        .iter()
        .map(|model| {
            let mut review = atm_review::wire::review(model);
            review.header = keyed_now(now, store, model);
            review
        })
        .collect();
    // Told in the order they were written, oldest first, whichever review they are in
    let mut news: Vec<(atm_common::Instant, u32, HeardComment)> = Vec::new();
    for review in &reviews {
        for chain in &review.chains {
            for (comment, parent) in with_parents(chain) {
                let key = seen_key(&review.header, comment);
                if seen.contains(&key) || seen.contains(&old_seen_key(&review.header, comment)) {
                    continue;
                }
                // Passed over for good: its own, an agent's, or in a review that has ended
                if comment.author == *me
                    || comment.author.is_agent()
                    || review.header.status.ended()
                {
                    seen.insert(key);
                    continue;
                }
                // Told once it is about the agent's work; until then judged again on each look (ATM-663, R5): the
                // agent may commit to its file, or start the task it is about, later
                if let Ownership::About(task) = about_my_work(&work, me, review, chain, comment) {
                    seen.insert(key);
                    let ordinal = comment
                        .id
                        .0
                        .get(1..)
                        .and_then(|n| n.parse().ok())
                        .unwrap_or(0);
                    news.push((
                        comment.at,
                        ordinal,
                        HeardComment::of(&review.header, chain, comment, parent, task.as_ref()),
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
        let header = &review.header;
        let status = header.status;
        let id = header.id.0.clone();
        if statuses.get(&id) == Some(&status) {
            continue;
        }
        if !decided(status) {
            statuses.insert(id, status);
            continue;
        }
        // A decision is kept as seen once told; one not about the agent's work yet is judged again (R5)
        if let Ownership::About(task) = decision_about_my_work(&work, me, header) {
            statuses.insert(id, status);
            told.push(ReviewEvent::Decision(HeardDecision::of(
                header,
                task.as_ref(),
            )));
        }
    }
    // Taken from the agent (ATM-1156): told once, whatever its work, so it stops answering the review
    for review in &reviews {
        let Some(take) = review
            .header
            .worker
            .as_ref()
            .filter(|t| t.from.as_ref() == Some(me) && t.by != *me)
        else {
            continue;
        };
        if seen.insert(take_key(&review.header, take)) {
            told.push(ReviewEvent::Takeover(HeardTakeover::of(
                &review.header,
                take,
            )));
        }
    }
    told
}

/// What the shared branch says that this clone's reviews don't yet (ATM-1159): its changes to this clone's open
/// reviews, judged as [`judge`] does, each marked upstream, a decision once per watch ([`SharedBranch::tells`]).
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
