<script lang="ts">
  import { BACKLOG, sortTasks, sprintSelection } from '../filters';
  import {
    groupList,
    pagedGroups,
    severalSprints,
    shownFacets,
    sprintsSelected,
    type PagedGroup,
  } from '../list-groups';
  import { countKinds } from '../scope';
  import { dashboard } from '../state.svelte';
  import type { Task } from '../types';
  import Icon from '../ui/Icon.svelte';
  import ListOptions from './ListOptions.svelte';
  import SprintMarker from '../progress/SprintMarker.svelte';
  import TaskCard from './TaskCard.svelte';
  import { groupPagesKey, listSource } from './list-source.svelte';
  import { loadMore } from './load-more';

  // The List loads only what it shows (ATM-1235): atm's facets of the filters on say its groups and their counts, and
  // each group asks atm for its own tasks, a page at a time, as it is shown and scrolled (the source is driven by the
  // view panel, shell/ViewPanel.svelte, as the Filters' counts read it too). Where a page can't show what the loaded
  // tasks do yet (`dashboard.pagedViews`: the inbox's items, a remote project, phases, worktrees), the loaded tasks.
  // The order and the groups are part of the project's saved view (dashboard state). Grouped by sprint (T-323), the
  // List is the planning view: the active sprint, the planned ones in order, the backlog, the closed ones folded. That
  // applies where it shows more than one sprint; one sprint's tasks are listed as they are.
  const groupBy = $derived(dashboard.listGroups);
  const paged = $derived(dashboard.pagedViews);
  // Pages are asked for only while the List is shown: its tab, or `asked` where a page shows it as its own (the
  // inbox's, ATM-1240); hidden, it keeps those it has
  let { asked }: { asked?: boolean } = $props();
  const asking = $derived(paged && (asked ?? dashboard.tab === 'list'));
  const facets = $derived(shownFacets(listSource.facets, dashboard.includeArchived));
  const sprints = $derived(
    sprintsSelected(sprintSelection(dashboard.view.filters.sprint, dashboard.sprints), dashboard.sprints),
  );
  // The values of the grouping's own filter, as it applies: a group the filters narrow lists only those
  const selected = $derived.by((): ReadonlySet<string> => {
    if (groupBy === 'sprint') return sprints;
    if (groupBy === 'label' || groupBy === 'component') return dashboard.view.filters[groupBy];
    return new Set();
  });

  /** A group shown: atm's (its tasks in its pages) or the loaded tasks' (`tasks`) */
  type ShownGroup = PagedGroup & { tasks?: Task[] };
  const groups = $derived<ShownGroup[]>(
    paged
      ? pagedGroups(facets, groupBy, selected, dashboard.sprints, dashboard.vocab, dashboard.components)
      : groupList(dashboard.filtered, groupBy, dashboard.sprints, dashboard.vocab, dashboard.components).map((g) => ({
          ...g,
          count: g.tasks.length,
          tasks: sortTasks(g.tasks, dashboard.view.listSort, dashboard.vocab),
        })),
  );
  // A closed sprint still holding open tasks (reopened after it closed) doesn't fold away with the others (T-323)
  const leftover = (g: ShownGroup) => {
    if (g.tasks) {
      const c = countKinds(g.tasks);
      return c.total > c.done;
    }
    return (dashboard.tally?.working.sprints.find((s) => s.sprint === g.key)?.open_in_closed ?? 0) > 0;
  };
  const open = $derived(groups.filter((g) => g.sprint?.state !== 'closed' || leftover(g)));
  const closed = $derived(groups.filter((g) => g.sprint?.state === 'closed' && !leftover(g)));
  const nothing = $derived(
    paged ? !!listSource.facets && facets.reduce((n, f) => n + f.matching, 0) === 0 : dashboard.filtered.length === 0,
  );
  // Cards name their sprint when the list shows several and doesn't group by them
  const showSprint = $derived(
    groupBy !== 'sprint' &&
      (paged
        ? severalSprints(facets, sprints)
        : new Set(dashboard.filtered.map((t) => dashboard.sprints.sprintOf(t) ?? BACKLOG)).size > 1),
  );
  const tasksText = (n: number) => `${n} ${n === 1 ? 'task' : 'tasks'}`;
</script>

