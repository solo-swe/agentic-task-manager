<script lang="ts">
  // All projects' last two weeks on their Overview (ATM-829, docs/timeline-design.md §5): each project shown asked for
  // its two weeks (atm's Timeline route, the tasks per day, ATM-816; a 304 while nothing changed), drawn by
  // RecentStrip: the tasks started and done per day summed, each project's sprints and releases on a row of its own in
  // its color (ATM-795). Its link opens All projects' Timeline at that window, with the same projects shown.
  import { onDestroy, untrack } from 'svelte';
  import { addressParams, formatAddress } from '../address';
  import type { Validators } from '../api/http';
  import { loadTimeline } from '../api/timeline';
  import { latest } from '../latest';
  import type { ProjectEntry } from '../load';
  import { currentAddress, navigate } from '../navigation';
  import { projectColor, projectColors } from '../project-colors';
  import {
    isTaskCount,
    recentWindow,
    releaseText,
    sprintText,
    withTimelineWindow,
    type Timeline,
    type TimelineTaskCount,
  } from '../project-timeline';
  import { dashboard } from '../state.svelte';
  import RecentStrip, { type StripRelease, type StripSprint } from './RecentStrip.svelte';

  let { projects }: { projects: readonly ProjectEntry[] } = $props();

  // Now, to the minute: the window moves with it
  let clock = $state(Date.now());
  const ticker = setInterval(() => (clock = Date.now()), 60_000);
  onDestroy(() => clearInterval(ticker));
  const win = $derived(recentWindow(clock));
  const iso = (t: number) => new Date(t).toISOString().replace('.000Z', 'Z');

  /** Each project's answer, by its ID; kept across a minute's asking again */
  let timelines = $state.raw<Record<string, Timeline>>({});
  let problem = $state<string | null>(null);
  let loaded = $state(false);
  /** Each project's stamps, for a 304 (not drawn: no state) */
  let validators: Record<string, Validators> = {};
  let asked = '';
  const loads = latest();
  async function load(ids: string[]) {
    const [from, to] = [iso(win.start), iso(win.end)];
    const key = JSON.stringify([from, to]);
    if (key !== asked) validators = {};
    asked = key;
    const ask = loads.ask();
    // Each project on its own (ATM-1039): one that can't be read now (a remote project whose machine is away) keeps
    // its last answer, the others drawn; only none read is a problem
    const answers = await Promise.allSettled(
      ids.map((id) => loadTimeline(id, from, to, 'day', undefined, validators[id])),
    );
    if (!ask.current()) return ask.done();
    const next: Record<string, Timeline> = {};
    let failed: string | null = null;
    for (const [i, answer] of answers.entries()) {
      const id = ids[i];
      if (answer.status === 'rejected') {
        failed ??= (answer.reason as Error).message;
        if (timelines[id]) next[id] = timelines[id];
      } else if (answer.value.unchanged) {
        if (timelines[id]) next[id] = timelines[id];
      } else {
        next[id] = answer.value.timeline;
        validators[id] = answer.value.validators;
      }
    }
    // None read: why, and what was drawn stays
    if (ids.length > 0 && answers.every((a) => a.status === 'rejected')) problem = failed;
    else [timelines, problem, loaded] = [next, null, true];
    ask.done();
  }
  // Asked again when the projects shown or the minute change
  const ids = $derived(projects.filter((p) => !p.missing).map((p) => p.id));
  const requestKey = $derived(JSON.stringify([ids, win.start]));
  $effect(() => {
    void requestKey;
    untrack(() => void load(ids));
  });

  const at = (iso: string) => Date.parse(iso);
  const now = $derived(clock);
  const colors = $derived(
    projectColors(
      dashboard.projects.map((p) => p.id),
      dashboard.projectColorPicks,
    ),
  );
  /** Each project with something in the two weeks, a row each, in the page's order */
  const placed = $derived.by(() => {
    const sprints: StripSprint[] = [];
    const releases: StripRelease[] = [];
    const labels: { row: number; label: string; color: string }[] = [];
    let row = 0;
    for (const project of projects) {
      const timeline = timelines[project.id];
      if (!timeline) continue;
      const name = project.summary?.key || project.name;
      const color = projectColor(colors.get(project.id) ?? 0);
      // What happened: a planned sprint or release, which starts at now or later, isn't in the last two weeks
      const own = timeline.sprints.filter((s) => at(s.start) < win.end);
      const made = timeline.releases.filter((r) => at(r.at) <= win.end && at(r.at) >= win.start);
      if (!own.length && !made.length) continue;
      for (const s of own)
        sprints.push({ key: `${project.id}:${s.id}`, sprint: s, row, color, text: `${name} · ${sprintText(s, now)}` });
      for (const r of made)
        releases.push({
          key: `${project.id}:${r.id}${r.at}`,
          release: r,
          row,
          color,
          text: `${name} · ${releaseText(r, now)}`,
        });
      labels.push({ row, label: name, color });
      row += 1;
    }
    return { sprints, releases, labels };
  });
  /** The tasks started and done each day, summed over the projects shown */
  const days = $derived.by(() => {
    const byDay: Record<string, TimelineTaskCount> = {};
    for (const id of ids)
      for (const t of timelines[id]?.tasks ?? []) {
        if (!isTaskCount(t)) continue;
        const sum = byDay[t.start] ?? { start: t.start, started: 0, done: 0 };
        byDay[t.start] = { start: t.start, started: sum.started + t.started, done: sum.done + t.done };
      }
    return Object.values(byDay).sort((a, b) => at(a.start) - at(b.start));
  });

  /** All projects' Timeline at the two weeks, with the projects the page shows (its `?hide=`) */
  const href = $derived.by(() => {
    void [win, projects];
    const params = addressParams(currentAddress());
    params.delete('project');
    params.set('overview', '');
    params.set('view', 'timeline');
    return withTimelineWindow(formatAddress(params), win);
  });
</script>

<RecentStrip
  {win}
  {now}
  {loaded}
  {problem}
  sprints={placed.sprints}
  releases={placed.releases}
  rowLabels={placed.labels}
  {days}
  {href}
  onopen={() => navigate(href)}
  ids={{ card: 'all-recent', chart: 'all-recent-chart', summary: 'all-recent-summary', open: 'all-overview-timeline' }}
  countSprints
  cardClass="tl-all-recent-card"
/>
