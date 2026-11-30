<script lang="ts">
  // The All projects board (T-259, docs/all-projects-kanban-proposal.md §3): what's happening now, everywhere. Cards
  // like a project's Kanban cards, each with its project's chip; a card opens the task's details over the board
  // (T-411), the chip the project, "+ N more" the project's Kanban. Grouped by project, a lane per project instead of the chips.
  import { allBoard, allBoardLanes, type AllBoardCard, type AllBoardColumn } from '../allboard';
  import { boardSearch } from './board-search.svelte';
  import { shortAgent } from '../claims';
  import { formatAgo } from '../format';
  import type { ProjectEntry } from '../load';
  import { dashboard } from '../state.svelte';
  import { kindStyle, priorityStyle, typeStyle } from '../theme';
  import { DEFAULT_VOCABULARY, priorityRank } from '../vocab';
  import { waitText } from '../waiting';
  import KanbanScroll from '../kanban/KanbanScroll.svelte';
  import ProjectLogo from '../ui/ProjectLogo.svelte';
  import ProjectColorLegend from './ProjectColorLegend.svelte';
  import { projectColor, projectColors } from '../project-colors';
  import TaskKey from '../ui/TaskKey.svelte';
  import { shortId } from '../keys';
  import { followInPlace } from '../new-tab-clicks';
  import { withTask } from '../routes';

  let { projects }: { projects: ProjectEntry[] } = $props();

  // The search (T-261, board-search.svelte.ts)
  const search = boardSearch(() => projects);
  const match = $derived(search.match);
  // The active sprints' board or the whole one (T-340)
  const scope = $derived(dashboard.boardScope);

  // Grouped by project (T-260): a lane per project with something on the board, the most recently active first
  const columns = $derived(dashboard.boardGroupByProject ? [] : allBoard(projects, undefined, match, scope));
  const lanes = $derived(dashboard.boardGroupByProject ? allBoardLanes(projects, undefined, match, scope) : []);
  // Each project's colour (ATM-795): its cards' mark, its chip's monogram and its legend's swatch, one per project on
  // the board, distinct while the palette goes round (lib/project-colors.ts)
  const onBoard = $derived.by(() => {
    const shownColumns = dashboard.boardGroupByProject ? lanes.flatMap((l) => l.columns) : columns;
    const ids = shownColumns.flatMap((column) => [
      ...column.cards.map((item) => item.project.id),
      ...column.more.map((more) => more.project.id),
    ]);
    return projects.filter((p) => ids.includes(p.id));
  });
  const colors = $derived(
    projectColors(
      onBoard.map((p) => p.id),
      dashboard.projectColorPicks,
    ),
  );
  const colorOf = (id: string) => projectColor(colors.get(id) ?? 0);
  const KINDS = { todo: 'todo', active: 'active', review: 'review', blocked: 'blocked', done: 'done' } as const;
  const LABELS_SHOWN = 2;

  /** The card's last line, by column: who works on it, how long it waits, or when it was finished */
  function status({ card }: AllBoardCard, column: string): string | null {
    if (column === 'active' && card.by)
      return [shortAgent(card.by), card.since && formatAgo(card.since, dashboard.loadedAt)].filter(Boolean).join(' · ');
    if (column === 'review')
      return waitText({ on: 'reviewer', since: card.since ?? undefined }, 'review', dashboard.loadedAt);
    if (column === 'blocked') {
      const on = card.waiting_on === 'user' || card.waiting_on === 'agent' ? card.waiting_on : 'unknown';
      const questions = Array.from({ length: card.questions ?? 0 }, () => '');
      return waitText({ on, since: card.since ?? undefined, questions }, 'blocked', dashboard.loadedAt);
    }
    if (column === 'done' && card.completed_at) return `Done ${formatAgo(card.completed_at, dashboard.loadedAt)}`;
    // To do, but not for the loop now (T-349): waiting on dependencies, or done with you
    // With task keys, by the keys the summary gives (T-549)
    if (column === 'todo' && card.waiting_for?.length)
      return `Waits on ${(card.waiting_for_labels ?? card.waiting_for.map(shortId)).join(', ')}`;
    if (column === 'todo' && card.with_user) return 'With you';
    return null;
  }

  /** The task's details over the board, which stays (T-411); the chip opens the project */
  function open(item: AllBoardCard) {
    void dashboard.openOnBoard(item.project.id, item.card.id);
  }
</script>

