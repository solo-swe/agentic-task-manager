<script lang="ts">
  // A project's Timeline, Analysis's third sub-tab (docs/timeline-design.md §2–§3, ATM-817): its sprints, releases,
  // tasks started and done, reviews and inbox over one time axis, newest at the right, a labeled line for now and the
  // future dimmed. The window is in the address (`?range=year`, or `?from=&to=` once zoomed or panned): the presets
  // pick one, Ctrl/⌘ + the wheel (or a pinch) zooms around the pointer, a drag or a sideways scroll pans, and the keys
  // do both (← → pan, + − zoom, Home to now). A line follows the pointer, with its time on the axis. atm answers three
  // windows' worth around the one shown (ATM-816), the tasks summed per day or week once it is wide, so a pan within
  // them asks for nothing. Each event is a button: its hover text says what, when and which, and a click opens it.
  //
  // Fast to move (CR-222): each event's place is worked out once per answer, as hours from the answer's start in a CSS
  // variable (`--t`, and `--e` where it ends), on a strip per lane as wide as the answer. A pan moves the strips (a
  // transform), a zoom widens them; nothing per event runs, nor is restyled, while the window moves.
  import { onDestroy, untrack, type Snippet } from 'svelte';
  import { reviewPageOf } from '../address';
  import type { Validators } from '../api/http';
  import { loadTimeline } from '../api/timeline';
  import { formatWhen } from '../format';
  import { latest } from '../latest';
  import { currentAddress, navigate } from '../navigation';
  import {
    bucketFor,
    inboxText,
    isTaskCount,
    packRows,
    panTimeline,
    RANGE_LABELS,
    RANGE_NAMES,
    releaseText,
    reviewText,
    shownNames,
    sprintText,
    taskCountText,
    taskEventText,
    timelineTicks,
    timelineWindowOf,
    towardNow,
    windowText,
    withTimelineWindow,
    zoomTimeline,
    type Bucket,
    type RangeName,
    type Timeline,
    type TimelineTaskCount,
    type TimelineTaskEvent,
  } from '../project-timeline';
  import { withTask } from '../routes';
  import { sprintBoardAddress } from '../sprint-param';
  import { dashboard } from '../state.svelte';
  import { projectPage } from '../tabs';
  import type { TimeWindow } from '../time-window';

  const ZOOM_STEP = 1.5;
  const DRAG_THRESHOLD = 4;
  const HOUR = 3_600_000;
  const DAY = 24 * HOUR;

  // Now, to the minute: the line moves, and a preset's window with it
  let clock = $state(Date.now());
  const ticker = setInterval(() => (clock = Date.now()), 60_000);
  onDestroy(() => clearInterval(ticker));
  const now = $derived(clock);

  /** The project's first task (All starts there) */
  const earliest = $derived.by(() => {
    let first = Infinity;
    for (const t of dashboard.base) {
      const at = Date.parse(t.created_at ?? '');
      if (at < first) first = at;
    }
    return Number.isFinite(first) ? first : null;
  });
  const addressed = $derived(timelineWindowOf(dashboard.address, now, earliest));
  // While a drag or the wheel moves it, the window is the page's own; written to the address once it rests
  let moving = $state<TimeWindow | null>(null);
  const win = $derived<TimeWindow>(moving ?? addressed);
  const span = $derived(win.end - win.start);
  const pos = (t: number) => ((t - win.start) / span) * 100;
  const nowAt = $derived(pos(now));
  // The axis's dates; one under the now label is left out, so the two don't overlap
  const ticks = $derived(timelineTicks(win.start, win.end).filter((t) => Math.abs(pos(t.t) - nowAt) > 4));

  let settle: ReturnType<typeof setTimeout> | undefined;
  /** Show `next` now; write it to the address (in place: no entry for Back per step) once it rests */
  function moveTo(next: TimeWindow) {
    moving = next;
    clearTimeout(settle);
    settle = setTimeout(() => {
      navigate(withTimelineWindow(currentAddress(), next), { replace: true });
      moving = null;
    }, 400);
  }
  onDestroy(() => clearTimeout(settle));
  function choose(range: RangeName) {
    clearTimeout(settle);
    moving = null;
    navigate(withTimelineWindow(currentAddress(), range));
  }
  const zoomBy = (factor: number, anchor = 0.5) => moveTo(zoomTimeline(win, factor, anchor, now));
  const panBy = (delta: number) => moveTo(panTimeline(win, delta, now));

  // The data: atm's answer for what the window covers, the window and one more on each side; asked again only when
  // the window rests outside it, wants another bucket, or is much narrower; and every 30 s while in view (a 304 while
  // unchanged)
  let timeline = $state.raw<Timeline | null>(null);
  let problem = $state<string | null>(null);
  let validators: Validators | undefined;
  let asked = '';
  const loads = latest();
  // To the minute, so a window asked again within it is the same request; whole seconds, as atm reads a time
  const minute = (t: number) => new Date(Math.round(t / 60_000) * 60_000).toISOString().replace('.000Z', 'Z');
  let cover: { project: string | null; from: number; to: number; bucket: Bucket | null } | null = null;
  const request = $derived.by(() => {
    const w = addressed;
    const wide = w.end - w.start;
    const bucket = bucketFor(wide);
    const project = dashboard.projectId;
    const c = cover;
    if (
      !c ||
      c.project !== project ||
      c.bucket !== bucket ||
      w.start < c.from ||
      w.end > c.to ||
      c.to - c.from > 5 * wide
    )
      cover = { project, from: w.start - wide, to: w.end + wide, bucket };
    return { project, from: minute(cover!.from), to: minute(cover!.to), bucket: cover!.bucket };
  });
  async function load() {
    const { project, from, to, bucket } = request;
    if (!project) return;
    const key = JSON.stringify([project, from, to, bucket]);
    if (key !== asked) validators = undefined;
    asked = key;
    const ask = loads.ask();
    try {
      const result = await loadTimeline(project, from, to, bucket, undefined, validators);
      if (!ask.current()) return;
      problem = null;
      if (!result.unchanged) [timeline, validators] = [result.timeline, result.validators];
    } catch (e) {
      if (ask.current()) problem = `The timeline couldn’t be read: ${(e as Error).message}`;
    } finally {
      ask.done();
    }
  }
  // Asked again only when the request does: a text, so the same window anew asks nothing
  const requestKey = $derived(JSON.stringify(request));
  $effect(() => {
    void requestKey;
    untrack(() => void load());
  });
  const poll = setInterval(() => document.visibilityState === 'visible' && void load(), 30_000);
  onDestroy(() => clearInterval(poll));

  const at = (iso: string) => Date.parse(iso);
  // Each event's place, once per answer: hours from the answer's start, as a share of the answer (`--cover` hours).
  // A lane's events are on a strip as wide as the answer, moved (a transform) and sized against the window shown
  const base = $derived(timeline ? at(timeline.from) : 0);
  const hours = (t: number) => ((t - base) / HOUR).toFixed(4);
  /** How long the answer is */
  const answered = $derived(timeline ? Math.max(HOUR, at(timeline.to) - base) : HOUR);
  const coverHours = $derived((answered / HOUR).toFixed(4));
  const nowHours = $derived(hours(now));
  const stripWidth = $derived(`${((answered / span) * 100).toFixed(4)}%`);
  const stripShift = $derived(`translateX(${(((base - win.start) / answered) * 100).toFixed(4)}%)`);
  /** Whether a span (or a moment) is in the window shown once it rests: the rest is outside, so not walked by Tab */
  const shown = (start: number, end = start) => end >= addressed.start && start <= addressed.end;

  const sprints = $derived(
    packRows(timeline?.sprints ?? [], (s) => [at(s.start), s.end ? at(s.end) : now], 3).map(({ item, row }) => {
      const [start, end] = [at(item.start), item.end ? at(item.end) : now];
      return { sprint: item, row, start, end, t: hours(start), e: hours(end), text: sprintText(item, now) };
    }),
  );
  const sprintRows = $derived(Math.max(1, ...sprints.map((s) => s.row + 1)));
  const reviews = $derived(
    packRows(timeline?.reviews ?? [], (r) => [at(r.opened), r.decided ? at(r.decided) : now], 4).map(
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
    ),
  );
  const reviewRows = $derived(Math.max(1, ...reviews.map((r) => r.row + 1)));
  const taskEvents = $derived(
    (timeline?.tasks ?? [])
      .filter((t): t is TimelineTaskEvent => !isTaskCount(t))
      .map((event) => ({ event, time: at(event.at), t: hours(at(event.at)), text: taskEventText(event, now) })),
  );
  const bucketSpan = $derived(timeline?.bucket === 'week' ? 7 * DAY : DAY);
  const taskCounts = $derived.by(() => {
    const counts = (timeline?.tasks ?? []).filter((t): t is TimelineTaskCount => isTaskCount(t));
    const most = Math.max(1, ...counts.map((c) => c.started + c.done));
    const bucket = timeline?.bucket ?? 'day';
    return counts.map((count) => ({
      count,
      start: at(count.start),
      t: hours(at(count.start)),
      e: hours(at(count.start) + bucketSpan),
      done: count.done / most,
      started: count.started / most,
      text: taskCountText(count, bucket),
    }));
  });
  const releases = $derived(
    (timeline?.releases ?? []).map((release) => ({
      release,
      time: at(release.at),
      t: hours(at(release.at)),
      text: releaseText(release, now),
    })),
  );
  const inbox = $derived(
    (timeline?.inbox ?? []).map((item) => ({
      item,
      time: at(item.at),
      t: hours(at(item.at)),
      text: inboxText(item, now),
    })),
  );
  const empty = $derived(
    !!timeline &&
      !sprints.some((s) => shown(s.start, s.end)) &&
      !reviews.some((r) => shown(r.start, r.end)) &&
      !taskEvents.some((e) => shown(e.time)) &&
      !taskCounts.some((c) => shown(c.start, c.start + bucketSpan)) &&
      !releases.some((r) => shown(r.time)) &&
      !inbox.some((i) => shown(i.time)),
  );

  // The lanes' width, for the release names that fit (CR-222: close ones drew their names over each other)
  let trackPx = $state(0);
  const named = $derived(
    shownNames(
      releases.map((r) => r.time),
      span,
      trackPx,
    ),
  );

  // Clicks open what an event is, in place, as a link in the tab does
  const go = (address: string) => navigate(address);
  function openTask(key: string) {
    if (dashboard.findTask(key)) dashboard.showDetail(key);
    else go(withTask(currentAddress(), key));
  }
  const openSprint = (id: string) => go(sprintBoardAddress(currentAddress(), id));
  function openRelease(name: string) {
    const sprint = timeline?.sprints.find((s) => s.release === name);
    go(sprint ? sprintBoardAddress(currentAddress(), sprint.id) : projectPage(currentAddress(), 'progress'));
  }
  const openReview = (reference: string) =>
    dashboard.projectId && go(reviewPageOf(currentAddress(), dashboard.projectId, reference));
  const openInbox = () => go(projectPage(currentAddress(), 'inbox'));
  /** A bucket's bar opens its day or week */
  const openBucket = (start: number) => moveTo({ start, end: start + bucketSpan });

  // Drag the lanes to pan: only after a real drag, so a click on an event still opens it
  let lanes = $state<HTMLElement>();
  let axis = $state<HTMLElement>();
  let drag: { sx: number; win: TimeWindow; id: number; moved: boolean } | null = null;
  let panning = $state(false);
  let suppressClick = false;
  const trackWidth = () => axis?.getBoundingClientRect().width || 1;
  const ratio = (clientX: number) => {
    const r = axis!.getBoundingClientRect();
    return Math.min(1, Math.max(0, (clientX - r.left) / (r.width || 1)));
  };

  // The line under the pointer (CR-222): where it is over the lanes, and its time
  let pointer = $state<{ x: number; time: number } | null>(null);
  function follow(e: PointerEvent) {
    if (!axis || !lanes) return;
    const track = axis.getBoundingClientRect();
    if (e.clientX < track.left || e.clientX > track.right) {
      pointer = null;
      return;
    }
    const share = (e.clientX - track.left) / (track.width || 1);
    pointer = { x: e.clientX - lanes.getBoundingClientRect().left, time: win.start + share * span };
  }

  function onPointerDown(e: PointerEvent) {
    if (e.button !== 0 || !(e.target as Element).closest('.tl-track, .tl-axis')) return;
    drag = { sx: e.clientX, win, id: e.pointerId, moved: false };
  }
  function onPointerMove(e: PointerEvent) {
    follow(e);
    if (!drag || e.pointerId !== drag.id) return;
    const dx = e.clientX - drag.sx;
    if (!drag.moved) {
      if (Math.abs(dx) < DRAG_THRESHOLD) return;
      drag.moved = true;
      lanes!.setPointerCapture(e.pointerId);
      panning = true;
    }
    moveTo(panTimeline(drag.win, (-dx / trackWidth()) * (drag.win.end - drag.win.start), now));
  }
  function endDrag() {
    if (drag?.moved) {
      suppressClick = true;
      setTimeout(() => (suppressClick = false), 0);
    }
    drag = null;
    panning = false;
  }
  function onClickCapture(e: MouseEvent) {
    if (!suppressClick) return;
    e.stopPropagation();
    e.preventDefault();
  }

  // Ctrl/⌘ + the wheel (and a pinch) zooms around the pointer; a sideways scroll pans; a plain wheel scrolls the page.
  // Not passive, to keep the page from zooming
  $effect(() => {
    const el = lanes;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      if (e.ctrlKey || e.metaKey) {
        e.preventDefault();
        zoomBy(Math.exp(-e.deltaY * 0.004), ratio(e.clientX));
      } else if (Math.abs(e.deltaX) > Math.abs(e.deltaY) || e.shiftKey) {
        e.preventDefault();
        const dx = e.shiftKey && !e.deltaX ? e.deltaY : e.deltaX;
        panBy((dx / trackWidth()) * span);
      }
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => el.removeEventListener('wheel', onWheel);
  });

  function onKeydown(e: KeyboardEvent) {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const keys: Record<string, () => void> = {
      '+': () => zoomBy(ZOOM_STEP),
      '=': () => zoomBy(ZOOM_STEP),
      '-': () => zoomBy(1 / ZOOM_STEP),
      ArrowLeft: () => panBy(-span / 5),
      ArrowRight: () => panBy(span / 5),
      Home: () => moveTo(towardNow(win, now)),
    };
    if (!keys[e.key]) return;
    e.preventDefault();
    keys[e.key]();
  }

  const range = $derived(moving ? null : addressed.range);
