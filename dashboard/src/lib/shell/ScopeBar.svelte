<script lang="ts">
  import { DropdownMenu } from 'bits-ui';
  import { ACTIVE, BACKLOG, FILTER_GROUPS, FILTER_LABELS, filterOptions } from '../filters';
  import { formatWhen } from '../format';
  import { dueText, type Sprint } from '../sprints';
  import { dashboard } from '../state.svelte';
  import { leftoversOf, matchingOf, scopeCounts, sprintSize } from '../tally';
  import Icon from '../ui/Icon.svelte';
  import ListOptions from '../tasks/ListOptions.svelte';
  import { listSource } from '../tasks/list-source.svelte';
  import SprintMarker from '../progress/SprintMarker.svelte';

  // Above the Kanban, List and Graph (T-323, SR-7.2): which tasks they show, by sprint, and that scope's progress. The
  // menu sets the Sprint filter to one choice; several, picked in the filters, show as "Filtered". Hints name the
  // skill to run next (the dashboard only reads): close the sprint once its work is done, plan or start one.
  const CLOSED_IN_MENU = 5;
  const scope = $derived(dashboard.scope);
  const model = $derived(dashboard.sprints);
  // The scope's tasks by kind, as atm's tally counts them (ATM-1221), the archive's too while it is shown
  const counts = $derived(
    scopeCounts(dashboard.tally, model, dashboard.view.sprintSelection, dashboard.includeArchived),
  );
  // One sprint: atm's figures (ATM-720), the overview card's too; other scopes count their own tasks
  const summary = $derived(scope.kind === 'sprint' ? scope.sprint : undefined);
  const percent = $derived(
    summary ? summary.percent : counts.total ? Math.round((counts.done / counts.total) * 100) : 0,
  );
  // The backlog as `atm sprint list` counts it: its unfinished tasks
  const backlogOpen = $derived(model.backlog);
  const sizeOf = (sprint: Sprint) => sprintSize(dashboard.tally, sprint.id);
  const backlogSize = $derived(sprintSize(dashboard.tally, null));
  // The active sprint with nothing left to start: all done, or the rest waiting on a review or a decision
  const sprintEnded = $derived(
    scope.kind === 'sprint' &&
      scope.sprint.state === 'active' &&
      counts.total > 0 &&
      counts.todo === 0 &&
      counts.active === 0,
  );
  const tasks = (n: number) => `${n} ${n === 1 ? 'task' : 'tasks'}`;
  // What narrows the board within its sprints (T-323): the other filters, by group, and the search
  const options = $derived(filterOptions(dashboard.offered, dashboard.vocab, model, dashboard.components));
  const narrowing = $derived(
    [
      ...FILTER_GROUPS.filter((g) => g !== 'sprint' && dashboard.view.filters[g].size > 0).map(
        (g) =>
          `${FILTER_LABELS[g]} ${options[g]
            .filter((o) => dashboard.view.filters[g].has(o.value))
            .map((o) => o.label)
            .join(', ')}`,
      ),
      ...(dashboard.view.query.trim() ? [`“${dashboard.view.query.trim()}”`] : []),
    ].join(' · '),
  );
  // How many tasks the filters and the search keep, as atm's facets of them say (ATM-1243)
  const shown = $derived(matchingOf(listSource.facets, dashboard.includeArchived));
  // The open tasks left in closed sprints, and those sprints (T-323), as atm's tally counts them (ATM-1221)
  const leftovers = $derived(leftoversOf(dashboard.tally));
  const them = $derived(leftovers.count === 1 ? 'it' : 'them');
  // Releases already shipped: a closed sprint's says "released" (T-323)
  const releasedIds = $derived(new Set(dashboard.releases.filter((r) => r.state !== 'planned').map((r) => r.id)));
  const dateOf = (iso: string | undefined) =>
    iso ? new Date(iso).toLocaleDateString(undefined, { month: 'short', day: 'numeric' }) : undefined;

  // The menu: the active sprint, the planned ones, the backlog, all tasks, then the last closed ones
  const planned = $derived(model.sprints.filter((s) => s.state === 'planned'));
  const closed = $derived(
    model.sprints
      .filter((s) => s.state === 'closed')
      .reverse()
      .slice(0, CLOSED_IN_MENU),
  );
  const active = $derived(model.sprints.find((s) => s.state === 'active'));
  const selected = $derived(dashboard.view.sprintSelection);
  const isChoice = (values: string[]) => values.length === selected.size && values.every((v) => selected.has(v));
  const label = $derived(
    scope.kind === 'sprint'
      ? scope.sprint.id
      : scope.kind === 'backlog'
        ? 'Backlog'
        : scope.kind === 'several'
          ? `Filtered: ${scope.names.length} selected`
          : 'All tasks',
  );

  // The menu is Bits UI's (T-431): the arrows, Home, End and typing move, Enter chooses, Escape or a click outside
  // closes, and focus goes back to the button. Each choice is a radio item, keyed as its data-scope
  let menuOpen = $state(false);
  // A choice is one value (or none, All tasks): its key is that value, never split (a sprint's name may hold a comma)
  const keyOf = (values: string[]) => values[0] ?? 'all';
  /** The choices by key, as the menu lists them, for the radio group's value */
  const chosen = $derived(
    [...(active ? [[ACTIVE]] : []), ...planned.map((s) => [s.id]), [BACKLOG], [], ...closed.map((s) => [s.id])].find(
      (values) => isChoice(values),
    ),
  );
  function choose(key: string) {
    dashboard.view.setSprintScope(key === 'all' ? [] : [key]);
  }
