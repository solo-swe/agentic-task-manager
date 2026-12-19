<script lang="ts" module>
  import type { TimelineRelease, TimelineSprint, TimelineTaskCount } from '../project-timeline';

  /** A sprint on the strip: its row (one per project on All's), its color (its project's), its hover text */
  export interface StripSprint {
    key: string;
    sprint: TimelineSprint;
    row: number;
    color?: string;
    text: string;
  }
  /** A release on the strip, in its sprint's row */
  export interface StripRelease {
    key: string;
    release: TimelineRelease;
    row: number;
    color?: string;
    text: string;
  }
  /** The ids of the strip's parts: a project's Overview and All's each have their own */
  export interface StripIds {
    card: string;
    chart: string;
    summary: string;
    open: string;
  }
</script>

<script lang="ts">
  // The last two weeks, drawn (docs/timeline-design.md §5; ATM-819, ATM-828, ATM-829): a card with the sprints as thin
  // bars, the releases as markers and the tasks started and done per day as paired columns on a dated axis; its header
  // sums the two weeks and links to the Timeline there. What it shows is its host's: a project's Overview
  // (TimelineStrip) or All projects' (AllTimelineStrip)
  import { RECENT_DAYS, taskCountText } from '../project-timeline';
  import Icon from '../ui/Icon.svelte';

  interface Props {
    win: { start: number; end: number };
    now: number;
    /** atm has answered (the strip is drawn) */
    loaded: boolean;
    /** Why it couldn't be read */
    problem: string | null;
    sprints: StripSprint[];
    releases: StripRelease[];
    days: TimelineTaskCount[];
    /** The Timeline at the two weeks */
    href: string;
    /** The link followed in place (a click with ⌘ or Ctrl is the link's own) */
    onopen: () => void;
    ids: StripIds;
    /** Its sprints said by how many there are (All's), rather than by the last one's name */
    countSprints?: boolean;
    /** The card's look: a project's Overview card, or All's own (there `project-card` is a project's card) */
    cardClass?: string;
    /** A label at the left of each row (All's: its project's key, in its color) */
    rowLabels?: { row: number; label: string; color?: string }[];
  }
  let {
    win,
    now,
    loaded,
    problem,
    sprints,
    releases,
    days,
    href,
    onopen,
    ids,
    countSprints = false,
    cardClass = 'project-card',
    rowLabels = [],
  }: Props = $props();

  const DAY = 86_400_000;
  const ROW = 20;
  const span = $derived(win.end - win.start);
  /** A time's place across the strip, in percent, kept inside it */
  const pos = (t: number) => Math.min(100, Math.max(0, ((t - win.start) / span) * 100));
  const at = (iso: string) => Date.parse(iso);

  const bars = $derived(
    sprints.map((s) => {
      const [start, end] = [at(s.sprint.start), s.sprint.end ? at(s.sprint.end) : now];
      return { ...s, left: pos(start), width: Math.max(0.5, pos(end) - pos(start)) };
    }),
  );
  const marks = $derived(releases.map((r) => ({ ...r, left: pos(at(r.release.at)) })));
  const rows = $derived(
    Math.max(1, ...bars.map((b) => b.row + 1), ...marks.map((m) => m.row + 1), ...rowLabels.map((l) => l.row + 1)),
  );
  const counts = $derived.by(() => {
    // The columns are sized by the busiest day's larger count
    const most = Math.max(1, ...days.map((d) => Math.max(d.started, d.done)));
    return days.map((count) => {
      const start = at(count.start);
      return {
        count,
        left: pos(start),
        width: Math.max(0.5, pos(start + DAY) - pos(start)),
        started: (count.started / most) * 100,
        done: (count.done / most) * 100,
        text: taskCountText(count, 'day'),
      };
    });
  });
  // The axis: a tick at each local midnight, the Mondays named
  const DATE = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric' });
  /** The local midnight after `t` */
  const nextMidnight = (t: number) => {
    const d = new Date(t);
    return new Date(d.getFullYear(), d.getMonth(), d.getDate() + 1).getTime();
  };
  const ticks = $derived.by(() => {
    const list: { at: number; left: number; label: string | null }[] = [];
    for (let t = nextMidnight(win.start); t < win.end; t = nextMidnight(t)) {
      const monday = new Date(t).getDay() === 1;
      list.push({ at: t, left: pos(t), label: monday ? DATE.format(t) : null });
    }
    return list;
  });
  const totals = $derived(
    days.reduce((sum, d) => ({ started: sum.started + d.started, done: sum.done + d.done }), { started: 0, done: 0 }),
  );
  const sprintsSaid = $derived(
    !bars.length
      ? ''
      : countSprints
        ? `, ${bars.length} sprint${bars.length === 1 ? '' : 's'}`
        : `, sprint ${bars.at(-1)!.sprint.name}`,
  );
  const label = $derived(
    `The last ${RECENT_DAYS} days: ${totals.started} tasks started, ${totals.done} done${sprintsSaid}` +
      `${marks.length ? `, ${marks.length} release${marks.length === 1 ? '' : 's'}` : ''}`,
  );

  function open(e: MouseEvent) {
    if (e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    e.preventDefault();
    onopen();
  }
</script>

<section class="{cardClass} tl-recent-card" id={ids.card} aria-labelledby="{ids.card}-title">
  <header class="tl-recent-head">
    <h3 class="menu-label project-card-title" id="{ids.card}-title">The last {RECENT_DAYS} days</h3>
    {#if loaded && !problem}
      <span class="tl-recent-summary" id={ids.summary}>
        <span class="tl-key tl-key-started" aria-hidden="true"></span>{totals.started} started
        <span class="tl-key tl-key-done" aria-hidden="true"></span>{totals.done} done
      </span>
    {/if}
    <a class="tl-recent-open" id={ids.open} {href} onclick={open}
      >Open the Timeline<Icon name="chevron-right" size={14} /></a
    >
  </header>
  {#if problem}
    <p class="muted tl-problem">The timeline couldn’t be read: {problem}</p>
  {:else}
    <div
      class="tl-recent"
      class:labeled={rowLabels.length > 0}
      id={ids.chart}
      role="img"
      aria-label={label}
      aria-busy={!loaded}
    >
      <div class="tl-recent-sprints" style:height="{rows * ROW - 2}px">
        <!-- Each row's project, at its left (All's, Hakan in CR-230) -->
        {#each rowLabels as l (l.row)}
          <span
            class="tl-recent-row-label"
            data-row-label={l.label}
            style:top="{l.row * ROW}px"
            style:--project-color={l.color}>{l.label}</span
          >
        {/each}
        {#each bars as s (s.key)}
          <span
            class="tl-recent-sprint"
            data-sprint={s.sprint.id}
            style:left="{s.left}%"
            style:width="{s.width}%"
            style:top="{s.row * ROW}px"
            style:--project-color={s.color}
            title={s.text}><span class="tl-bar-label">{s.sprint.name}</span></span
          >
        {/each}
        {#each marks as r (r.key)}
          <span
            class="tl-recent-release"
            data-release={r.release.name}
            style:left="{r.left}%"
            style:top="{r.row * ROW + 4}px"
            style:--project-color={r.color}
            title={r.text}><span class="tl-diamond"></span></span
          >
        {/each}
      </div>
      <div class="tl-recent-chart">
        {#each ticks as t (t.at)}
          <span class="tl-recent-tick" class:week={t.label !== null} style:left="{t.left}%"></span>
        {/each}
        {#each counts as c (c.count.start)}
          <span
            class="tl-recent-count"
            data-start={c.count.start}
            style:left="{c.left}%"
            style:width="{c.width}%"
            title={c.text}
            ><span class="tl-count-started" style:height="{c.started}%"></span><span
              class="tl-count-done"
              style:height="{c.done}%"
            ></span></span
          >
        {/each}
      </div>
      <div class="tl-recent-axis">
        <!-- A date too close to Now would run into it -->
        {#each ticks.filter((t) => t.label !== null && t.left < 88) as t (t.at)}
          <span class="tl-recent-date" style:left="{t.left}%">{t.label}</span>
        {/each}
        <span class="tl-recent-date tl-recent-now">Now</span>
      </div>
      <!-- What the columns are -->
      <div class="tl-recent-legend" aria-hidden="true">
        <span><span class="tl-key tl-key-started"></span>Tasks started</span>
        <span><span class="tl-key tl-key-done"></span>Tasks done</span>
      </div>
    </div>
  {/if}
</section>

<style>
  /* ATM-1144: from app.css. The last two weeks on an Overview (ATM-819, ATM-828): a header with the sums and a link to
     the Timeline, the sprints as thin bars and the releases as markers, then the tasks started and done per day as
     paired columns on a baseline, with a tick a day and the Mondays dated. The bar label, the diamond and the columns'
     colors are the Timeline's (app.css). */
  /* A project's is a .project-card (app.css: its height and gap); app.css had a min-height and a gap here too, which
     the card's later rules always overrode, so the card keeps those */
  .tl-recent-card {
    margin-bottom: var(--space-6);
  }
  /* All projects' (ATM-829, AllTimelineStrip's cardClass): a card of its own above the projects' cards, as a
     project's Overview draws its */
  .tl-all-recent-card {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: var(--space-7) var(--space-8);
    background: var(--surface);
  }
  .tl-recent-head {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-6);
  }
  .tl-recent-head .project-card-title {
    margin: 0;
  }
  .tl-recent-summary {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-sm);
    font-variant-numeric: tabular-nums;
  }
  .tl-key {
    display: inline-block;
    width: 8px;
    height: 8px;
    border-radius: var(--radius-sm);
  }
  .tl-key-done {
    margin-left: var(--space-3);
  }
  .tl-key-started,
  .tl-recent .tl-count-started {
    background: color-mix(in srgb, var(--accent) 70%, var(--surface));
  }
  .tl-key-done,
  .tl-recent .tl-count-done {
    background: var(--green);
  }
  .tl-recent-open {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    margin-left: auto;
    color: var(--accent);
    font-size: var(--text-sm);
    font-weight: 500;
    text-decoration: none;
  }
  .tl-recent-open:hover {
    text-decoration: underline;
  }
  .tl-recent-open:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
    border-radius: var(--radius-sm);
  }
  .tl-recent {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .tl-recent-sprints,
  .tl-recent-chart,
  .tl-recent-axis {
    position: relative;
    width: 100%;
  }
  .tl-recent-sprints {
    height: 18px;
  }
  .tl-recent-sprint {
    position: absolute;
    top: 0;
    height: 18px;
    overflow: hidden;
    /* All projects' in their project's color (ATM-829); a project's own in the accent */
    border-left: 3px solid var(--project-color, var(--accent));
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--project-color, var(--accent)) 14%, transparent);
    color: var(--text);
  }
  .tl-recent-sprint .tl-bar-label {
    line-height: 18px;
    font-weight: 500;
  }
  .tl-recent-release {
    position: absolute;
    top: 4px;
    transform: translateX(-50%);
    z-index: 1;
  }
  .tl-recent-release .tl-diamond {
    width: 9px;
    height: 9px;
    border: 1px solid var(--surface);
    background: var(--project-color, var(--purple));
  }
  .tl-recent-chart {
    height: 56px;
    border-bottom: 1px solid var(--border);
  }
  .tl-recent-tick {
    position: absolute;
    bottom: -4px;
    height: 3px;
    border-left: 1px solid var(--border);
  }
  .tl-recent-tick.week {
    top: 0;
    bottom: -5px;
    height: auto;
    border-left: 1px dashed color-mix(in srgb, var(--border) 70%, transparent);
  }
  .tl-recent-count {
    position: absolute;
    bottom: 0;
    height: 100%;
    display: flex;
    align-items: flex-end;
    justify-content: center;
    gap: var(--space-1);
  }
  .tl-recent-count .tl-count-started,
  .tl-recent-count .tl-count-done {
    display: block;
    width: 30%;
    max-width: 7px;
    min-height: 0;
    border-radius: var(--radius-sm) var(--radius-sm) 0 0;
  }
  .tl-recent-count:hover .tl-count-started,
  .tl-recent-count:hover .tl-count-done {
    filter: brightness(1.15);
  }
  .tl-recent-axis {
    height: 14px;
    color: var(--text-muted);
    font-size: var(--text-2xs);
    font-variant-numeric: tabular-nums;
  }
  .tl-recent-date {
    position: absolute;
    top: 0;
    padding-left: var(--space-1);
    white-space: nowrap;
  }
  .tl-recent-now {
    right: 0;
    padding-left: 0;
  }
  /* All's rows labeled (ATM-829): each project's key in a column at the left, the strip's lines all after it, so the
     days line up under the sprints */
  .tl-recent.labeled {
    --tl-label-width: 48px;
  }
  .tl-recent.labeled > * {
    width: auto;
    margin-left: var(--tl-label-width);
  }
  .tl-recent-row-label {
    position: absolute;
    left: calc(-1 * var(--tl-label-width));
    width: calc(var(--tl-label-width) - var(--space-3));
    overflow: hidden;
    color: var(--project-color, var(--text-muted));
    font-size: var(--text-2xs);
    font-weight: 700;
    line-height: 18px;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  /* What the columns are: under the axis */
  .tl-recent-legend {
    display: flex;
    gap: var(--space-6);
    color: var(--text-muted);
    font-size: var(--text-2xs);
  }
  .tl-recent-legend > span {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }
</style>