</script>

<div class="tl-view" id="timeline">
  <div class="agents-toolbar tl-toolbar">
    <span class="agents-range" id="timeline-range">{windowText(win)}</span>
    <div class="graph-controls agents-controls" id="timeline-controls">
      <span class="agents-presets" role="group" aria-label="Show">
        {#each RANGE_NAMES as name (name)}
          <button
            class:active={range === name}
            aria-pressed={range === name}
            data-range={name}
            onclick={() => choose(name)}>{RANGE_LABELS[name]}</button
          >
        {/each}
      </span>
      <button title="Zoom out (-)" aria-label="Zoom out" onclick={() => zoomBy(1 / ZOOM_STEP)}>&minus;</button>
      <button title="Zoom in (+)" aria-label="Zoom in" onclick={() => zoomBy(ZOOM_STEP)}>+</button>
      <button title="Back to now (Home)" id="timeline-now" onclick={() => moveTo(towardNow(win, now))}>Now</button>
    </div>
  </div>
  {#if problem}<p class="tl-problem" role="alert">{problem}</p>{/if}

  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    class="tl-lanes"
    class:panning
    bind:this={lanes}
    tabindex="0"
    role="region"
    aria-label="Timeline. Left and right arrows move in time, plus and minus zoom, Home goes back to now; Tab walks the events."
    aria-busy={!timeline}
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerleave={() => (pointer = null)}
    onpointerup={endDrag}
    onpointercancel={endDrag}
    onclickcapture={onClickCapture}
    onkeydown={onKeydown}
  >
    {#snippet backdrop()}
      {#each ticks as tick (tick.t)}<span class="agents-gridline" style:left="{pos(tick.t)}%"></span>{/each}
    {/snippet}
    <!-- A lane's events, on a strip as wide as atm's answer: a pan moves the strip, a zoom widens it -->
    {#snippet strip(events: Snippet)}
      <div class="tl-strip" style:width={stripWidth} style:transform={stripShift} style:--cover={coverHours}>
        {@render events()}
        <span class="tl-future" style:--n={nowHours}></span>
        <span class="tl-now" style:--n={nowHours}></span>
      </div>
    {/snippet}

    <div class="tl-label" id="tl-label-sprints">Sprints</div>
    <div class="tl-track" data-lane="sprints" role="group" aria-labelledby="tl-label-sprints" style:--rows={sprintRows}>
      {@render backdrop()}
      {@render strip(sprintEvents)}
    </div>
    {#snippet sprintEvents()}
      {#each sprints as s (s.sprint.id)}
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
    <div
      class="tl-track"
      data-lane="releases"
      role="group"
      aria-labelledby="tl-label-releases"
      bind:clientWidth={trackPx}
    >
      {@render backdrop()}
      {@render strip(releaseEvents)}
    </div>
    {#snippet releaseEvents()}
      {#each releases as r, i (r.release.id + r.release.at)}
        <button
          class="tl-release tl-at"
          class:planned={r.release.planned}
          data-release={r.release.name}
          style:--t={r.t}
          title={r.text}
          aria-label={r.text}
          tabindex={shown(r.time) ? 0 : -1}
          aria-hidden={shown(r.time) ? undefined : 'true'}
          onclick={() => openRelease(r.release.name)}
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
      {#each taskEvents as e, i (e.event.key + e.event.kind + i)}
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
      {#each taskCounts as c (c.count.start)}
        <button
          class="tl-count tl-span"
          data-start={c.count.start}
          style:--t={c.t}
          style:--e={c.e}
          style:--done={c.done}
          style:--started={c.started}
          title={c.text}
          aria-label={c.text}
          tabindex={shown(c.start, c.start + bucketSpan) ? 0 : -1}
          aria-hidden={shown(c.start, c.start + bucketSpan) ? undefined : 'true'}
          onclick={() => openBucket(c.start)}
          ><span class="tl-count-started"></span><span class="tl-count-done"></span></button
        >
      {/each}
    {/snippet}

    <div class="tl-label" id="tl-label-reviews">Reviews</div>
    <div class="tl-track" data-lane="reviews" role="group" aria-labelledby="tl-label-reviews" style:--rows={reviewRows}>
      {@render backdrop()}
      {@render strip(reviewEvents)}
    </div>
    {#snippet reviewEvents()}
      {#each reviews as r (r.review.reference)}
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
      {#each inbox as entry, i (entry.item.id + entry.item.kind + i)}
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

    <div class="tl-label"></div>
    <div class="tl-axis" bind:this={axis}>
      {#each ticks as tick (tick.t)}
        <span
          class="agents-tick"
          style:left="{pos(tick.t)}%"
          style:transform="translateX(-{pos(tick.t) < 4 ? 0 : pos(tick.t) > 96 ? 100 : 50}%)">{tick.label}</span
        >
      {/each}
      {#if nowAt >= 0 && nowAt <= 100}<span class="tl-now-label" id="timeline-now-label" style:left="{nowAt}%">now</span
        >{/if}
    </div>
    {#if pointer}
      <div class="tl-pointer" id="timeline-pointer" style:left="{pointer.x}px" aria-hidden="true">
        <span class="tl-pointer-time">{formatWhen(pointer.time, now)}</span>
      </div>
    {/if}
  </div>
  {#if empty}<p class="agents-empty tl-empty" id="timeline-empty">Nothing happened in this window.</p>{/if}
  <div class="agents-hint">
    Drag the lanes to move in time &middot; Ctrl/&#8984; + scroll to zoom &middot; a day's or a week's bar opens it
  </div>
</div>
