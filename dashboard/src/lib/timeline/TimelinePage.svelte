<script lang="ts">
  // A project's Timeline, a tab of its own (docs/timeline-design.md §2–§3, ATM-817, ATM-827): its sprints, releases,
  // tasks started and done, reviews and inbox over one time axis, newest at the right, a labeled line for now and the
  // future dimmed. The frame (TimelineFrame) has the window, moving in time and atm's answer; these are the lanes.
  // Each event is a button: its hover text says what, when and which, and a click opens it.
  import type { Snippet } from 'svelte';
  import { reviewPageOf } from '../address';
  import { loadTimeline } from '../api/timeline';
  import { currentAddress, navigate } from '../navigation';
  import {
    inboxText,
    isTaskCount,
    packRows,
    releaseText,
    reviewText,
    shownNames,
    sprintText,
    taskCountText,
    taskEventText,
    type Bucket,
    type Timeline,
    type TimelineTaskCount,
    type TimelineTaskEvent,
    type TimelineView,
  } from '../project-timeline';
  import { withTask } from '../routes';
  import { sprintBoardAddress } from '../sprint-param';
  import { dashboard } from '../state.svelte';
  import { projectPage } from '../tabs';
  import type { Validators } from '../api/http';
  import TimelineFrame from './TimelineFrame.svelte';

  const DAY = 86_400_000;

  /** The project's first task (All starts there) */
  const earliest = $derived.by(() => {
    let first = Infinity;
    for (const t of dashboard.base) {
      const at = Date.parse(t.created_at ?? '');
      if (at < first) first = at;
    }
    return Number.isFinite(first) ? first : null;
  });

  async function read(from: string, to: string, bucket: Bucket | null, since?: Validators) {
    const result = await loadTimeline(dashboard.projectId!, from, to, bucket, undefined, since);
    return result.unchanged
      ? result
      : { unchanged: false as const, data: result.timeline, validators: result.validators };
  }

  const at = (iso: string) => Date.parse(iso);

  /** Each lane's events, placed: once per answer (and per minute, for what runs to now), kept, so the lanes and whether
   * the window is empty share it, and a new window lays out nothing again */
  let kept: { data: Timeline | null; now: number; lanes: ReturnType<typeof layOut> } | null = null;
  function laid(view: TimelineView<Timeline>) {
    const { data, now } = view;
    if (kept?.data !== data || kept.now !== now) kept = { data, now, lanes: layOut(view) };
    return kept.lanes;
  }
  function layOut(view: TimelineView<Timeline>) {
    const { data, now, hours } = view;
    const sprints = packRows(data?.sprints ?? [], (s) => [at(s.start), s.end ? at(s.end) : now], 3).map(
      ({ item, row }) => {
        const [start, end] = [at(item.start), item.end ? at(item.end) : now];
        return { sprint: item, row, start, end, t: hours(start), e: hours(end), text: sprintText(item, now) };
      },
    );
    const reviews = packRows(data?.reviews ?? [], (r) => [at(r.opened), r.decided ? at(r.decided) : now], 4).map(
      ({ item, row }) => {
        const [start, end] = [at(item.opened), item.decided ? at(item.decided) : now];
        const length = Math.max(1, end - start);
        return {
          review: item,
          row,
          start,
          end,
          t: hours(start),
          e: hours(end),
          text: reviewText(item, now),
          // Each round's tick, as a share of the bar
          rounds: item.rounds.map((r) => (((at(r) - start) / length) * 100).toFixed(2)),
        };
      },
    );
    const taskEvents = (data?.tasks ?? [])
      .filter((t): t is TimelineTaskEvent => !isTaskCount(t))
      .map((event) => ({ event, time: at(event.at), t: hours(at(event.at)), text: taskEventText(event, now) }));
    const bucketSpan = data?.bucket === 'week' ? 7 * DAY : DAY;
    const counts = (data?.tasks ?? []).filter((t): t is TimelineTaskCount => isTaskCount(t));
    const most = Math.max(1, ...counts.map((c) => c.started + c.done));
    const taskCounts = counts.map((count) => ({
      count,
      start: at(count.start),
      t: hours(at(count.start)),
      e: hours(at(count.start) + bucketSpan),
      done: count.done / most,
      started: count.started / most,
      text: taskCountText(count, data?.bucket ?? 'day'),
    }));
    const releases = (data?.releases ?? []).map((release) => ({
      release,
      time: at(release.at),
      t: hours(at(release.at)),
      text: releaseText(release, now),
    }));
    const inbox = (data?.inbox ?? []).map((item) => ({
      item,
      time: at(item.at),
      t: hours(at(item.at)),
      text: inboxText(item, now),
    }));
    return {
      sprints,
      sprintRows: Math.max(1, ...sprints.map((s) => s.row + 1)),
      reviews,
      reviewRows: Math.max(1, ...reviews.map((r) => r.row + 1)),
      taskEvents,
      taskCounts,
      bucketSpan,
      releases,
      inbox,
    };
  }

  function isEmpty(_: Timeline, view: TimelineView<Timeline>) {
    const l = laid(view);
    const { shown } = view;
    return (
      !l.sprints.some((s) => shown(s.start, s.end)) &&
      !l.reviews.some((r) => shown(r.start, r.end)) &&
      !l.taskEvents.some((e) => shown(e.time)) &&
      !l.taskCounts.some((c) => shown(c.start, c.start + l.bucketSpan)) &&
      !l.releases.some((r) => shown(r.time)) &&
      !l.inbox.some((i) => shown(i.time))
    );
  }

  // Clicks open what an event is, in place, as a link in the tab does
  const go = (address: string) => navigate(address);
  function openTask(key: string) {
    if (dashboard.findTask(key)) dashboard.showDetail(key);
    else go(withTask(currentAddress(), key));
  }
  const openSprint = (id: string) => go(sprintBoardAddress(currentAddress(), id));
  function openRelease(timeline: Timeline | null, name: string) {
    const sprint = timeline?.sprints.find((s) => s.release === name);
    go(sprint ? sprintBoardAddress(currentAddress(), sprint.id) : projectPage(currentAddress(), 'progress'));
  }
  const openReview = (reference: string) =>
    dashboard.projectId && go(reviewPageOf(currentAddress(), dashboard.projectId, reference));
  const openInbox = () => go(projectPage(currentAddress(), 'inbox'));
