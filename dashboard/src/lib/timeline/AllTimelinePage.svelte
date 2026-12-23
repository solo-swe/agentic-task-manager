<script lang="ts">
  // All projects' Timeline, a tab of its own (docs/timeline-design.md §3, ATM-818, ATM-827): a lane per project in
  // its color (ATM-795) with its sprints and releases only, under a burndown of the projects shown (their open tasks
  // summed, from their summaries, as the Progress tab draws it). The project filter (ATM-796) chooses the projects; a
  // project's name opens its own Timeline at the same window. The frame (TimelineFrame) has the window and moving in
  // time.
  import type { Snippet } from 'svelte';
  import { loadWorkspaceTimeline, remoteWorkspaces } from '../remote-views';
  import type { Validators } from '../api/http';
  import type { ProjectEntry } from '../load';
  import { currentAddress, navigate } from '../navigation';
  import { overviewBurndown } from '../overview-data';
  import { projectColor, projectColors } from '../project-colors';
  import {
    burndownPath,
    keepingWindow,
    packRows,
    releaseText,
    shownNames,
    sprintText,
    type TimelineView,
  } from '../project-timeline';
  import type { Bucket, ProjectsTimeline } from '$generated/api';
  import { sprintBoardAddress } from '../sprint-param';
  import { dashboard } from '../state.svelte';
  import { projectPage } from '../tabs';
  import TimelineFrame from './TimelineFrame.svelte';

  let { projects }: { projects: readonly ProjectEntry[] } = $props();

  const HOUR = 3_600_000;
  const at = (iso: string) => Date.parse(iso);

  // The projects' open tasks, day by day, summed: all of it, so a pan never asks for more
  const burndown = $derived(overviewBurndown(projects, dashboard.loadedAt).points);
  /** The first day with figures (All starts there) */
  const earliest = $derived(burndown[0]?.t ?? null);
  const colors = $derived(
    projectColors(
      dashboard.projects.map((p) => p.id),
      dashboard.projectColorPicks,
    ),
  );

  // The machines' workspaces of the remote projects shown, each asked its own lanes (ATM-1041)
  const places = $derived(remoteWorkspaces(projects));

  async function read(from: string, to: string, _bucket: Bucket | null, since?: Validators) {
    const result = await loadWorkspaceTimeline(from, to, places, since);
    return result.unchanged
      ? result
      : { unchanged: false as const, data: result.timeline, validators: result.validators };
  }

  /** Each project shown, in the page's order, with its sprints and releases placed: once per answer (and per minute,
   * for what runs to now, and per choice of projects), kept, so the lanes and whether the window is empty share it */
  let kept: {
    data: ProjectsTimeline | null;
    now: number;
    projects: readonly ProjectEntry[];
    colors: Map<string, number>;
    lanes: ReturnType<typeof layOut>;
  } | null = null;
  function laid(view: TimelineView<ProjectsTimeline>) {
    const { data, now } = view;
    if (kept?.data !== data || kept.now !== now || kept.projects !== projects || kept.colors !== colors)
      kept = { data, now, projects, colors, lanes: layOut(view) };
    return kept.lanes;
  }
  function layOut(view: TimelineView<ProjectsTimeline>) {
    const { data, now, hours } = view;
    const answered = new Map((data?.projects ?? []).map((p) => [p.id, p]));
    return projects.map((project) => {
      const timeline = answered.get(project.id);
      const sprints = packRows(timeline?.sprints ?? [], (s) => [at(s.start), s.end ? at(s.end) : now], 3).map(
        ({ item, row }) => {
          const [start, end] = [at(item.start), item.end ? at(item.end) : now];
          return { sprint: item, row, start, end, t: hours(start), e: hours(end), text: sprintText(item, now) };
        },
      );
      const releases = (timeline?.releases ?? []).map((release) => ({
        release,
        time: at(release.at),
        t: hours(at(release.at)),
        text: releaseText(release, now),
      }));
      return {
        project,
        name: timeline?.name ?? project.name,
        color: projectColor(colors.get(project.id) ?? 0),
        sprints,
        rows: Math.max(1, ...sprints.map((s) => s.row + 1)),
        releases,
        sprintOf: (release: string) => timeline?.sprints.find((s) => s.release === release)?.id,
      };
    });
  }

  /** The burndown's line over atm's answer: its path, the most open tasks in it (the lane's top), and the count now */
  function line(view: TimelineView<ProjectsTimeline>) {
    const data = view.data;
    if (!data) return null;
    const [from, to] = [at(data.from), at(data.to)];
    // A point before the answer starts it at its left edge
    const before = burndown.filter((p) => p.t <= from).at(-1);
    const inside = burndown.filter((p) => p.t > from && p.t <= to);
    const points = before ? [{ ...before, t: from }, ...inside] : inside;
    if (!points.length) return null;
    const top = Math.max(1, ...points.map((p) => p.remaining));
    return {
      path: burndownPath(points, from, top),
      cover: (Math.max(HOUR, to - from) / HOUR).toFixed(4),
      top,
      open: burndown.at(-1)?.remaining ?? 0,
    };
  }

  function isEmpty(_: ProjectsTimeline, view: TimelineView<ProjectsTimeline>) {
    const { shown } = view;
    return laid(view).every(
      (lane) => !lane.sprints.some((s) => shown(s.start, s.end)) && !lane.releases.some((r) => shown(r.time)),
    );
  }

  // Clicks open the project's own pages, the window kept for its Timeline
  const openTimeline = (id: string) =>
    navigate(keepingWindow(projectPage(dashboard.projectAddress(id), 'timeline'), currentAddress()));
  const openSprint = (id: string, sprint: string) => navigate(sprintBoardAddress(dashboard.projectAddress(id), sprint));
  function openRelease(id: string, sprint: string | undefined) {
    const address = dashboard.projectAddress(id);
    navigate(sprint ? sprintBoardAddress(address, sprint) : projectPage(address, 'progress'));
  }
