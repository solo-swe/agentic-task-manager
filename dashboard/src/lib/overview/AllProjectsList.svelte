<script lang="ts">
  // All's List (ATM-752, docs/sidebar-overhaul-design.md §1: the Tasks item's List for All projects): the Omniboard's
  // tasks as a list, grouped by their column, a row per task with its project. The same tasks as the board (each
  // project's summary: what is ready, at work, waiting and done lately, in the active sprints or all of them), the same
  // search and options, but no cap per column: every card the summaries carry, and "+ N more" for what they leave out
  // (they carry a project's first cards of each column). A row opens the task's details over the list, as a card does.
  import { allBoard, cardStatus, type AllBoardCard } from '../allboard';
  import { projectColor, projectColors } from '../project-colors';
  import { boardSearch } from './board-search.svelte';
  import type { ProjectEntry } from '../load';
  import { dashboard } from '../state.svelte';
  import { followInPlace } from '../new-tab-clicks';
  import { withTask } from '../routes';
  import { kindStyle, priorityStyle, typeStyle } from '../theme';
  import { DEFAULT_VOCABULARY, priorityRank } from '../vocab';
  import ProjectLogo from '../ui/ProjectLogo.svelte';
  import TaskKey from '../ui/TaskKey.svelte';
  import ReviewLink from '../details/ReviewLink.svelte';

  let { projects }: { projects: ProjectEntry[] } = $props();

  const search = boardSearch(() => projects);
  // The board's columns without its cap: each a group of rows, with what the summaries leave out ("+ N more")
  const groups = $derived(
    allBoard(projects, Infinity, search.match, dashboard.boardScope).filter((g) => g.cards.length || g.more.length),
  );
  const tasksText = (n: number) => `${n} ${n === 1 ? 'task' : 'tasks'}`;
  // Each project's color (ATM-795), as on the board: its chip's monogram
  const colors = $derived(
    projectColors(
      projects.map((p) => p.id),
      dashboard.projectColorPicks,
    ),
  );
  const colorOf = (id: string) => projectColor(colors.get(id) ?? 0);

  function open(row: AllBoardCard) {
    void dashboard.openOnBoard(row.project.id, row.card.id);
  }
</script>

<div class="all-list" id="all-list">
  {#each groups as group (group.id)}
    <section class="list-group" data-group={group.id}>
      <header class="list-group-header">
        <strong class="list-group-name">{group.label}</strong>
        <span class="list-group-count"
          >{search.match ? `${group.cards.length} of ${group.total}` : tasksText(group.total)}</span
        >
      </header>
      <!-- Cards as a project's List draws them (TaskCard, Hakan in CR-228): its key, its name and chips, who and when at
           its right; from what the summaries carry, so no description, notes or dependencies' links -->
      <div class="task-grid all-list-rows">
        {#each group.cards as row (row.project.id + '/' + row.card.id)}
          {@const card = row.card}
          {@const ts = typeStyle(card.type ?? '')}
          {@const ks = kindStyle(group.id)}
          {@const line = cardStatus(card, group.id, dashboard.loadedAt)}
          <div
            class="task-card kind-{group.id} all-list-row"
            data-id={card.id}
            data-project={row.project.id}
            style:--project-color={colorOf(row.project.id)}
          >
            <div class="task-id"><TaskKey task={card} /></div>
            <div class="task-body">
              <a
                class="task-name all-list-name card-link"
                href={withTask(dashboard.projectAddress(row.project.id), card.key ?? card.id)}
                onclick={(e) => followInPlace(e, () => open(row))}>{card.name}</a
              >
              <div class="task-meta">
                <button
                  class="board-project-chip"
                  title="Open {row.project.name}"
                  data-project-menu={row.project.id}
                  onclick={() => dashboard.openProject(row.project.id)}
                  ><ProjectLogo project={row.project} size={14} /><span class="board-project-name"
                    >{row.project.name}</span
                  ></button
                >
                {#if card.sprint}<span class="badge all-list-sprint" title="Sprint: {card.sprint}">{card.sprint}</span
                  >{/if}
                {#if card.type}<span class="badge" style="background:{ts.bg};color:{ts.color}">{card.type}</span>{/if}
                <span class="badge" style="background:{ks.bg};color:{ks.color}">{group.label}</span>
                {#if card.priority}
                  {@const ps = priorityStyle(priorityRank(DEFAULT_VOCABULARY, card.priority))}
                  <span
                    class="badge priority-badge"
                    data-priority={card.priority}
                    style="background:{ps.bg};color:{ps.color}">{card.priority}</span
                  >
                {/if}
                {#if card.labels.length}
                  <span class="label-chips"
                    >{#each card.labels as label (label)}<span class="label-chip" data-label={label}>{label}</span
                      >{/each}</span
                  >
                {/if}
              </div>
              <!-- Its code review, as a project's card links it (ATM-832, from the summary) -->
              {#if group.id === 'review' && card.review}
                <div class="card-review">
                  <ReviewLink
                    project={row.project.id}
                    reference={card.review.ref}
                    status={card.review.status}
                    prominent
                  />
                </div>
              {/if}
            </div>
            <div class="task-facts" class:empty={!line}>
              {#if line}<div class="task-fact task-fact-time all-list-status">{line}</div>{/if}
            </div>
            <div class="task-tags"></div>
          </div>
        {/each}
      </div>
      {#each group.more as more (more.project.id)}
        <button
          class="kanban-show-all board-more"
          data-project={more.project.id}
          title="Open {more.project.name}'s board"
          onclick={() => dashboard.openProject(more.project.id, { view: 'kanban' })}
          >+ {more.count} more in {more.project.name}</button
        >
      {/each}
    </section>
  {:else}
    <p class="kanban-empty" id="all-list-empty">
      {search.match
        ? 'No task matches the search'
        : dashboard.boardScope === 'active'
          ? 'Nothing in the active sprints: no task ready, at work, waiting or done lately'
          : 'Nothing to list: no task ready, at work, waiting or done lately'}
    </p>
  {/each}
</div>

<style>
  .all-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
  }
  /* The cards are a project's List's (app.css: .task-grid, .task-card); the sprint a quiet chip */
  .all-list-sprint {
    color: var(--text-muted);
    background: var(--surface2);
  }
</style>
