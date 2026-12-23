<script lang="ts">
  // The All projects board (T-259, docs/all-projects-kanban-proposal.md §3): what's happening now, everywhere. Cards
  // like a project's Kanban cards, each with its project's chip; a card opens the task's details over the board
  // (T-411), the chip the project, "+ N more" the project's Kanban. Grouped by project, a lane per project instead of the chips.
  import {
    allBoard,
    allBoardLanes,
    cardStatus,
    shownColumns,
    type AllBoardCard,
    type AllBoardColumn,
  } from '../allboard';
  import { featureOn } from '../customization';
  import { customization } from '../customization.svelte';
  import { boardSearch } from './board-search.svelte';
  import type { ProjectEntry } from '../load';
  import { dashboard } from '../state.svelte';
  import { kindStyle } from '../theme';
  import KanbanScroll from '../kanban/KanbanScroll.svelte';
  import ProjectLogo from '../ui/ProjectLogo.svelte';
  import ProjectColorLegend from './ProjectColorLegend.svelte';
  import SummaryChips from './SummaryChips.svelte';
  import { projectColor, projectColors } from '../project-colors';
  import TaskKey from '../ui/TaskKey.svelte';
  import ReviewLink from '../details/ReviewLink.svelte';
  import { followInPlace } from '../new-tab-clicks';
  import { withTask } from '../routes';

  let { projects }: { projects: ProjectEntry[] } = $props();

  // The search (T-261, board-search.svelte.ts)
  const search = boardSearch(() => projects);
  const match = $derived(search.match);
  // The active sprints' board or the whole one (T-340)
  const scope = $derived(dashboard.boardScope);

  // Grouped by project (T-260): a lane per project with something on the board, the most recently active first
  // With Review off (ATM-1119), the Review column only while a task is in it, on every lane alike
  const reviewsOn = $derived(featureOn(customization.value, 'reviews'));
  const columns = $derived(
    dashboard.boardGroupByProject ? [] : shownColumns(allBoard(projects, undefined, match, scope), reviewsOn),
  );
  const lanes = $derived.by(() => {
    if (!dashboard.boardGroupByProject) return [];
    const all = allBoardLanes(projects, undefined, match, scope);
    const every = all.flatMap((l) => l.columns);
    return all.map((l) => ({ ...l, columns: shownColumns(l.columns, reviewsOn, every) }));
  });
  // Each project's color (ATM-795): its cards' mark, its chip's monogram and its legend's swatch, one per project on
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

  /** The card's last line, by column (allboard.ts, shared with All's List) */
  const status = ({ card }: AllBoardCard, column: string) => cardStatus(card, column, dashboard.loadedAt);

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
                  data-project-menu={item.project.id}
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
              <SummaryChips {card} compact />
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
            <!-- Its code review, as a project's card links it (ATM-832, from the summary) -->
            {#if column.id === 'review' && card.review?.ref && reviewsOn}
              <div class="card-review">
                <ReviewLink
                  project={item.project.id}
                  reference={card.review.ref}
                  status={card.review.status}
                  prominent
                />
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

<style>
  /* ATM-1144: from app.css. The board's size in the page (ProjectsOverview's panel) and the project chip (the List's
     too) stay there. Grouped by project, the columns are as long as their cards. */
  .all-board-lanes .kanban-column {
    max-height: none;
  }
  /* Each card marked with its project's color (ATM-795): a stripe down its left edge, inside it, so nothing moves; a
     layer of its own (`::after`: the hand-drawn theme draws a card's sketch with its `::before`), so the themes' card
     shadows and sketches stay theirs */
  .board-card::after {
    content: '';
    position: absolute;
    left: 0;
    top: var(--space-4);
    bottom: var(--space-4);
    width: 3px;
    border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
    background: var(--project-color, transparent);
    pointer-events: none;
  }
  /* Grouped by project (T-260): the lane's project, opening it */
  .board-lane-name {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
    padding: 0;
    border: none;
    background: none;
    font: inherit;
    font-size: var(--text-lg);
    font-weight: 600;
    color: var(--text);
    cursor: pointer;
  }
  .board-lane-name:hover {
    color: var(--accent);
  }
</style>