</script>

<TimelineFrame scope="all" {earliest} bucketed={false} {read} {isEmpty} {lanes} {hint} />

{#snippet hint()}
  Drag the lanes to move in time &middot; Ctrl/&#8984; + scroll to zoom &middot; a project's name opens its own timeline
{/snippet}

{#snippet lanes(view: TimelineView<ProjectsTimeline>, strip: Snippet<[Snippet]>, backdrop: Snippet)}
  {@const all = laid(view)}
  {@const shown = view.shown}
  {@const burn = line(view)}
  <div class="tl-label" id="tl-label-burndown">Open tasks</div>
  <div class="tl-track" data-lane="burndown" role="group" aria-labelledby="tl-label-burndown">
    {@render backdrop()}
    {@render strip(burndownLine)}
    {#if burn}<span class="tl-burndown-top" aria-hidden="true">{burn.top}</span>{/if}
  </div>
  {#snippet burndownLine()}
    {#if burn}
      <svg
        class="tl-burndown"
        id="timeline-burndown"
        viewBox="0 0 {burn.cover} 1"
        preserveAspectRatio="none"
        role="img"
        aria-label="Open tasks in the projects shown: {burn.open} now"
        ><title>Open tasks in the projects shown: {burn.open} now, at most {burn.top} in this stretch</title><path
          d={burn.path}
        /></svg
      >
    {/if}
  {/snippet}

  {#each all as lane (lane.project.id)}
    {@const named = shownNames(
      lane.releases.map((r) => r.time),
      view.span,
      view.trackPx,
    )}
    <div class="tl-label tl-project-label" style:--project-color={lane.color}>
      <button
        class="tl-project-name"
        id="tl-label-{lane.project.id}"
        data-project={lane.project.id}
        title="Open {lane.project.name}'s timeline"
        onclick={() => openTimeline(lane.project.id)}>{lane.name}</button
      >
    </div>
    <div
      class="tl-track tl-project"
      data-lane="project"
      data-project={lane.project.id}
      role="group"
      aria-labelledby="tl-label-{lane.project.id}"
      style:--rows={lane.rows}
      style:--project-color={lane.color}
    >
      {@render backdrop()}
      {@render strip(projectEvents)}
    </div>
    {#snippet projectEvents()}
      {#each lane.sprints as s (s.sprint.id)}
        <button
          class="tl-bar tl-span tl-sprint"
          class:planned={s.sprint.state === 'planned'}
          class:going={s.sprint.state === 'active'}
          data-sprint={s.sprint.id}
          style:--t={s.t}
          style:--e={s.e}
          style:--row={s.row}
          title="{lane.name} · {s.text}"
          aria-label="{lane.name} · {s.text}"
          tabindex={shown(s.start, s.end) ? 0 : -1}
          aria-hidden={shown(s.start, s.end) ? undefined : 'true'}
          onclick={() => openSprint(lane.project.id, s.sprint.id)}
          ><span class="tl-bar-label">{s.sprint.name}</span></button
        >
      {/each}
      {#each lane.releases as r, i (r.release.id + r.release.at)}
        <button
          class="tl-release tl-at"
          class:planned={r.release.planned}
          data-release={r.release.name}
          style:--t={r.t}
          title="{lane.name} · {r.text}"
          aria-label="{lane.name} · {r.text}"
          tabindex={shown(r.time) ? 0 : -1}
          aria-hidden={shown(r.time) ? undefined : 'true'}
          onclick={() => openRelease(lane.project.id, lane.sprintOf(r.release.name))}
          ><span class="tl-diamond"></span>{#if named.has(i)}<span class="tl-release-name">{r.release.name}</span
            >{/if}</button
        >
      {/each}
    {/snippet}
  {/each}
{/snippet}

<style>
  /* ATM-1144: from app.css. All projects' Timeline (ATM-818): the open tasks summed on top, then a lane per project in
     its color (ATM-795), its sprints in rows and its releases under them; the bars, sprints and releases themselves are
     drawn as a project's are (app.css) */
  .tl-track[data-lane='burndown'] {
    height: 72px;
  }
  .tl-burndown {
    position: absolute;
    top: 6px;
    left: 0;
    width: 100%;
    height: calc(100% - 8px);
    overflow: visible;
    pointer-events: none;
  }
  .tl-burndown path {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2;
    vector-effect: non-scaling-stroke;
  }
  .tl-burndown-top {
    position: absolute;
    top: 0;
    left: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-2xs);
    pointer-events: none;
    z-index: 4;
  }
  .tl-track.tl-project {
    height: calc(var(--rows) * 26px + 42px);
  }
  .tl-project .tl-sprint {
    border-color: var(--project-color);
    background: color-mix(in srgb, var(--project-color) 22%, var(--surface));
  }
  .tl-project .tl-sprint.planned {
    background: transparent;
  }
  .tl-project .tl-release {
    top: auto;
    bottom: 2px;
    color: var(--project-color);
  }
  .tl-project .tl-diamond {
    background: var(--project-color);
  }
  .tl-project .tl-release.planned .tl-diamond {
    background: transparent;
    border-color: var(--project-color);
  }
  .tl-project-label {
    display: flex;
    min-width: 0;
    border-left: 3px solid var(--project-color);
    padding-left: var(--space-3);
  }
  .tl-project-name {
    overflow: hidden;
    padding: 0;
    border: 0;
    background: none;
    color: var(--text);
    font: inherit;
    font-weight: 600;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }
  .tl-project-name:hover {
    color: var(--accent);
    text-decoration: underline;
  }
</style>
