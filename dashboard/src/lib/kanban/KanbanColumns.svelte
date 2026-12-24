<script lang="ts" module>
  import type { KanbanColumn } from '../kanban';
  import type { GroupPages } from '../tasks/list-source.svelte';

  /** A column of the paged board (ATM-1236): its cards loaded so far, how many it holds (atm's count) and its pages
   * (none when the status filter empties it) */
  export interface PagedColumn extends KanbanColumn {
    count: number;
    pages: GroupPages | null;
  }
</script>

<script lang="ts">
  import { doneSections } from '../stages';
  import { dashboard } from '../state.svelte';
  import { loadMore } from '../tasks/load-more';
  import { kindStyle } from '../theme';
  import KanbanCard from './KanbanCard.svelte';
  import KanbanScroll from './KanbanScroll.svelte';

  const DONE_LIMIT = 20;

  let {
    columns,
    showAllDone,
    showSprint = false,
    foldEmpty = false,
    onshowall,
  }: {
    columns: PagedColumn[];
    showAllDone: boolean;
    /** Cards name their sprint (the board shows more than one) */
    showSprint?: boolean;
    /** A closed sprint's board (T-323): empty columns fold into slim strips, and Done lays its cards out in a grid */
    foldEmpty?: boolean;
    onshowall: (all: boolean) => void;
  } = $props();

  const columnColor = (column: KanbanColumn) => (column.kind ? kindStyle(column.kind).color : 'var(--text-muted)');
  // In a pull-request project the Done column is split by stage: In PR (per PR), Done, Merged (D-4.2)
  const sectioned = $derived(dashboard.vocab.workflow?.type === 'pull-request');
  // The board takes the panel's height and each column scrolls inside it (T-262, app.css), so the page itself never
  // scrolls on the Kanban
</script>

{#snippet more(column: PagedColumn)}
  {#if column.pages?.more}
    <!-- The rest a page at a time (ATM-1236): as the column's end scrolls into view, or on a click -->
    <button
      class="kanban-show-all kanban-load-more"
      use:loadMore={column.pages}
      disabled={column.pages.loading}
      onclick={() => void column.pages?.next()}
      >{column.pages.loading ? 'Loading…' : `Show more · ${column.count - column.cards.length} left`}</button
    >
  {/if}
{/snippet}

<div class="kanban-board">
  {#each columns as column (column.id)}
    {@const isDone = column.kind === 'done'}
    {@const limited = isDone && !showAllDone && column.count > DONE_LIMIT}
    {@const folded = foldEmpty && !isDone && column.count === 0}
    <section
      class="kanban-column"
      class:folded
      class:wide={foldEmpty && isDone}
      data-status={column.id}
      aria-label="{column.label} ({column.count})"
    >
      <header class="kanban-column-header">
        <span class="kanban-column-title" style:--column-color={columnColor(column)}>{column.label}</span>
        <span class="kanban-count">{column.count}</span>
      </header>
      {#if !folded}<KanbanScroll>
          {#if isDone && sectioned && column.cards.length}
            {#each doneSections(column.cards) as section (section.id)}
              {@const cut = section.stage === 'merged' && !showAllDone && section.cards.length > DONE_LIMIT}
              <div class="kanban-section" data-section={section.id}>
                <div class="kanban-section-header">
                  {#if section.url}
                    <a href={section.url} target="_blank" rel="noopener noreferrer">{section.label}</a>
                  {:else}
                    <span>{section.label}</span>
                  {/if}
                  <span class="kanban-section-count">{section.cards.length}</span>
                </div>
                {#each cut ? section.cards.slice(0, DONE_LIMIT) : section.cards as card (card.task.id)}
                  <KanbanCard {card} {showSprint} />
                {/each}
                {#if cut}
                  <button class="kanban-show-all" onclick={() => onshowall(true)}
                    >Show all ({section.cards.length})</button
                  >
                {:else if section.stage === 'merged' && showAllDone && section.cards.length > DONE_LIMIT}
                  <button class="kanban-show-all" id="kanban-show-fewer" onclick={() => onshowall(false)}
                    >Show the latest {DONE_LIMIT}</button
                  >
                {/if}
              </div>
            {/each}
            {#if showAllDone}{@render more(column)}{/if}
          {:else}
            {#each limited ? column.cards.slice(0, DONE_LIMIT) : column.cards as card (card.task.id)}
              <KanbanCard {card} {showSprint} />
            {:else}
              {#if !column.pages?.loading}<div class="kanban-empty">No tasks</div>{/if}
            {/each}
            {#if limited}
              <button class="kanban-show-all" onclick={() => onshowall(true)}>Show all ({column.count})</button>
            {:else}
              {@render more(column)}
              {#if isDone && showAllDone && column.count > DONE_LIMIT}
                <button class="kanban-show-all" id="kanban-show-fewer" onclick={() => onshowall(false)}
                  >Show the latest {DONE_LIMIT}</button
                >
              {/if}
            {/if}
          {/if}
        </KanbanScroll>{/if}
    </section>
  {/each}
</div>
