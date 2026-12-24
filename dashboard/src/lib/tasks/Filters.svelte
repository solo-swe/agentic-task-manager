<script lang="ts">
  import { Popover } from 'bits-ui';
  import {
    FILTER_GROUPS,
    FILTER_LABELS,
    facetCounts,
    filterOptions,
    isActive,
    shownSprintOptions,
    type FilterGroup,
    type FilterOption,
  } from '../filters';
  import { dashboard } from '../state.svelte';
  import { facetCountsOf, matchingOf } from '../tally';
  import { listSource } from './list-source.svelte';
  import Icon from '../ui/Icon.svelte';
  import SprintMarker from '../progress/SprintMarker.svelte';

  // In the title bar (T-323): a compact search box ("/" focuses it) and a Filters button whose badge counts the groups
  // that narrow the board. The button opens a popup: how many tasks match and what is selected, then one line per
  // group, its most used values first and the rest behind "+N", and Include archived and Reset view at the foot. The
  // Sprint choice is the scope bar's; what else narrows the board shows in its "filtered" note.
  const PLURALS: Record<FilterGroup, string> = {
    sprint: 'sprints',
    release: 'releases',
    component: 'components',
    type: 'types',
    status: 'statuses',
    priority: 'priorities',
    stage: 'stages',
    label: 'labels',
    agent: 'agents',
  };
  /** Values a group shows before its "+N": the rest open on demand, and a selected one always shows */
  const SHOWN = 10;
  // The values atm's tally offers (ATM-1221)
  const options = $derived(filterOptions(dashboard.offered, dashboard.vocab, dashboard.sprints, dashboard.components));
  // Sprint, Release, Component and Labels only when some task has one; Stage only when some task is in a PR or
  // merged; Started by only when more than one actor started tasks
  const anyStage = $derived(dashboard.offered.stage.some((s) => s !== 'done'));
  const groups = $derived(
    FILTER_GROUPS.filter(
      (g) =>
        (!['sprint', 'release', 'component', 'label'].includes(g) || options[g].length > 0) &&
        (g !== 'stage' || anyStage) &&
        (g !== 'agent' || options.agent.length > 1),
    ),
  );
  // With many sprints, the Sprint group lists the open ones (active, planned, the backlog) and any selected one; a
  // toggle shows the closed ones too
  const closedSprints = $derived(
    new Set(dashboard.sprints.sprints.filter((s) => s.state === 'closed').map((s) => s.id)),
  );
  const sprintOptions = $derived(
    shownSprintOptions(
      options.sprint,
      closedSprints,
      dashboard.view.filters.sprint,
      dashboard.view.filterClosedSprints,
    ),
  );
  // How many tasks each button would show, given the search and the selections in the other groups: atm's facets of
  // the filters on (ATM-1235), not the loaded tasks
  // (where the views don't page yet, `dashboard.pagedViews`, the inbox's items among them: the loaded tasks counted)
  const inTasks = $derived(dashboard.pagedViews);
  const counts = $derived(
    inTasks
      ? facetCountsOf(listSource.facets, dashboard.includeArchived, dashboard.sprints)
      : facetCounts(dashboard.searched, dashboard.view.filters, dashboard.vocab, dashboard.sprints),
  );
  const shown = $derived(
    inTasks
      ? matchingOf(listSource.facets, dashboard.includeArchived)
      : { matching: dashboard.filtered.length, of: dashboard.base.length },
  );
  // The Sprint filter as it applies: "the active sprint" while none is active selects nothing, so it shows no chip
  const applied = $derived({ ...dashboard.view.filters, sprint: dashboard.view.sprintSelection });
  const selected = $derived(
    FILTER_GROUPS.filter((g) => applied[g].size > 0).map((g) => ({
      group: g,
      labels: options[g].filter((o) => applied[g].has(o.value)).map((o) => o.label),
    })),
  );
  // The badge: the groups that narrow the board within its sprints (the scope bar shows the Sprint choice)
  const badge = $derived(selected.filter((s) => s.group !== 'sprint').length);

  let search = $state<HTMLInputElement>();
  // Groups showing all their values, and the text the Labels group is narrowed by
  let expanded = $state<FilterGroup[]>([]);
  let find = $state('');

  function countOf(group: FilterGroup, value: string): number {
    return value === 'all' ? counts[group].all : (counts[group].values.get(value) ?? 0);
  }

  /** A group's values in the popup: All, then the most used first (sprints keep their order), the rest behind "+N" */
  function valuesOf(group: FilterGroup): { shown: FilterOption[]; more: number } {
    let values = group === 'sprint' ? sprintOptions.shown : options[group];
    if (group === 'label' && find.trim()) {
      const q = find.trim().toLowerCase();
      return { shown: values.filter((o) => o.label.toLowerCase().includes(q)), more: 0 };
    }
    if (group === 'label' || group === 'component' || group === 'release' || group === 'agent') {
      values = [...values].sort((a, b) => countOf(group, b.value) - countOf(group, a.value));
    }
    if (group === 'sprint' || expanded.includes(group) || values.length <= SHOWN) return { shown: values, more: 0 };
    const shown = values.filter((o, i) => i < SHOWN || applied[group].has(o.value));
    return { shown, more: values.length - shown.length };
  }

  function ariaLabel(group: FilterGroup, value: string, label: string, n: number): string {
    const name = value === 'all' ? `All ${PLURALS[group]}` : label;
    return `${name}, ${n} ${n === 1 ? 'task' : 'tasks'}`;
  }

  function onKeydown(e: KeyboardEvent) {
    // "/" focuses the search, unless the user is typing somewhere already
    const target = e.target as HTMLElement;
    if (e.key === '/' && !e.metaKey && !e.ctrlKey && !target.closest('input, textarea, select, [contenteditable]')) {
      e.preventDefault();
      search?.focus();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="filters" id="filters">
  {#if dashboard.loaded}
    <!-- The search, answered by atm (ATM-1214): words of the names, descriptions, labels and notes (ATM-1229), `word*` for a prefix, quotes for
         a phrase, OR and NOT; a key typed whole finds its task. A text that isn't a search says why, under the box -->
    <span class="search-anchor">
      <label class="task-search" class:refused={dashboard.search.refused}>
        <Icon name="search" size={14} />
        <input
          type="search"
          id="task-search"
          placeholder="Search tasks"
          aria-label="Search tasks by name, description, label or note, or find one by its key"
          aria-invalid={dashboard.search.refused ? 'true' : undefined}
          aria-describedby={dashboard.search.refused ? 'task-search-refused' : undefined}
          title="Search tasks (/): words, word* for a prefix, &quot;a phrase&quot;, OR, NOT"
          bind:this={search}
          value={dashboard.view.query}
          oninput={(e) => (dashboard.view.query = e.currentTarget.value)}
        />
        {#if dashboard.view.query}
          <button class="search-clear" aria-label="Clear search" onclick={() => (dashboard.view.query = '')}
            ><Icon name="x" size={12} /></button
          >
        {:else}
          <kbd class="search-key" aria-hidden="true">/</kbd>
        {/if}
      </label>
      {#if dashboard.search.refused}
        <span class="search-refused" id="task-search-refused" role="status">{dashboard.search.refused}</span>
      {/if}
    </span>
    <!-- The popup is Bits UI's popover (T-431): focus moves in and stays while it is open, Escape or a click outside
         closes it ("clear", "+N" and a chip's × remove themselves when clicked, but the click started inside), and
         focus goes back to the button -->
    <span class="menu-anchor filter-anchor">
      <!-- Open from its button, and in the app from the menu's Show Filters (T-512) -->
      <Popover.Root bind:open={dashboard.filtersOpen}>
        <Popover.Trigger>
          {#snippet child({ props })}
            <button
              {...props}
              class="filters-toggle"
              class:filtered={badge > 0}
              id="filters-toggle"
              title="Filter the tasks"
              ><Icon name="sliders-horizontal" size={14} /> <span class="filters-label">Filters</span>{#if badge}<span
                  class="filters-badge"
                  id="filters-badge">{badge}</span
                >{/if}
              <Icon name="chevron-down" size={14} /></button
            >
          {/snippet}
        </Popover.Trigger>
        <!-- Always in the page (hidden while closed), so what it holds stays readable: the counts, the chips -->
        <Popover.ContentStatic forceMount id="filter-panel" role="dialog" aria-label="Filters">
          {#snippet child({ props })}
            <div {...props} class="filter-panel" hidden={!dashboard.filtersOpen}>
              <div class="filter-panel-head">
                <span class="match-count" id="match-count" aria-live="polite"
                  ><strong>{shown.matching}</strong> of {shown.of} tasks</span
                >
                <div class="active-filters" id="active-filters">
                  {#each selected as s (s.group)}
                    <span class="filter-chip" data-filter={s.group}
                      ><span class="chip-group">{FILTER_LABELS[s.group]}:</span>
                      {s.labels.join(', ')}<button
                        class="chip-clear"
                        aria-label="Clear {FILTER_LABELS[s.group]} filter"
                        onclick={() => dashboard.view.toggleFilter(s.group, 'all')}><Icon name="x" size={12} /></button
                      ></span
                    >
                  {:else}
                    <span class="filter-none">No filters</span>
                  {/each}
                </div>
                <!-- The other filters and the search; the sprints are the scope bar's choice -->
                <button
                  class="panel-button"
                  id="clear-filters"
                  disabled={badge === 0 && !dashboard.view.query}
                  title="Clear the filters and the search (the sprint stays)"
                  onclick={() => dashboard.view.clearNarrowing()}>Clear filters</button
                >
              </div>
              {#each groups as group (group)}
                {@const values = valuesOf(group)}
                <div class="filter-group" data-group={group}>
                  <div class="filter-group-label">
                    {FILTER_LABELS[group]}
                    <!-- A group with a selection can be cleared here (it then shows every value: "all") -->
                    {#if applied[group].size > 0}
                      <button
                        class="filter-btn filter-all"
                        data-filter={group}
                        data-value="all"
                        aria-label={ariaLabel(group, 'all', 'All', countOf(group, 'all'))}
                        title="Show all {PLURALS[group]}"
                        onclick={() => dashboard.view.toggleFilter(group, 'all')}>clear</button
                      >
                    {/if}
                  </div>
                  <div class="filter-group-buttons">
                    {#if group === 'label' && options.label.length > SHOWN}
                      <input
                        class="filter-find"
                        id="filter-find-label"
                        type="search"
                        placeholder="Find a label"
                        aria-label="Find a label"
                        bind:value={find}
                      />
                    {/if}
                    {#each values.shown as option (option.value)}
                      {@const n = countOf(group, option.value)}
                      {@const active = isActive(applied, group, option.value)}
                      <button
                        class="filter-btn"
                        class:active
                        class:empty={n === 0 && !active}
                        data-filter={group}
                        data-value={option.value}
                        aria-label={ariaLabel(group, option.value, option.label, n)}
                        aria-pressed={active}
                        onclick={() => dashboard.view.toggleFilter(group, option.value)}
                        >{#if option.state}<SprintMarker state={option.state} />{/if}<span class="filter-label"
                          >{option.label}</span
                        ><span class="filter-count" aria-hidden="true">{n}</span></button
                      >
                    {/each}
                    {#if values.more}
                      <button class="filter-more" data-more={group} onclick={() => (expanded = [...expanded, group])}
                        >+{values.more}</button
                      >
                    {:else if expanded.includes(group)}
                      <button
                        class="filter-more"
                        data-more={group}
                        onclick={() => (expanded = expanded.filter((g) => g !== group))}>Fewer</button
                      >
                    {/if}
                    {#if group === 'sprint' && (dashboard.view.filterClosedSprints ? sprintOptions.closed > 0 : sprintOptions.hidden > 0)}
                      <button
                        class="filter-more"
                        id="filter-closed-sprints"
                        aria-expanded={dashboard.view.filterClosedSprints}
                        title="Closed sprints"
                        onclick={() => (dashboard.view.filterClosedSprints = !dashboard.view.filterClosedSprints)}
                        >{dashboard.view.filterClosedSprints
                          ? 'Hide closed'
                          : `+ ${sprintOptions.hidden} closed`}</button
                      >
                    {/if}
                  </div>
                </div>
              {/each}
              {#if dashboard.archivedCount > 0}
                <div class="filter-panel-foot">
                  <label
                    class="include-archived"
                    title="Search, list and graph the archived tasks too (tasks-archive.json)"
                  >
                    <input
                      type="checkbox"
                      id="include-archived"
                      checked={dashboard.includeArchived}
                      onchange={(e) => dashboard.setIncludeArchived(e.currentTarget.checked)}
                    />
                    Include archived
                  </label>
                </div>
              {/if}
            </div>
          {/snippet}
        </Popover.ContentStatic>
      </Popover.Root>
    </span>
  {/if}
</div>

<style>
  /* ATM-1144: from app.css. The search (.task-search, its clear and its key) is shared with the other pages' searches
     and stays there; so do the title bars' rules that place the popup and hide the button's label */
  .filters {
    display: flex;
    gap: var(--space-4);
    align-items: center;
  }
  /* The search and what is wrong with its text, under it, over what is below rather than moving it */
  .search-anchor {
    position: relative;
    display: inline-flex;
  }
  .task-search.refused {
    border-color: var(--red);
  }
  .search-refused {
    position: absolute;
    top: calc(100% + var(--space-2));
    right: 0;
    z-index: 20;
    width: max-content;
    max-width: 320px;
    padding: var(--space-2) var(--space-4);
    background: var(--surface);
    border: 1px solid var(--red);
    border-radius: var(--radius-sm);
    color: var(--text);
    font-size: var(--text-sm);
  }
  .filter-btn {
    background: var(--surface);
    border: 1px solid var(--border);
    color: var(--text-muted);
    padding: var(--space-3) var(--space-6);
    border-radius: var(--radius-pill);
    font-size: var(--text-md);
    cursor: pointer;
    transition: all 0.15s;
  }
  .filter-btn:hover {
    border-color: var(--accent);
    color: var(--text);
  }
  /* Shows or hides the finished sprints in the Sprint group: a link-like button after the options */
  .filter-more {
    background: none;
    border: 1px dashed var(--border);
    color: var(--accent);
    padding: var(--space-3) var(--space-6);
    border-radius: var(--radius-pill);
    font-size: var(--text-sm);
    cursor: pointer;
  }
  .filter-more:hover {
    border-color: var(--accent);
  }
  .filter-btn.active {
    background: var(--accent);
    color: var(--on-accent);
    border-color: var(--accent);
    font-weight: 600;
  }
  /* Tints of the text color rather than --border: high-contrast themes use a near-black border in light mode */
  .filter-count {
    display: inline-block;
    min-width: 18px;
    margin-left: var(--space-3);
    padding: 0 var(--space-2);
    border-radius: var(--radius-lg);
    background: color-mix(in srgb, var(--text) 15%, transparent);
    color: var(--text);
    font-size: var(--text-xs);
    font-weight: 600;
    line-height: 16px;
    text-align: center;
  }
  .filter-btn.active .filter-count {
    background: color-mix(in srgb, var(--on-accent) 20%, transparent);
    color: var(--on-accent);
  }
  /* A value with no tasks under the other filters: still clickable, but visibly empty */
  .filter-btn.empty {
    opacity: 0.45;
  }

  /* In the title bar (T-323), a compact search and a Filters button; the groups in a popup under it */
  .filters-toggle {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
    height: 32px;
    padding: 0 var(--space-5);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    color: var(--text-muted);
    font: inherit;
    font-size: var(--text-md);
    cursor: pointer;
  }
  .filters-toggle:hover,
  .filters-toggle[aria-expanded='true'] {
    color: var(--text);
    border-color: var(--accent);
  }
  .filters-toggle.filtered {
    color: var(--text);
  }
  .filters-badge {
    min-width: 18px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-lg);
    background: var(--accent);
    color: var(--on-accent);
    font-size: var(--text-xs);
    font-weight: 700;
    line-height: 18px;
    text-align: center;
  }
  .active-filters {
    flex: 1;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
  }
  .filter-chip {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    height: 26px;
    padding: 0 var(--space-2) 0 var(--space-5);
    border-radius: var(--radius-pill);
    background: color-mix(in srgb, var(--accent) 15%, transparent);
    color: var(--text);
    font-size: var(--text-sm);
  }
  .chip-group {
    color: var(--text-muted);
  }
  .filter-none {
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
  .filter-panel {
    position: absolute;
    top: calc(100% + 6px);
    right: 0;
    z-index: 50;
    width: min(680px, calc(100vw - 48px));
    max-height: min(70vh, 640px);
    overflow-y: auto;
    padding: var(--space-6) var(--space-6);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: 0 8px 24px color-mix(in srgb, var(--overlay) 60%, transparent);
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    text-align: left;
  }
  .filter-panel[hidden] {
    display: none;
  }
  .filter-panel-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-4) var(--space-6);
    padding-bottom: var(--space-4);
    border-bottom: 1px solid var(--border);
  }
  .filter-panel-foot {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-4);
    padding-top: var(--space-4);
    border-top: 1px solid var(--border);
  }
  .filter-panel-foot .include-archived {
    margin-right: auto;
  }
  .filter-group {
    display: flex;
    align-items: baseline;
    gap: var(--space-6);
  }
  /* The group's name, and "clear" once something in it is selected */
  .filter-group-label {
    display: flex;
    align-items: baseline;
    gap: var(--space-3);
    width: 104px;
    flex-shrink: 0;
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
  .filter-group-buttons {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-2);
    min-width: 0;
  }
  /* Quiet chips, like the menus' rows: text until hovered or selected, a muted count after the name */
  .filter-panel .filter-btn {
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-2);
    padding: var(--space-1) var(--space-4);
    border: none;
    border-radius: var(--radius-md);
    background: none;
    color: var(--text);
    font: inherit;
    font-size: var(--text-md);
    font-weight: 400;
  }
  .filter-panel .filter-btn:hover {
    background: var(--surface2);
  }
  .filter-panel .filter-btn.active {
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    color: var(--text);
    font-weight: 600;
  }
  .filter-panel .filter-count,
  .filter-panel .filter-btn.active .filter-count {
    min-width: 0;
    margin: 0;
    padding: 0;
    background: none;
    color: var(--text-muted);
    font-size: var(--text-xs);
    font-weight: 400;
    line-height: inherit;
  }
  /* A value no task has under the other filters: still clickable, its name muted */
  .filter-panel .filter-btn.empty {
    opacity: 1;
    color: var(--text-muted);
  }
  .filter-panel .filter-btn.filter-all {
    padding: 0;
    font-size: var(--text-xs);
    color: var(--accent);
  }
  .filter-panel .filter-btn.filter-all:hover {
    background: none;
    text-decoration: underline;
  }
  .filter-panel .filter-more {
    padding: var(--space-1) var(--space-4);
    border: none;
    border-radius: var(--radius-md);
    font-size: var(--text-sm);
  }
  .filter-panel .filter-more:hover {
    background: var(--surface2);
  }
  /* The foot's buttons: small and bordered, like the title bar's triggers */
  .panel-button {
    padding: var(--space-2) var(--space-6);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    background: var(--surface);
    color: var(--text-muted);
    font: inherit;
    font-size: var(--text-sm);
    cursor: pointer;
  }
  .panel-button:hover:not(:disabled) {
    color: var(--text);
    border-color: var(--accent);
  }
  .panel-button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .filter-find {
    width: 120px;
    height: 22px;
    padding: 0 var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    background: var(--surface2);
    color: var(--text);
    font: inherit;
    font-size: var(--text-sm);
  }
  .match-count {
    font-size: var(--text-sm);
    color: var(--text-muted);
    white-space: nowrap;
  }
  .match-count strong {
    color: var(--text);
  }
  /* "Include archived" (D-5.2) */
  .include-archived {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-sm);
    color: var(--text-muted);
    white-space: nowrap;
    cursor: pointer;
  }
</style>