<!-- The five columns, of every project or of one project's lane (no chips there: the lane says whose they are) -->
{#snippet boardColumns(columns: AllBoardColumn[], lane: boolean)}
  {#each columns as column (column.id)}
    <!-- Searching: how many of the column's cards match -->
    {@const count = match ? `${column.cards.length} of ${column.total}` : String(column.total)}
    <section class="kanban-column" data-status={column.id} aria-label="{column.label} ({count})">
      <header class="kanban-column-header">
        <span class="kanban-column-title" style:--column-color={kindStyle(KINDS[column.id]).color}>{column.label}</span>
        <span class="kanban-count">{count}</span>
      </header>
      <KanbanScroll>
        {#each column.cards as item (item.project.id + '/' + item.card.id)}
          {@const card = item.card}
          {@const ts = typeStyle(card.type ?? '')}
          {@const line = status(item, column.id)}
          <div
            class="kanban-card board-card"
            data-id={card.id}
            data-project={item.project.id}
            style:--project-color={colorOf(item.project.id)}
          >
            <div class="kanban-card-top">
              {#if !lane}
                <button
                  class="board-project-chip"
                  title="Open {item.project.name}"
                  onclick={(e) => {
                    e.stopPropagation();
                    dashboard.openProject(item.project.id);
                  }}
                  onkeydown={(e) => e.stopPropagation()}
                  ><ProjectLogo project={item.project} size={14} color={colorOf(item.project.id)} /><span
                    class="board-project-name">{item.project.name}</span
                  ></button
                >
              {/if}
              <span class="kanban-card-id"><TaskKey task={card} /></span>
              <span class="badge" style="background:{ts.bg};color:{ts.color}">{card.type}</span>
              {#if card.priority}
                {@const ps = priorityStyle(priorityRank(DEFAULT_VOCABULARY, card.priority))}
                <span
                  class="badge priority-badge"
                  data-priority={card.priority}
                  style="background:{ps.bg};color:{ps.color}">{card.priority}</span
                >
              {/if}
              {#if card.labels.length}
                <span class="label-chips compact"
                  >{#each card.labels.slice(0, LABELS_SHOWN) as label (label)}<span
                      class="label-chip"
                      data-label={label}
                      title="Label: {label}">{label}</span
                    >{/each}{#if card.labels.length > LABELS_SHOWN}<span
                      class="label-chip label-more"
                      title={card.labels.join(', ')}>+{card.labels.length - LABELS_SHOWN}</span
                    >{/if}</span
                >
              {/if}
            </div>
            <!-- A real link (ATM-698): the task on its project's page; a plain click opens its details over the board -->
            <a
              class="kanban-card-name card-link"
              href={withTask(dashboard.projectAddress(item.project.id), card.key ?? card.id)}
              onclick={(e) => followInPlace(e, () => open(item))}>{card.name}</a
            >
            {#if line}
              <div
                class="kanban-waiting board-card-status"
                class:on-user={(column.id === 'blocked' && card.waiting_on === 'user') ||
                  (column.id === 'todo' && card.with_user && !card.waiting_for?.length)}
              >
                {line}
              </div>
            {/if}
          </div>
        {:else}
          <div class="kanban-empty">{column.empty}</div>
        {/each}
        {#each column.more as more (more.project.id)}
          <button
            class="kanban-show-all board-more"
            data-project={more.project.id}
            title="Open {more.project.name}'s Kanban board"
            onclick={() => dashboard.openProject(more.project.id, { view: 'kanban' })}
            >+ {more.count} more{lane ? '' : ` in ${more.project.name}`}</button
          >
        {/each}
      </KanbanScroll>
    </section>
  {/each}
{/snippet}

{#if onBoard.length > 1}
  <ProjectColorLegend
    projects={onBoard}
    {colors}
    picked={dashboard.projectColorPicks}
    onpick={(id, index) => dashboard.pickProjectColor(id, index)}
  />
{/if}
{#if dashboard.boardGroupByProject}
  <div class="all-board-lanes" id="all-board">
    {#each lanes as lane (lane.project.id)}
      <div class="kanban-lane board-lane" data-project={lane.project.id}>
        <div class="kanban-lane-header">
          <button
            class="board-lane-name"
            title="Open {lane.project.name}"
            onclick={() => dashboard.openProject(lane.project.id)}
            ><ProjectLogo project={lane.project} size={18} />{lane.project.name}</button
          >
        </div>
        <div class="kanban-board all-board">{@render boardColumns(lane.columns, true)}</div>
      </div>
    {:else}
      <p class="kanban-empty" id="all-board-empty">
        {match
          ? 'No card on the board matches the search'
          : scope === 'active'
            ? 'Nothing on the board in the active sprints: no task ready, at work, waiting or done lately'
            : 'Nothing on the board: no task ready, at work, waiting or done lately'}
      </p>
    {/each}
  </div>
{:else}
  <div class="kanban-board all-board" id="all-board">{@render boardColumns(columns, false)}</div>
{/if}
