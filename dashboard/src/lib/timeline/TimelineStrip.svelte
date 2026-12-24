<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import type { Validators } from '../api/http';
  import { loadTimeline } from '../api/timeline';
  import { latest } from '../latest';
  import { currentAddress, navigate } from '../navigation';
  import { isTaskCount, recentWindow, releaseText, sprintText, withTimelineWindow } from '../project-timeline';
  import type { TaskCount, TaskEvent, Timeline } from '$generated/api';
  import { projectPage } from '../tabs';
  import RecentStrip from './RecentStrip.svelte';

  let { project }: { project: string } = $props();

  let clock = $state(Date.now());
  const ticker = setInterval(() => (clock = Date.now()), 60_000);
  onDestroy(() => clearInterval(ticker));
  const win = $derived(recentWindow(clock));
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
  const requestKey = $derived(JSON.stringify([project, win.start]));
  $effect(() => {
    void requestKey;
    untrack(() => void load());
  });

  const at = (iso: string) => Date.parse(iso);
  const now = $derived(clock);
  const sprints = $derived(
    (timeline?.sprints ?? [])
      .filter((s) => at(s.start) < win.end)
      .map((s) => ({ key: s.id, sprint: s, row: 0, text: sprintText(s, now) })),
  );
  const releases = $derived(
    (timeline?.releases ?? [])
      .filter((r) => at(r.at) <= win.end && at(r.at) >= win.start)
      .map((r) => ({ key: r.id + r.at, release: r, row: 0, text: releaseText(r, now) })),
  );
  const days = $derived(
    ((timeline?.tasks ?? []) as (TaskEvent | TaskCount)[]).filter((t): t is TaskCount => isTaskCount(t)),
  );

  const href = $derived(withTimelineWindow(projectPage(currentAddress(), 'timeline'), win));
</script>

<RecentStrip
  {win}
  {now}
  loaded={!!timeline}
  {problem}
  {sprints}
  {releases}
  {days}
  {href}
  onopen={() => navigate(href)}
  ids={{ card: 'project-timeline', chart: 'tl-recent', summary: 'tl-recent-summary', open: 'overview-timeline' }}
/>
