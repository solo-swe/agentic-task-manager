<script lang="ts">
  // A project's Timeline, Analysis's third sub-tab (docs/timeline-design.md §2–§3, ATM-817): its sprints, releases,
  // tasks started and done, reviews and inbox over one time axis, newest at the right, a labeled line for now and the
  // future dimmed. The window is in the address (`?range=year`, or `?from=&to=` once zoomed or panned): the presets
  // pick one, Ctrl/⌘ + the wheel (or a pinch) zooms around the pointer, a drag or a sideways scroll pans, and the keys
  // do both (← → pan, + − zoom, Home to now). atm answers the window (ATM-816), the tasks summed per day or week once
  // it is wide. Each event is a button: its hover text says what, when and which, and a click opens it.
  import { onDestroy, untrack } from 'svelte';
  import { reviewPageOf } from '../address';
  import type { Validators } from '../api/http';
  import { loadTimeline } from '../api/timeline';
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
    sprintText,
    taskCountText,
    taskEventText,
    timelineTicks,
    timelineWindowOf,
    towardNow,
    windowText,
    withTimelineWindow,
    zoomTimeline,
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
  const DAY = 86_400_000;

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
  // While a drag or the wheel moves it, the window is the page's own; written to the address once it settles
  let moving = $state<TimeWindow | null>(null);
  const win = $derived<TimeWindow>(moving ?? addressed);
  const span = $derived(win.end - win.start);
  const pos = (t: number) => ((t - win.start) / span) * 100;
  const ticks = $derived(timelineTicks(win.start, win.end));
  const nowAt = $derived(pos(now));

  let settle: ReturnType<typeof setTimeout> | undefined;
  /** Show `next` now; write it to the address (in place: no entry for Back per step) once it stops moving */
  function moveTo(next: TimeWindow) {
    moving = next;
    clearTimeout(settle);
    settle = setTimeout(() => {
      navigate(withTimelineWindow(currentAddress(), next), { replace: true });
      moving = null;
    }, 250);
  }
  onDestroy(() => clearTimeout(settle));
  function choose(range: RangeName) {
    clearTimeout(settle);
    moving = null;
    navigate(withTimelineWindow(currentAddress(), range));
  }
  const zoomBy = (factor: number, anchor = 0.5) => moveTo(zoomTimeline(win, factor, anchor, now));
  const panBy = (delta: number) => moveTo(panTimeline(win, delta, now));

  // The data: atm's answer for the window, asked again once the window rests, and every 30 s while in view
  let timeline = $state.raw<Timeline | null>(null);
  let problem = $state<string | null>(null);
  let validators: Validators | undefined;
  let asked = '';
  const loads = latest();
  // To the minute, so a window asked again within it is the same request; whole seconds, as atm reads a time
  const minute = (t: number) => new Date(Math.round(t / 60_000) * 60_000).toISOString().replace('.000Z', 'Z');
  const request = $derived({
    project: dashboard.projectId,
    from: minute(win.start),
    to: minute(win.end),
    bucket: bucketFor(span),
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
  let wait: ReturnType<typeof setTimeout> | undefined;
  // A preset or a link: asked at once. While a drag or the wheel moves it: once it pauses
  $effect(() => {
    void request;
    clearTimeout(wait);
    if (untrack(() => moving)) wait = setTimeout(() => void load(), 150);
    else untrack(() => void load());
  });
  const poll = setInterval(() => document.visibilityState === 'visible' && void load(), 30_000);
  onDestroy(() => {
    clearInterval(poll);
    clearTimeout(wait);
  });

  const at = (iso: string) => Date.parse(iso);
  /** A span's visible part, as left and width percentages, or null outside the window */
  function segment(start: number, end: number) {
    if (end < win.start || start > win.end) return null;
    const left = Math.max(0, pos(start));
    return { left, width: Math.max(0, Math.min(100, pos(end)) - left) };
  }
  const visible = (t: number) => t >= win.start && t <= win.end;

  const sprints = $derived(
    packRows(timeline?.sprints ?? [], (s) => [at(s.start), s.end ? at(s.end) : now], 3).map(({ item, row }) => ({
      sprint: item,
      row,
      seg: segment(at(item.start), item.end ? at(item.end) : now),
    })),
  );
  const sprintRows = $derived(Math.max(1, ...sprints.map((s) => s.row + 1)));
  const reviews = $derived(
    packRows(timeline?.reviews ?? [], (r) => [at(r.opened), r.decided ? at(r.decided) : now], 4).map(
      ({ item, row }) => ({ review: item, row, seg: segment(at(item.opened), item.decided ? at(item.decided) : now) }),
    ),
  );
  const reviewRows = $derived(Math.max(1, ...reviews.map((r) => r.row + 1)));
  const taskEvents = $derived(
    (timeline?.tasks ?? []).filter((t): t is TimelineTaskEvent => !isTaskCount(t) && visible(at(t.at))),
  );
  const taskCounts = $derived((timeline?.tasks ?? []).filter((t): t is TimelineTaskCount => isTaskCount(t)));
  const bucketSpan = $derived(timeline?.bucket === 'week' ? 7 * DAY : DAY);
  const mostInBucket = $derived(Math.max(1, ...taskCounts.map((c) => c.started + c.done)));
  const releases = $derived((timeline?.releases ?? []).filter((r) => visible(at(r.at))));
  const inbox = $derived((timeline?.inbox ?? []).filter((i) => visible(at(i.at))));
  const empty = $derived(
    !!timeline &&
      !sprints.length &&
      !reviews.length &&
      !taskEvents.length &&
      !taskCounts.length &&
      !releases.length &&
      !inbox.length,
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
  const openBucket = (c: TimelineTaskCount) => moveTo({ start: at(c.start), end: at(c.start) + bucketSpan });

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

  function onPointerDown(e: PointerEvent) {
    if (e.button !== 0 || !(e.target as Element).closest('.tl-track, .tl-axis')) return;
    drag = { sx: e.clientX, win, id: e.pointerId, moved: false };
  }
  function onPointerMove(e: PointerEvent) {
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
    onpointerup={endDrag}
    onpointercancel={endDrag}
    onclickcapture={onClickCapture}
    onkeydown={onKeydown}
  >
    {#snippet backdrop()}
      {#each ticks as tick (tick.t)}<span class="agents-gridline" style:left="{pos(tick.t)}%"></span>{/each}
      {#if nowAt < 100}<span class="tl-future" style:left="{Math.max(0, nowAt)}%"></span>{/if}
      {#if nowAt >= 0 && nowAt <= 100}<span class="tl-now" style:left="{nowAt}%"></span>{/if}
    {/snippet}

    <div class="tl-label" id="tl-label-sprints">Sprints</div>
    <div class="tl-track" data-lane="sprints" role="group" aria-labelledby="tl-label-sprints" style:--rows={sprintRows}>
      {@render backdrop()}
      {#each sprints as { sprint, row, seg } (sprint.id)}
        {#if seg}
          <button
            class="tl-bar tl-sprint"
            class:planned={sprint.state === 'planned'}
            class:going={sprint.state === 'active'}
            data-sprint={sprint.id}
            style:left="{seg.left}%"
            style:width="max(6px, {seg.width}%)"
            style:--row={row}
            title={sprintText(sprint, now)}
            aria-label={sprintText(sprint, now)}
            onclick={() => openSprint(sprint.id)}><span class="tl-bar-label">{sprint.name}</span></button
          >
        {/if}
      {/each}
    </div>

    <div class="tl-label" id="tl-label-releases">Releases</div>
    <div class="tl-track" data-lane="releases" role="group" aria-labelledby="tl-label-releases">
      {@render backdrop()}
      {#each releases as release (release.id + release.at)}
        <button
          class="tl-release"
          class:planned={release.planned}
          data-release={release.name}
          style:left="{pos(at(release.at))}%"
          title={releaseText(release, now)}
          aria-label={releaseText(release, now)}
          onclick={() => openRelease(release.name)}
          ><span class="tl-diamond"></span><span class="tl-release-name">{release.name}</span></button
        >
      {/each}
    </div>

    <div class="tl-label" id="tl-label-tasks">Tasks</div>
    <div class="tl-track tl-tasks" data-lane="tasks" role="group" aria-labelledby="tl-label-tasks">
      {@render backdrop()}
      {#each taskEvents as event, i (event.key + event.kind + i)}
        <button
          class="tl-dot tl-task"
          data-kind={event.kind}
          data-key={event.key}
          style:left="{pos(at(event.at))}%"
          title={taskEventText(event, now)}
          aria-label={taskEventText(event, now)}
          onclick={() => openTask(event.key)}
        ></button>
      {/each}
      {#each taskCounts as count (count.start)}
        {@const seg = segment(at(count.start), at(count.start) + bucketSpan)}
        {#if seg && timeline?.bucket}
          <button
            class="tl-count"
            data-start={count.start}
            style:left="{seg.left}%"
            style:width="max(3px, calc({seg.width}% - 1px))"
            style:--done={count.done / mostInBucket}
            style:--started={count.started / mostInBucket}
            title={taskCountText(count, timeline.bucket)}
            aria-label={taskCountText(count, timeline.bucket)}
            onclick={() => openBucket(count)}
            ><span class="tl-count-started"></span><span class="tl-count-done"></span></button
          >
        {/if}
      {/each}
    </div>

    <div class="tl-label" id="tl-label-reviews">Reviews</div>
    <div class="tl-track" data-lane="reviews" role="group" aria-labelledby="tl-label-reviews" style:--rows={reviewRows}>
      {@render backdrop()}
      {#each reviews as { review, row, seg } (review.reference)}
        {#if seg}
          <button
            class="tl-bar tl-review"
            data-review={review.reference}
            data-status={review.status}
            style:left="{seg.left}%"
            style:width="max(6px, {seg.width}%)"
            style:--row={row}
            title={reviewText(review, now)}
            aria-label={reviewText(review, now)}
            onclick={() => openReview(review.reference)}
          >
            {#each review.rounds as round (round)}
              {#if visible(at(round)) && seg.width > 0}
                <span class="tl-round" style:left="{((pos(at(round)) - seg.left) / seg.width) * 100}%"></span>
              {/if}
            {/each}
            <span class="tl-bar-label">{review.reference}</span>
          </button>
        {/if}
      {/each}
    </div>

    <div class="tl-label" id="tl-label-inbox">Inbox</div>
    <div class="tl-track" data-lane="inbox" role="group" aria-labelledby="tl-label-inbox">
      {@render backdrop()}
      {#each inbox as item, i (item.id + item.kind + i)}
        <button
          class="tl-dot tl-inbox"
          data-kind={item.kind}
          data-item={item.id}
          style:left="{pos(at(item.at))}%"
          title={inboxText(item, now)}
          aria-label={inboxText(item, now)}
          onclick={openInbox}
        ></button>
      {/each}
    </div>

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
  </div>
  {#if empty}<p class="agents-empty tl-empty" id="timeline-empty">Nothing happened in this window.</p>{/if}
  <div class="agents-hint">
    Drag the lanes to move in time &middot; Ctrl/&#8984; + scroll to zoom &middot; a day's or a week's bar opens it
  </div>
</div>