</script>

<TimelineFrame scope={dashboard.projectId} {earliest} bucketed {read} {isEmpty} {lanes} {hint} />

{#snippet hint()}
  Drag the lanes to move in time &middot; Ctrl/&#8984; + scroll to zoom &middot; a day's or a week's bar opens it
{/snippet}

{#snippet lanes(view: TimelineView<Timeline>, strip: Snippet<[Snippet]>, backdrop: Snippet)}
  {@const l = laid(view)}
  {@const shown = view.shown}
  {@const named = shownNames(
    l.releases.map((r) => r.time),
    view.span,
    view.trackPx,
  )}
  <div class="tl-label" id="tl-label-sprints">Sprints</div>
  <div class="tl-track" data-lane="sprints" role="group" aria-labelledby="tl-label-sprints" style:--rows={l.sprintRows}>
    {@render backdrop()}
    {@render strip(sprintEvents)}
  </div>
  {#snippet sprintEvents()}
    {#each l.sprints as s (s.sprint.id)}
      <button
        class="tl-bar tl-span tl-sprint"
        class:planned={s.sprint.state === 'planned'}
        class:going={s.sprint.state === 'active'}
        data-sprint={s.sprint.id}
        style:--t={s.t}
        style:--e={s.e}
        style:--row={s.row}
        title={s.text}
        aria-label={s.text}
        tabindex={shown(s.start, s.end) ? 0 : -1}
        aria-hidden={shown(s.start, s.end) ? undefined : 'true'}
        onclick={() => openSprint(s.sprint.id)}><span class="tl-bar-label">{s.sprint.name}</span></button
      >
    {/each}
  {/snippet}

  <div class="tl-label" id="tl-label-releases">Releases</div>
  <div class="tl-track" data-lane="releases" role="group" aria-labelledby="tl-label-releases">
    {@render backdrop()}
    {@render strip(releaseEvents)}
  </div>
  {#snippet releaseEvents()}
    {#each l.releases as r, i (r.release.id + r.release.at)}
      <button
        class="tl-release tl-at"
        class:planned={r.release.planned}
        data-release={r.release.name}
        style:--t={r.t}
        title={r.text}
        aria-label={r.text}
        tabindex={shown(r.time) ? 0 : -1}
        aria-hidden={shown(r.time) ? undefined : 'true'}
        onclick={() => openRelease(view.data, r.release.name)}
        ><span class="tl-diamond"></span>{#if named.has(i)}<span class="tl-release-name">{r.release.name}</span
          >{/if}</button
      >
    {/each}
  {/snippet}

  <div class="tl-label" id="tl-label-tasks">Tasks</div>
  <div class="tl-track tl-tasks" data-lane="tasks" role="group" aria-labelledby="tl-label-tasks">
    {@render backdrop()}
    {@render strip(taskMarks)}
  </div>
  {#snippet taskMarks()}
    {#each l.taskEvents as e, i (e.event.key + e.event.kind + i)}
      <button
        class="tl-dot tl-at tl-task"
        data-kind={e.event.kind}
        data-key={e.event.key}
        style:--t={e.t}
        title={e.text}
        aria-label={e.text}
        tabindex={shown(e.time) ? 0 : -1}
        aria-hidden={shown(e.time) ? undefined : 'true'}
        onclick={() => openTask(e.event.key)}
      ></button>
    {/each}
    {#each l.taskCounts as c (c.count.start)}
      <button
        class="tl-count tl-span"
        data-start={c.count.start}
        style:--t={c.t}
        style:--e={c.e}
        style:--done={c.done}
        style:--started={c.started}
        title={c.text}
        aria-label={c.text}
        tabindex={shown(c.start, c.start + l.bucketSpan) ? 0 : -1}
        aria-hidden={shown(c.start, c.start + l.bucketSpan) ? undefined : 'true'}
        onclick={() => view.moveTo({ start: c.start, end: c.start + l.bucketSpan })}
        ><span class="tl-count-started"></span><span class="tl-count-done"></span></button
      >
    {/each}
  {/snippet}

  <div class="tl-label" id="tl-label-reviews">Reviews</div>
  <div class="tl-track" data-lane="reviews" role="group" aria-labelledby="tl-label-reviews" style:--rows={l.reviewRows}>
    {@render backdrop()}
    {@render strip(reviewEvents)}
  </div>
  {#snippet reviewEvents()}
    {#each l.reviews as r (r.review.reference)}
      <button
        class="tl-bar tl-span tl-review"
        data-review={r.review.reference}
        data-status={r.review.status}
        style:--t={r.t}
        style:--e={r.e}
        style:--row={r.row}
        title={r.text}
        aria-label={r.text}
        tabindex={shown(r.start, r.end) ? 0 : -1}
        aria-hidden={shown(r.start, r.end) ? undefined : 'true'}
        onclick={() => openReview(r.review.reference)}
      >
        {#each r.rounds as round, i (i)}<span class="tl-round" style:left="{round}%"></span>{/each}
        <span class="tl-bar-label">{r.review.reference}</span>
      </button>
    {/each}
  {/snippet}

  <div class="tl-label" id="tl-label-inbox">Inbox</div>
  <div class="tl-track" data-lane="inbox" role="group" aria-labelledby="tl-label-inbox">
    {@render backdrop()}
    {@render strip(inboxEvents)}
  </div>
  {#snippet inboxEvents()}
    {#each l.inbox as entry, i (entry.item.id + entry.item.kind + i)}
      <button
        class="tl-dot tl-at tl-inbox"
        data-kind={entry.item.kind}
        data-item={entry.item.id}
        style:--t={entry.t}
        title={entry.text}
        aria-label={entry.text}
        tabindex={shown(entry.time) ? 0 : -1}
        aria-hidden={shown(entry.time) ? undefined : 'true'}
        onclick={openInbox}
      ></button>
    {/each}
  {/snippet}
{/snippet}

<style>
  /* ATM-1144: from app.css. A project's lanes; the bars, the sprints and the releases are drawn like All projects'
     (AllTimelinePage), so those stay in app.css */
  .tl-track[data-lane='sprints'] {
    height: calc(var(--rows) * 26px + 12px);
  }
  .tl-track[data-lane='reviews'] {
    height: calc(var(--rows) * 16px + 14px);
  }
  .tl-track[data-lane='releases'] {
    height: 44px;
  }
  .tl-track.tl-tasks {
    height: 60px;
  }
  .tl-dot:hover,
  .tl-count:hover {
    filter: brightness(1.2);
    z-index: 5;
  }
  .tl-dot:focus-visible,
  .tl-count:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
    z-index: 5;
  }
  .tl-review {
    --row: 0;
    top: calc(7px + var(--row) * 16px);
    height: 12px;
    border: 1px solid var(--purple);
    background: color-mix(in srgb, var(--purple) 22%, var(--surface));
  }
  .tl-review[data-status='approved'] {
    border-color: var(--green);
    background: color-mix(in srgb, var(--green) 22%, var(--surface));
  }
  .tl-review[data-status='closed'] {
    border-color: var(--border);
    background: var(--surface2);
  }
  .tl-review .tl-bar-label {
    line-height: 10px;
  }
  .tl-round {
    position: absolute;
    top: 0;
    bottom: 0;
    border-left: 2px solid var(--purple);
  }
  .tl-dot {
    position: absolute;
    top: 50%;
    width: 9px;
    height: 9px;
    padding: 0;
    transform: translate(-50%, -50%);
    border-radius: var(--radius-round);
    cursor: pointer;
  }
  .tl-task[data-kind='started'] {
    top: 35%;
    border: 2px solid var(--accent);
    background: var(--surface);
  }
  .tl-task[data-kind='done'] {
    top: 68%;
    border: 1px solid var(--green);
    background: var(--green);
  }
  .tl-inbox {
    border: 1px solid var(--orange);
    background: var(--orange);
  }
  .tl-inbox[data-kind='discarded'] {
    background: var(--surface);
  }
  .tl-count {
    position: absolute;
    bottom: 0;
    height: 100%;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    padding: 0;
    border: 0;
    background: none;
    cursor: pointer;
  }
  .tl-count.tl-span {
    width: max(3px, calc((var(--e) - var(--t)) / var(--cover) * 100% - 1px));
  }
</style>
