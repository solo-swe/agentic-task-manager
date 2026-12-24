<script lang="ts" generics="T extends { from: string; to: string }">
  import { onDestroy, untrack, type Snippet } from 'svelte';
  import type { Validators } from '../api/http';
  import { formatWhen } from '../format';
  import { latest } from '../latest';
  import { currentAddress, navigate } from '../navigation';
  import {
    bucketFor,
    panTimeline,
    RANGE_LABELS,
    RANGE_NAMES,
    timelineTicks,
    timelineWindowOf,
    towardNow,
    windowText,
    withTimelineWindow,
    zoomTimeline,
    type RangeName,
    type TimelineView,
  } from '../project-timeline';
  import type { Bucket } from '$generated/api';
  import { dashboard } from '../state.svelte';
  import type { TimeWindow } from '../time-window';

  type ReadResult = { unchanged: true } | { unchanged: false; data: T; validators: Validators };

  let {
    scope,
    earliest,
    bucketed,
    read,
    isEmpty,
    lanes: drawLanes,
    controls,
    hint,
  }: {
    scope: string | null;
    earliest: number | null;
    bucketed: boolean;
    read: (from: string, to: string, bucket: Bucket | null, since?: Validators) => Promise<ReadResult>;
    isEmpty: (data: T, view: TimelineView<T>) => boolean;
    lanes: Snippet<[TimelineView<T>, Snippet<[Snippet]>, Snippet]>;
    controls?: Snippet;
    hint: Snippet;
  } = $props();

  const ZOOM_STEP = 1.5;
  const DRAG_THRESHOLD = 4;
  const HOUR = 3_600_000;

  let clock = $state(Date.now());
  const ticker = setInterval(() => (clock = Date.now()), 60_000);
  onDestroy(() => clearInterval(ticker));
  const now = $derived(clock);

  const addressed = $derived(timelineWindowOf(dashboard.address, now, earliest));
  let moving = $state<TimeWindow | null>(null);
  const win = $derived<TimeWindow>(moving ?? addressed);
  const span = $derived(win.end - win.start);
  const pos = (t: number) => ((t - win.start) / span) * 100;
  const nowAt = $derived(pos(now));
  const ticks = $derived(timelineTicks(win.start, win.end).filter((t) => Math.abs(pos(t.t) - nowAt) > 4));

  let settle: ReturnType<typeof setTimeout> | undefined;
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

  let data = $state.raw<T | null>(null);
  let problem = $state<string | null>(null);
  let validators: Validators | undefined;
  let asked = '';
  const loads = latest();
  const minute = (t: number) => new Date(Math.round(t / 60_000) * 60_000).toISOString().replace('.000Z', 'Z');
  let cover: { scope: string | null; from: number; to: number; bucket: Bucket | null } | null = null;
  const request = $derived.by(() => {
    const w = addressed;
    const wide = w.end - w.start;
    const bucket = bucketed ? bucketFor(wide) : null;
    const c = cover;
    if (!c || c.scope !== scope || c.bucket !== bucket || w.start < c.from || w.end > c.to || c.to - c.from > 5 * wide)
      cover = { scope, from: w.start - wide, to: w.end + wide, bucket };
    return { scope, from: minute(cover!.from), to: minute(cover!.to), bucket: cover!.bucket };
  });
  async function load() {
    const { scope: of, from, to, bucket } = request;
    if (of === null) return;
    const key = JSON.stringify([of, from, to, bucket]);
    if (key !== asked) validators = undefined;
    asked = key;
    const ask = loads.ask();
    try {
      const result = await read(from, to, bucket, validators);
      if (!ask.current()) return;
      problem = null;
      if (!result.unchanged) [data, validators] = [result.data, result.validators];
    } catch (e) {
      if (ask.current()) problem = `The timeline couldn’t be read: ${(e as Error).message}`;
    } finally {
      ask.done();
    }
  }
  const requestKey = $derived(JSON.stringify(request));
  $effect(() => {
    void requestKey;
    untrack(() => void load());
  });
  const poll = setInterval(() => document.visibilityState === 'visible' && void load(), 30_000);
  onDestroy(() => clearInterval(poll));

  const base = $derived(data ? Date.parse(data.from) : 0);
  const hours = (t: number) => ((t - base) / HOUR).toFixed(4);
  const answered = $derived(data ? Math.max(HOUR, Date.parse(data.to) - base) : HOUR);
  const coverHours = $derived((answered / HOUR).toFixed(4));
  const nowHours = $derived(hours(now));
  const stripWidth = $derived(`${((answered / span) * 100).toFixed(4)}%`);
  const stripShift = $derived(`translateX(${(((base - win.start) / answered) * 100).toFixed(4)}%)`);
  const shown = (start: number, end = start) => end >= addressed.start && start <= addressed.end;

  let trackPx = $state(0);
  const view: TimelineView<T> = {
    get data() {
      return data;
    },
    get now() {
      return now;
    },
    get span() {
      return span;
    },
    get trackPx() {
      return trackPx;
    },
    hours,
    shown,
    moveTo,
  };
  const empty = $derived(!!data && isEmpty(data, view));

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