</script>

{#snippet choice(values: string[], text: string, state?: Sprint['state'], note?: string)}
  <DropdownMenu.RadioItem value={keyOf(values)}>
    {#snippet child({ props })}
      <button {...props} class="scope-choice" data-scope={keyOf(values)}
        ><SprintMarker {state} /><span class="scope-choice-name">{text}</span>{#if note}<span class="scope-choice-note"
            >{note}</span
          >{/if}</button
      >
    {/snippet}
  </DropdownMenu.RadioItem>
{/snippet}

{#snippet progress()}
  <span class="sprint-progress" title="{counts.done} of {counts.total} tasks done ({percent}%)">
    <span class="sprint-bar" aria-hidden="true"><span style:width="{percent}%"></span></span>
    {counts.done} of {counts.total} done
  </span>
  {#if dashboard.view.narrowed}
    <span class="scope-filtered" id="scope-filtered" title="Filtered by {narrowing}"
      >showing {shown.matching}, filtered: <span class="scope-filters">{narrowing}</span><button
        class="chip-clear"
        aria-label="Clear the other filters and the search"
        title="Clear the other filters and the search"
        onclick={() => dashboard.view.clearNarrowing()}><Icon name="x" size={12} /></button
      ></span
    >
  {/if}
{/snippet}

<!-- Open tasks left in closed sprints (T-323): the link shows those sprints, where they are the only open cards -->
{#snippet leftoverNote()}
  {#if leftovers.count}
    <span class="scope-leftovers" id="scope-leftovers"
      ><Icon name="info" size={13} />
      <button
        class="link-button"
        id="scope-show-leftovers"
        onclick={() => dashboard.view.setSprintScope(leftovers.sprints)}
        >{tasks(leftovers.count)} open in closed sprints</button
      >&nbsp;· no loop takes {them} · move {them} with <code>/atm-plan-sprint</code></span
    >
  {/if}
{/snippet}

{#if scope.kind !== 'none'}
  <section
    class="scope-bar"
    id="scope-bar"
    data-scope={scope.kind}
    data-state={scope.kind === 'sprint' ? scope.sprint.state : undefined}
    aria-label="Sprint"
  >
    <div class="scope-head">
      <span class="menu-anchor">
        <DropdownMenu.Root bind:open={menuOpen}>
          <DropdownMenu.Trigger>
            {#snippet child({ props })}
              <button {...props} class="scope-trigger" id="scope-trigger" title="Choose the sprint to show"
                >{#if scope.kind === 'sprint'}<SprintMarker state={scope.sprint.state} />{/if}<strong
                  class="sprint-name">{label}</strong
                ><Icon name="chevron-down" size={14} /></button
              >
            {/snippet}
          </DropdownMenu.Trigger>
          <!-- Not modal, as NeedsYouMenu's -->
          <DropdownMenu.ContentStatic preventScroll={false} aria-label="Sprints">
            {#snippet child({ props })}
              <div {...props} class="menu scope-menu" id="scope-menu">
                <DropdownMenu.RadioGroup value={chosen ? keyOf(chosen) : ''} onValueChange={choose}>
                  {#if active}{@render choice([ACTIVE], active.id, 'active', tasks(sizeOf(active)))}{/if}
                  {#if planned.length}
                    <div class="menu-label">Planned</div>
                    {#each planned as s (s.id)}{@render choice([s.id], s.id, 'planned', tasks(sizeOf(s)))}{/each}
                  {/if}
                  <div class="menu-label">Everything</div>
                  {#if backlogSize}{@render choice([BACKLOG], 'Backlog', undefined, tasks(backlogSize))}{/if}
                  {@render choice([], 'All tasks')}
                  {#if closed.length}
                    <div class="menu-label">Closed</div>
                    {#each closed as s (s.id)}{@render choice([s.id], s.id, 'closed', dateOf(s.end))}{/each}
                  {/if}
                </DropdownMenu.RadioGroup>
                <div class="menu-note">Several at once: the Sprint filter</div>
              </div>
            {/snippet}
          </DropdownMenu.ContentStatic>
        </DropdownMenu.Root>
      </span>
      {#if scope.kind === 'sprint'}
        {#if scope.sprint.state !== 'active'}<span class="sprint-state">{scope.sprint.state}</span>{/if}
        {#if scope.sprint.goal}<span class="sprint-goal" title={scope.sprint.goal}>{scope.sprint.goal}</span>{/if}
      {:else if scope.kind === 'several'}
        <span class="sprint-goal" title={scope.names.join(', ')}>{scope.names.join(', ')}</span>
      {/if}
      {#if dashboard.tab === 'kanban'}
        <div class="scope-options">
          {#if scope.kind === 'all' || scope.kind === 'several'}
            <label class="kanban-option"
              ><input
                type="checkbox"
                id="kanban-group-by-sprint"
                checked={dashboard.view.kanbanGroupBySprint}
                onchange={(e) => (dashboard.view.kanbanGroupBySprint = e.currentTarget.checked)}
              /> Group by sprint</label
            >
          {/if}
          <label class="kanban-option"
            ><input
              type="checkbox"
              id="kanban-show-skipped"
              checked={dashboard.view.kanbanShowSkipped}
              onchange={(e) => (dashboard.view.kanbanShowSkipped = e.currentTarget.checked)}
            /> Show skipped</label
          >
        </div>
      {:else if dashboard.tab === 'list'}
        <div class="scope-options"><ListOptions /></div>
      {/if}
    </div>

    <div class="scope-facts">
      {#if scope.kind === 'sprint' && summary}
        {@const s = scope.sprint}
        {#if s.state === 'closed'}
          {#if s.start || s.end}<span class="sprint-dates">{dateOf(s.start) ?? '…'} – {dateOf(s.end) ?? '…'}</span>{/if}
          {#if s.release}<span class="sprint-release"
              >{releasedIds.has(s.release) ? 'released' : 'release'} {s.release}</span
            >{/if}
          {@render progress()}
          {#if counts.total - counts.done}<span class="scope-leftovers" id="scope-leftovers"
              ><Icon name="info" size={13} />
              {counts.total - counts.done} open after closing · no loop takes {counts.total - counts.done === 1
                ? 'it'
                : 'them'} · move {counts.total - counts.done === 1 ? 'it' : 'them'} with
              <code>/atm-plan-sprint</code></span
            >{/if}
          {#if s.report?.carried?.length}<span class="sprint-carried"
              >{s.report.carried.length} carried to {s.report.to === BACKLOG || !s.report.to
                ? 'the backlog'
                : s.report.to}</span
            >{/if}
          {#if summary.added}<span class="sprint-added">{summary.added} added mid-sprint</span>{/if}
        {:else if s.state === 'planned'}
          <span class="sprint-size">{tasks(counts.total)}</span>
          {#if s.release}<span class="sprint-release">release {s.release}</span>{/if}
          {#if s.due}<span class="sprint-due-date">due {dateOf(s.due + 'T12:00:00')}</span>{/if}
          <!-- A project not migrated yet reads its phases as planned sprints, some of them under way -->
          {#if counts.done + counts.active + counts.review + counts.blocked}{@render progress()}{/if}
          <!-- atm starts no sprint while another is active: that one closes first -->
          {#if !model.derived && active}<span class="scope-hint" id="scope-hint"
              >starts once {active.id} is closed · <code>/atm-close-sprint</code> then
              <code>/atm-plan-sprint</code></span
            >{:else if !model.derived}<span class="scope-hint" id="scope-hint"
              >start it with <code>/atm-plan-sprint</code></span
            >{/if}
        {:else if counts.total === 0}
          <span class="scope-hint" id="scope-hint"
            >No tasks yet · pull some from the backlog ({tasks(backlogOpen)}) with <code>/atm-plan-sprint</code></span
          >
        {:else if sprintEnded && counts.review + counts.blocked === 0}
          <span class="scope-done" id="scope-done"><Icon name="check" size={14} /> All {tasks(counts.total)} done</span>
          <span class="scope-hint" id="scope-hint"
            >Close it with <code>/atm-close-sprint</code>{#if s.release}&nbsp;· release {s.release} is ready to ship{/if}</span
          >
          {#if backlogOpen}<span class="scope-hint"
              >More work? Pull from the backlog ({tasks(backlogOpen)}) with <code>/atm-plan-sprint</code></span
            >{/if}
        {:else}
          {#if summary.days_left !== undefined}
            <span
              class="sprint-due"
              class:overdue={summary.days_left < 0}
              title="Due {s.due}"
              data-days={summary.days_left}>{dueText(summary.days_left)}</span
            >
          {/if}
          {#if s.release}<span class="sprint-release">release {s.release}</span>{/if}
          {@render progress()}
          {#if sprintEnded}
            <span class="scope-hint" id="scope-hint"
              >{[counts.review && `${counts.review} in review`, counts.blocked && `${counts.blocked} blocked`]
                .filter(Boolean)
                .join(', ')}: settle {counts.review + counts.blocked === 1 ? 'it' : 'them'} before closing</span
            >
          {/if}
          {#if summary.added}<span class="sprint-added" title="Pulled into the sprint after it started"
              >{summary.added} added mid-sprint</span
            >{/if}
          {#if summary.carried}<span class="sprint-carried" title="Carried over from an earlier sprint"
              >{summary.carried} carried in</span
            >{/if}
          {#if summary.review_pending}<span
              class="sprint-review-pending"
              title="Done, waiting for the end-of-sprint review with you (/atm-close-sprint)"
              >{summary.review_pending} waiting for the sprint review</span
            >{/if}
        {/if}
      {:else if scope.kind === 'backlog'}
        <span class="sprint-size">{tasks(counts.total)} in no sprint</span>
        {@render progress()}
        <span class="scope-hint" id="scope-hint">plan them into a sprint with <code>/atm-plan-sprint</code></span>
        {@render leftoverNote()}
      {:else if scope.kind === 'several'}
        {@render progress()}
      {:else if scope.kind === 'all'}
        {@render progress()}
        {@render leftoverNote()}
        {#if scope.active}
          <span class="scope-hint" id="scope-hint"
            ><SprintMarker state="active" />
            <button class="link-button" id="scope-show-active" onclick={() => dashboard.view.setSprintScope([ACTIVE])}
              >{scope.active.id}</button
            > is active</span
          >
        {:else if !model.derived}
          <!-- Not for a project not migrated yet: its phases, read as sprints, are never active -->
          <span class="scope-hint" id="scope-hint"
            >No active sprint{#if scope.last}&nbsp;· last: {scope.last.id}{#if scope.last.end}, closed {formatWhen(
                  Date.parse(scope.last.end),
                  dashboard.loadedAt,
                )}{/if}{/if}{#if scope.next}&nbsp;· next planned: {scope.next.id} ({tasks(sizeOf(scope.next))}) · start
              it with <code>/atm-plan-sprint</code>{:else}&nbsp;· plan one with <code>/atm-plan-sprint</code>{/if}</span
          >
        {/if}
      {/if}
    </div>
  </section>
{/if}

<style>
  /* ATM-1144: from app.css. The scope bar (T-323, SR-7.2): at the top of the Kanban, List and Graph panels, which
     sprint they show. One row that wraps when it must: the sprint and its goal, its facts, then the board's options at
     the end. Its facts' muted color and the leftovers note (TaskGrid's too) stay in app.css */
  .scope-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-6);
    padding: var(--space-3) var(--space-7);
    border-bottom: 1px solid var(--border);
    font-size: var(--text-md);
    line-height: 20px;
  }
  .scope-head,
  .scope-facts {
    display: contents;
  }
  /* The goal takes the room left on the row, cut short (in full on hover), so the facts and options stay on it */
  .scope-bar .sprint-goal {
    flex: 1 1 0;
    min-width: 120px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .scope-options {
    order: 1;
    display: flex;
    align-items: center;
    gap: var(--space-7);
    margin-left: auto;
    /* Whole pixels (as the trigger): the bar's height adds to the page's, and the footer sits at its very bottom */
    height: 28px;
  }
  .scope-trigger {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
    height: 28px;
    margin-left: calc(-1 * var(--space-4));
    padding: 0 var(--space-4);
    border: 1px solid transparent;
    border-radius: var(--radius-lg);
    background: none;
    color: var(--text);
    font: inherit;
    cursor: pointer;
  }
  .scope-trigger:hover,
  .scope-trigger[aria-expanded='true'] {
    border-color: var(--border);
    background: var(--surface2);
  }
  .scope-menu {
    left: 0;
    min-width: 260px;
    max-height: 60vh;
    overflow-y: auto;
    gap: var(--space-1);
  }
  .scope-menu .menu-label {
    margin-top: var(--space-3);
    padding: 0 var(--space-4);
  }
  .scope-choice {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    width: 100%;
    padding: var(--space-2) var(--space-4);
    border: none;
    border-radius: var(--radius-md);
    background: none;
    color: var(--text);
    font: inherit;
    font-size: var(--text-md);
    text-align: left;
    cursor: pointer;
  }
  .scope-choice:hover,
  .scope-choice:focus-visible {
    background: var(--surface2);
    outline: none;
  }
  .scope-choice[aria-checked='true'] {
    font-weight: 600;
  }
  .scope-choice-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .scope-choice-note {
    font-size: var(--text-sm);
    font-weight: 400;
    color: var(--text-muted);
  }
  .scope-menu .menu-note {
    margin-top: var(--space-3);
    padding: 0 var(--space-4);
  }
  .scope-filtered {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    color: var(--accent);
  }
  .scope-done {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--green);
    font-weight: 600;
  }
  .scope-hint {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 var(--space-2);
  }
  .scope-leftovers .link-button {
    padding: 0;
    border: none;
    background: none;
    color: inherit;
    font: inherit;
    font-weight: 600;
    text-decoration: underline;
    cursor: pointer;
  }
  .scope-hint .link-button {
    padding: 0;
    border: none;
    background: none;
    color: var(--accent);
    font: inherit;
    cursor: pointer;
    text-decoration: underline;
  }
  .scope-hint code {
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-sm);
    background: var(--surface2);
    color: var(--text);
    font-size: var(--text-sm);
  }
  /* The sprint's facts (its state pill, .sprint-state, is TaskGrid's and ReleaseView's too, in app.css) */
  .sprint-name {
    font-size: 15px;
  }
  .sprint-goal,
  .sprint-release,
  .sprint-added,
  .sprint-carried {
    color: var(--text-muted);
  }
  .sprint-review-pending {
    color: var(--orange);
  }
  .sprint-due.overdue {
    color: var(--red);
    font-weight: 600;
  }
  .sprint-progress {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
  }
  .sprint-bar {
    display: inline-block;
    width: 80px;
    height: 6px;
    border-radius: var(--radius-sm);
    background: var(--border);
    overflow: hidden;
  }
  .sprint-bar > span {
    display: block;
    height: 100%;
    background: var(--green);
  }
</style>
