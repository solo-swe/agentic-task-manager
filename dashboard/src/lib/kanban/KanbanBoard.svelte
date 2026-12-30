<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity';
  import { BACKLOG, sprintSelection } from '../filters';
  import { featureOn } from '../customization';
  import { customization } from '../customization.svelte';
  import { boardColumns, columnCards, columnKey, columnQuery, type BoardColumn } from '../kanban';
  import { pagedGroups, severalSprints, shownFacets, sprintsSelected } from '../list-groups';
  import { dashboard } from '../state.svelte';
  import { listSource } from '../tasks/list-source.svelte';
  import { onScreen } from '../tasks/load-more';
  import { rovingFocus } from '../roving-focus';
  import { phaseColor } from '../theme';
  import KanbanColumns, { type PagedColumn } from './KanbanColumns.svelte';
  import SprintMarker from '../progress/SprintMarker.svelte';
  import ViewsHeld from '../ui/ViewsHeld.svelte';

  const showAllDone = $derived(dashboard.view.kanbanShowAllDone);
  const groupBySprint = $derived(
    dashboard.view.kanbanGroupBySprint && (dashboard.scope.kind === 'all' || dashboard.scope.kind === 'several'),
  );
  const showSkipped = $derived(dashboard.view.kanbanShowSkipped);
  let { asked }: { asked?: boolean } = $props();
  const asking = $derived(dashboard.viewsFit === 'compatible' && (asked ?? dashboard.tab === 'kanban'));
  const facets = $derived(shownFacets(listSource.facets, dashboard.includeArchived));
  const selectedSprints = $derived(
    sprintsSelected(sprintSelection(dashboard.view.filters.sprint, dashboard.sprints), dashboard.sprints),
  );
  const showSprint = $derived(!groupBySprint && severalSprints(facets, selectedSprints));
  const foldEmpty = $derived(dashboard.scope.kind === 'sprint' && dashboard.scope.sprint.state === 'closed');
  const laneColor = (index: number) => (index < 0 ? 'var(--text-muted)' : phaseColor(index));

  const options = $derived({
    showSkipped,
    statusFilter: dashboard.view.filters.status,
    vocab: dashboard.vocab,
    reviews: featureOn(customization.value, 'reviews'),
  });
  const nextUp = $derived(dashboard.projects.find((p) => p.id === dashboard.projectId)?.summary?.next?.[0]?.id ?? null);
  const used = $derived(
    new Set(
      [dashboard.tally?.working, ...(dashboard.includeArchived ? [dashboard.tally?.archived] : [])].flatMap(
        (t) => t?.values.status.map((u) => u.value) ?? [],
      ),
    ),
  );
  const kept = $derived(new Set(facets.flatMap((f) => f.status.values.map((u) => u.value))));
  const columns = $derived(boardColumns(used, kept, options));

  function pagedColumns(defs: BoardColumn[], lane?: string): PagedColumn[] {
    const query = listSource.query;
    return defs.map((def) => {
      const asked = query ? columnQuery(query, def, lane) : null;
      const key = columnKey(def, lane);
      const pages = !asked ? null : (listSource.made(key) ?? (asking ? listSource.pagesOf(key, asked) : null));
      return { ...def, cards: columnCards(pages?.tasks ?? [], def.kind, nextUp), count: pages?.total ?? 0, pages };
    });
  }

  const laneOrder = $derived([...dashboard.sprints.sprints.map((s) => s.id), BACKLOG]);
  const lanes = $derived(
    groupBySprint
      ? pagedGroups(facets, 'sprint', selectedSprints, dashboard.sprints, dashboard.vocab).sort(
          (a, b) => laneOrder.indexOf(a.key) - laneOrder.indexOf(b.key),
        )
      : [],
  );
  const seen = new SvelteSet<string>();
  const laneIndex = (key: string) => dashboard.sprints.sprints.findIndex((s) => s.id === key);
</script>

<div class="kanban" class:grouped={groupBySprint} id="kanban" {@attach rovingFocus('.kanban-card .card-link')}>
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
  {#if dashboard.viewsHeld}
    <ViewsHeld words={dashboard.viewsHeld} />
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
      columns={pagedColumns(columns)}
      {showAllDone}
      {showSprint}
      {foldEmpty}
      onshowall={(all) => (dashboard.view.kanbanShowAllDone = all)}
    />
  {/if}
</div>