<div class="tl-view" id="timeline">
  <div class="agents-toolbar tl-toolbar">
    <span class="agents-range" id="timeline-range">{windowText(win)}</span>
    {@render controls?.()}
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
    aria-busy={!data}
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerleave={() => (pointer = null)}
    onpointerup={endDrag}
    onpointercancel={endDrag}
    onclickcapture={onClickCapture}
    onkeydown={onKeydown}
  >
    {@render drawLanes(view, strip, backdrop)}

    <div class="tl-label"></div>
    <div class="tl-axis" bind:this={axis} bind:clientWidth={trackPx}>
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
  <div class="agents-hint">{@render hint()}</div>
</div>

<style>
  /* ATM-1144: from app.css. A Timeline (ATM-817, docs/timeline-design.md §3): a lane per kind under one axis, the now
     line across them and the future dimmed. The lanes, their labels and their events are the pages' (TimelinePage,
     AllTimelinePage), drawn in this frame; what both draw stays in app.css. */
  .tl-view {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    min-width: 0;
  }
  .tl-lanes {
    position: relative;
    display: grid;
    grid-template-columns: 96px 1fr;
    column-gap: var(--space-6);
    cursor: grab;
    border-radius: var(--radius-md);
    touch-action: pan-y;
  }
  .tl-lanes:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 4px;
  }
  .tl-lanes.panning {
    cursor: grabbing;
    user-select: none;
  }
  /* A lane's events on a strip as wide as atm's answer (--cover hours), moved and sized against the window (CR-222) */
  .tl-strip {
    --cover: 1;
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    will-change: transform;
  }
  /* From now on, past the strip's end too (the lane cuts it) */
  .tl-future {
    position: absolute;
    top: 0;
    bottom: 0;
    left: calc(var(--n) / var(--cover) * 100%);
    right: -200vw;
    background: color-mix(in srgb, var(--bg) 55%, transparent);
    pointer-events: none;
    z-index: 3;
  }
  .tl-now {
    position: absolute;
    top: 0;
    bottom: 0;
    left: calc(var(--n) / var(--cover) * 100%);
    border-left: 2px solid var(--accent);
    pointer-events: none;
    z-index: 4;
  }
  .tl-axis {
    position: relative;
    height: 22px;
  }
  /* The line under the pointer, across the lanes, its time on the axis (CR-222) */
  .tl-pointer {
    position: absolute;
    top: 0;
    bottom: 0;
    border-left: 1px dashed var(--text-muted);
    pointer-events: none;
    z-index: 6;
  }
  .tl-pointer-time {
    position: absolute;
    bottom: 2px;
    transform: translateX(-50%);
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    background: var(--surface2);
    color: var(--text);
    font-size: var(--text-2xs);
    white-space: nowrap;
  }
  .tl-now-label {
    position: absolute;
    top: 2px;
    transform: translateX(-50%);
    padding: 0 var(--space-2);
    border-radius: var(--radius-sm);
    background: var(--accent);
    color: var(--bg);
    font-size: var(--text-2xs);
    font-weight: 600;
  }
  .tl-axis .agents-tick {
    bottom: auto;
    top: 4px;
  }
  .tl-empty {
    margin: 0;
  }
</style>