<!-- A group's pages: those it has first, so that a switch of tab, which only changes `asking`, doesn't draw the List
     again -->
{#snippet group(g: ShownGroup)}
  {@const pages = paged
    ? (listSource.made(groupPagesKey({ by: groupBy, key: g.key })) ??
      (asking ? listSource.pages({ by: groupBy, key: g.key }) : null))
    : null}
  {@const tasks = g.tasks ?? pages?.tasks ?? []}
  {@const count = pages?.total ?? g.count}
  {@const done = g.tasks
    ? countKinds(g.tasks)
    : pages && pages.total !== null
      ? { done: pages.kinds.done, total: count - pages.kinds.skipped }
      : null}
  <section class="list-group" data-group={g.key}>
    {#if groupBy !== 'none'}
      <header class="list-group-header">
        {#if g.sprint}<SprintMarker state={g.sprint.state} />{/if}
        <strong class="list-group-name">{g.label}</strong>
        {#if g.sprint?.state === 'planned'}<span class="sprint-state">planned</span>{/if}
        <span class="list-group-count"
          >{tasksText(count)}{#if done}&nbsp;· {done.done} of {done.total} done{/if}</span
        >
        {#if g.sprint?.goal}<span class="list-group-goal" title={g.sprint.goal}>{g.sprint.goal}</span>{/if}
        {#if g.sprint?.state === 'closed' && done && done.total > done.done}
          <span class="scope-leftovers list-group-leftovers"
            >{done.total - done.done} open after closing · move them with <code>/atm-plan-sprint</code></span
          >
        {/if}
        {#if groupBy === 'sprint' && g.key === BACKLOG}
          <span class="list-group-hint">plan them into a sprint with <code>/atm-plan-sprint</code></span>
        {/if}
      </header>
    {/if}
    <div class="task-grid">
      {#each tasks as task (task.id)}
        <TaskCard {task} {showSprint} />
      {/each}
    </div>
    {#if pages?.more}
      <!-- The rest a page at a time: as the end scrolls into view, or on a click -->
      <button
        class="finished-chip list-more"
        use:loadMore={pages}
        disabled={pages.loading}
        onclick={() => void pages.next()}
        >{pages.loading ? 'Loading…' : `Show more · ${count - pages.tasks.length} left`}</button
      >
    {/if}
    {#if pages?.failed}
      <div class="list-failed">The tasks couldn’t be loaded: {pages.failed}</div>
    {/if}
  </section>
{/snippet}

<div id="phases">
  {#if dashboard.loaded}
    {#if dashboard.scope.kind === 'none'}
      <!-- Without sprints there is no scope bar to hold the options -->
      <div class="kanban-toolbar"><ListOptions /></div>
    {/if}
    <div class="list-groups">
      {#each open as g (g.key)}{@render group(g)}{/each}
      {#if closed.length && (dashboard.view.narrowed || dashboard.sprints.derived)}
        <!-- A search or filter looks for something: what it finds in closed sprints shows, not folded. Nor in a project
             not migrated yet, whose finished phases are read as closed sprints nobody closed -->
        {#each closed as g (g.key)}{@render group(g)}{/each}
      {:else if closed.length}
        <button
          class="finished-chip list-closed-toggle"
          id="list-closed-toggle"
          aria-expanded={dashboard.view.listShowClosed}
          onclick={() => (dashboard.view.listShowClosed = !dashboard.view.listShowClosed)}
          ><SprintMarker state="closed" />{closed.length === 1 ? closed[0].label : `${closed.length} closed sprints`}
          · {tasksText(closed.reduce((n, g) => n + g.count, 0))}
          <Icon name="chevron-down" size={12} /></button
        >
        {#if dashboard.view.listShowClosed}
          {#each closed as g (g.key)}{@render group(g)}{/each}
        {/if}
      {/if}
      {#if nothing}
        <div style="color:var(--text-muted);padding:var(--space-6);font-size:var(--text-lg)">
          No tasks match current filters
        </div>
      {/if}
      {#if dashboard.archivedCount && !dashboard.includeArchived}
        <!-- Where the list ends, the archive is one click away (T-354, found in T-277) -->
        <button
          class="finished-chip list-archived-toggle"
          id="list-archived-toggle"
          onclick={() => dashboard.setIncludeArchived(true)}
          >{dashboard.archivedCount} archived {dashboard.archivedCount === 1 ? 'task' : 'tasks'} hidden · show</button
        >
      {/if}
    </div>
  {/if}
</div>

<style>
  /* ATM-1144: from app.css; a group's header line, name and count are shared with All projects' List and stay there.
     The groups (T-323): a header line per sprint, label or component */
  .list-groups {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: var(--space-7);
  }
  .list-group-goal,
  .list-group-hint {
    color: var(--text-muted);
  }
  .list-group-goal {
    flex: 1 1 0;
    min-width: 120px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .list-group-hint code {
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-sm);
    background: var(--surface2);
    color: var(--text);
    font-size: var(--text-sm);
  }
  .list-closed-toggle,
  .list-archived-toggle,
  .list-more {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }
  .list-more {
    margin-top: var(--space-3);
  }
  .list-failed {
    margin-top: var(--space-3);
    color: var(--text-muted);
  }
</style>
