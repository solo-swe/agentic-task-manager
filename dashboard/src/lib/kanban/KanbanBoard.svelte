<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity';
  import { BACKLOG, sprintSelection } from '../filters';
  import { featureOn } from '../customization';
  import { customization } from '../customization.svelte';
  import {
    boardColumns,
    buildBoard,
    buildLanes,
    columnCards,
    columnQuery,
    type BoardColumn,
    type KanbanColumn,
  } from '../kanban';
  import { pagedGroups, severalSprints, shownFacets, sprintsSelected } from '../list-groups';
  import { dashboard } from '../state.svelte';
  import { listSource } from '../tasks/list-source.svelte';
  import { onScreen } from '../tasks/load-more';
  import { phaseColor } from '../theme';
  import KanbanColumns, { type PagedColumn } from './KanbanColumns.svelte';
  import SprintMarker from '../progress/SprintMarker.svelte';

  // The board loads only what it shows (ATM-1236): each column asks atm for its own query (the filters on, its status,
  // its order), a page at a time, more as it scrolls, its count atm's; grouped by sprint, each lane's columns are asked
  // once the lane is on screen. A change atm tells of (a card moved) asks every column shown again. The source is
  // driven by the view panel (shell/ViewPanel.svelte).
  const showAllDone = $derived(dashboard.view.kanbanShowAllDone);
  // Both options are part of the project's saved view (dashboard state); the scope bar holds them (T-323), and
  // grouping applies only where the board shows more than one sprint
  const groupBySprint = $derived(
    dashboard.view.kanbanGroupBySprint && (dashboard.scope.kind === 'all' || dashboard.scope.kind === 'several'),
  );
  const showSkipped = $derived(dashboard.view.kanbanShowSkipped);
  // Where a page can't show what the loaded tasks do yet (`dashboard.pagedViews`: the inbox's items, a remote
  // project, phases, worktrees), the loaded tasks; pages are asked for only while the board is the tab shown
  const paged = $derived(dashboard.pagedViews);
  // Pages are asked for only while the board is shown: its tab, or `asked` where a page shows it as its own (the
  // inbox's, ATM-1240)
  let { asked }: { asked?: boolean } = $props();
  const asking = $derived(paged && (asked ?? dashboard.tab === 'kanban'));
  const facets = $derived(shownFacets(listSource.facets, dashboard.includeArchived));
  const selectedSprints = $derived(
    sprintsSelected(sprintSelection(dashboard.view.filters.sprint, dashboard.sprints), dashboard.sprints),
  );
  // Cards name their sprint only when the board shows more than one (SR-7.3); a lane names its own
  const showSprint = $derived(
    !groupBySprint &&
      (paged
        ? severalSprints(facets, selectedSprints)
        : new Set(dashboard.filtered.map((t) => dashboard.sprints.sprintOf(t) ?? BACKLOG)).size > 1),
  );
  // A closed sprint's board is mostly Done (T-323): its empty columns fold so the cards get the width
  const foldEmpty = $derived(dashboard.scope.kind === 'sprint' && dashboard.scope.sprint.state === 'closed');
  const laneColor = (index: number) => (index < 0 ? 'var(--text-muted)' : phaseColor(index));

  const options = $derived({
    showSkipped,
    statusFilter: dashboard.view.filters.status,
    vocab: dashboard.vocab,
    sprints: dashboard.sprints,
    reviews: featureOn(customization.value, 'reviews'),
  });
  // Next up is atm's own answer (T-321): the open project's summary, which every poll reloads with the tasks
  const nextUp = $derived(dashboard.projects.find((p) => p.id === dashboard.projectId)?.summary?.next?.[0]?.id ?? null);
  // The statuses some task has (the tally's), and those the filters keep but the status filter (its facet's)
  const used = $derived(
    new Set(
      [dashboard.tally?.working, ...(dashboard.includeArchived ? [dashboard.tally?.archived] : [])].flatMap(
        (t) => t?.values.status.map((u) => u.value) ?? [],
      ),
    ),
  );
  const kept = $derived(new Set(facets.flatMap((f) => f.status.values.map((u) => u.value))));
  const columns = $derived(boardColumns(used, kept, options));

  /** The columns of the board (a lane's, `lane` its sprint), each with its pages, its cards and its count */
  function pagedColumns(defs: BoardColumn[], lane?: string): PagedColumn[] {
    const query = listSource.query;
    return defs.map((def) => {
      const asked = query ? columnQuery(query, def, lane) : null;
      const key = `board:${lane ?? ''}:${def.id}`;
      // The pages it has first, so that a switch of tab, which only changes `asking`, doesn't draw the board again;
      // hidden, it asks for none
      const pages = !asked ? null : (listSource.made(key) ?? (asking ? listSource.pagesOf(key, asked) : null));
      return { ...def, cards: columnCards(pages?.tasks ?? [], def.kind, nextUp), count: pages?.total ?? 0, pages };
    });
  }

  /** The loaded tasks' columns, as the paged board draws them: every card loaded */
  const whole = (columns: KanbanColumn[]): PagedColumn[] =>
    columns.map((c) => ({ ...c, count: c.cards.length, pages: null }));
  const loadedOptions = $derived({ ...options, nextUp });
  const loadedBoard = $derived(
    paged || groupBySprint ? [] : whole(buildBoard(dashboard.filtered, dashboard.tasks, loadedOptions)),
  );
  const loadedLanes = $derived(
    paged || !groupBySprint ? [] : buildLanes(dashboard.filtered, dashboard.tasks, loadedOptions),
  );

  // The lanes: the sprints holding tasks the filters keep, in the project's order, the backlog last (FR-3.7, SR-7.3)
  const laneOrder = $derived([...dashboard.sprints.sprints.map((s) => s.id), BACKLOG]);
  const lanes = $derived(
    groupBySprint && paged
      ? pagedGroups(facets, 'sprint', selectedSprints, dashboard.sprints, dashboard.vocab).sort(
          (a, b) => laneOrder.indexOf(a.key) - laneOrder.indexOf(b.key),
        )
      : [],
  );
  // Lanes on screen, whose columns are asked for
  const seen = new SvelteSet<string>();
  const laneIndex = (key: string) => dashboard.sprints.sprints.findIndex((s) => s.id === key);
