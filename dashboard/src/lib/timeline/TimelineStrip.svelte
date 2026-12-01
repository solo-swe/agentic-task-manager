<script lang="ts">
  // The project's last two weeks on its Overview (docs/timeline-design.md §5, ATM-819, ATM-828): a card with the
  // sprints as thin bars, the releases as markers and the tasks started and done per day as paired columns on a dated
  // axis, as atm answers the Timeline's route for the window (ATM-816). Its header sums the two weeks and links to the
  // Timeline at that window.
  import { onDestroy, untrack } from 'svelte';
  import type { Validators } from '../api/http';
  import { loadTimeline } from '../api/timeline';
  import { latest } from '../latest';
  import { currentAddress, navigate } from '../navigation';
  import {
    isTaskCount,
    RECENT_DAYS,
    recentWindow,
    releaseText,
    sprintText,
    taskCountText,
    withTimelineWindow,
    type Timeline,
    type TimelineTaskCount,
  } from '../project-timeline';
  import { projectPage } from '../tabs';
  import Icon from '../ui/Icon.svelte';

  let { project }: { project: string } = $props();

  const DAY = 86_400_000;

  // Now, to the minute: the window moves with it
  let clock = $state(Date.now());
  const ticker = setInterval(() => (clock = Date.now()), 60_000);
  onDestroy(() => clearInterval(ticker));
  const win = $derived(recentWindow(clock));
  const span = $derived(win.end - win.start);
  /** A time's place across the strip, in percent, kept inside it */
  const pos = (t: number) => Math.min(100, Math.max(0, ((t - win.start) / span) * 100));
  const iso = (t: number) => new Date(t).toISOString().replace('.000Z', 'Z');

  let timeline = $state.raw<Timeline | null>(null);
  let problem = $state<string | null>(null);
  let validators: Validators | undefined;
  let asked = '';
  const loads = latest();
  async function load() {
    const [from, to] = [iso(win.start), iso(win.end)];
    const key = JSON.stringify([project, from, to]);
    if (key !== asked) validators = undefined;
    asked = key;
    const ask = loads.ask();
    try {
      const result = await loadTimeline(project, from, to, 'day', undefined, validators);
      if (!ask.current()) return;
      problem = null;
      if (!result.unchanged) [timeline, validators] = [result.timeline, result.validators];
    } catch (e) {
      if (ask.current()) problem = (e as Error).message;
    } finally {
      ask.done();
    }
  }
  // Asked again when the project or the minute changes (a 304 while nothing did)
  const requestKey = $derived(JSON.stringify([project, win.start]));
  $effect(() => {
    void requestKey;
    untrack(() => void load());
  });

  const at = (iso: string) => Date.parse(iso);
  const now = $derived(clock);
  // What happened: a planned sprint or release, which starts at now or later, isn't in the last two weeks
  const sprints = $derived(
    (timeline?.sprints ?? [])
      .filter((s) => at(s.start) < win.end)
      .map((s) => {
        const [start, end] = [at(s.start), s.end ? at(s.end) : now];
        return { sprint: s, left: pos(start), width: Math.max(0.5, pos(end) - pos(start)), text: sprintText(s, now) };
      }),
  );
  const releases = $derived(
    (timeline?.releases ?? [])
      .filter((r) => at(r.at) <= win.end && at(r.at) >= win.start)
      .map((r) => ({ release: r, left: pos(at(r.at)), text: releaseText(r, now) })),
  );
  const counts = $derived.by(() => {
    const days = (timeline?.tasks ?? []).filter((t): t is TimelineTaskCount => isTaskCount(t));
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
    counts.reduce((sum, c) => ({ started: sum.started + c.count.started, done: sum.done + c.count.done }), {
      started: 0,
      done: 0,
    }),
  );
  const label = $derived(
    `The last ${RECENT_DAYS} days: ${totals.started} tasks started, ${totals.done} done` +
      `${sprints.length ? `, sprint ${sprints.at(-1)!.sprint.name}` : ''}` +
      `${releases.length ? `, ${releases.length} release${releases.length === 1 ? '' : 's'}` : ''}`,
  );

  const timelineAddress = $derived(withTimelineWindow(projectPage(currentAddress(), 'timeline'), win));
  /** The link clicked: the Timeline in place; ⌘ or Ctrl the link's own way (a tab of its own) */
  function open(e: MouseEvent) {
    if (e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    e.preventDefault();
    navigate(timelineAddress);
  }
</script>

<section class="project-card tl-recent-card" id="project-timeline" aria-labelledby="project-timeline-title">
  <header class="tl-recent-head">
    <h3 class="menu-label project-card-title" id="project-timeline-title">The last {RECENT_DAYS} days</h3>
    {#if timeline && !problem}
      <span class="tl-recent-summary" id="tl-recent-summary">
        <span class="tl-key tl-key-started" aria-hidden="true"></span>{totals.started} started
        <span class="tl-key tl-key-done" aria-hidden="true"></span>{totals.done} done
      </span>
    {/if}
    <a class="tl-recent-open" id="overview-timeline" href={timelineAddress} onclick={open}
      >Open the Timeline<Icon name="chevron-right" size={14} /></a
    >
  </header>
  {#if problem}
    <p class="muted tl-problem">The timeline couldn’t be read: {problem}</p>
  {:else}
    <div class="tl-recent" id="tl-recent" role="img" aria-label={label} aria-busy={!timeline}>
      <div class="tl-recent-sprints">
        {#each sprints as s (s.sprint.id)}
          <span
            class="tl-recent-sprint"
            data-sprint={s.sprint.id}
            style:left="{s.left}%"
            style:width="{s.width}%"
            title={s.text}><span class="tl-bar-label">{s.sprint.name}</span></span
          >
        {/each}
        {#each releases as r (r.release.id + r.release.at)}
          <span class="tl-recent-release" data-release={r.release.name} style:left="{r.left}%" title={r.text}
            ><span class="tl-diamond"></span></span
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
    </div>
  {/if}
</section>