</script>

<div class="kanban" class:grouped={groupBySprint} id="kanban">
  {#if dashboard.scope.kind === 'none'}
    <!-- Without sprints there is no scope bar to hold the option -->
    <div class="kanban-toolbar">
      <label class="kanban-option"
        ><input
          type="checkbox"
          id="kanban-show-skipped"
          checked={showSkipped}
          onchange={(e) => (dashboard.view.kanbanShowSkipped = e.currentTarget.checked)}
        /> Show skipped</label
      >
    </div>
  {/if}
  {#if groupBySprint && !paged}
    {#each loadedLanes as lane (lane.key)}
      {@const color = laneColor(lane.index)}
      <div class="kanban-lane" data-sprint={lane.key}>
        <div class="kanban-lane-header">
          <span class="phase-badge" style="background:color-mix(in srgb, {color} 12.5%, transparent);color:{color}"
            ><SprintMarker state={dashboard.sprints.sprints[lane.index]?.state} />{lane.key === BACKLOG
              ? 'Backlog'
              : lane.key}</span
          >
          <span class="kanban-lane-progress">{lane.done}/{lane.total} done</span>
        </div>
        <KanbanColumns
          columns={whole(lane.columns)}
          {showAllDone}
          onshowall={(all) => (dashboard.view.kanbanShowAllDone = all)}
        />
      </div>
    {/each}
  {:else if groupBySprint}
    {#each lanes as lane (lane.key)}
      {@const index = laneIndex(lane.key)}
      {@const color = laneColor(index)}
      {@const laneColumns = seen.has(lane.key) ? pagedColumns(columns, lane.key) : []}
      {@const done = laneColumns.filter((c) => c.kind === 'done').reduce((n, c) => n + c.count, 0)}
      <div class="kanban-lane" data-sprint={lane.key} use:onScreen={() => seen.add(lane.key)}>
        <div class="kanban-lane-header">
          <span class="phase-badge" style="background:color-mix(in srgb, {color} 12.5%, transparent);color:{color}"
            ><SprintMarker state={dashboard.sprints.sprints[index]?.state} />{lane.key === BACKLOG
              ? 'Backlog'
              : lane.key}</span
          >
          <span class="kanban-lane-progress">{done}/{lane.count} done</span>
        </div>
        <KanbanColumns
          columns={laneColumns}
          {showAllDone}
          onshowall={(all) => (dashboard.view.kanbanShowAllDone = all)}
        />
      </div>
    {/each}
  {:else}
    <KanbanColumns
      columns={paged ? pagedColumns(columns) : loadedBoard}
      {showAllDone}
      {showSprint}
      {foldEmpty}
      onshowall={(all) => (dashboard.view.kanbanShowAllDone = all)}
    />
  {/if}
</div>
