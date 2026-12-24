<script lang="ts">
  import { claimSummary } from '../claims';
  import { CONVERSATION_MARKS, conversationMark } from '../conversation';
  import MadeInto from '../ui/MadeInto.svelte';
  import { featureOn } from '../customization';
  import { customization } from '../customization.svelte';
  import { taskLabel } from '../keys';
  import { followInPlace } from '../new-tab-clicks';
  import ReviewLink from '../details/ReviewLink.svelte';
  import { scrollToTask } from '../scroll';
  import { dashboard } from '../state.svelte';
  import { kindStyle } from '../theme';
  import type { Task } from '../types';
  import { taskCardState } from '../card-state';
  import { cardFacts, cardNote } from '../cardfacts';
  import { markdownPlainText } from '../plain-text';
  import { noteKindLabel } from '../notes';
  import { statusLabel } from '../vocab';
  import BranchChip from '../ui/BranchChip.svelte';
  import ClashChip from '../ui/ClashChip.svelte';
  import CardChips from '../ui/CardChips.svelte';
  import SprintBadge from '../ui/SprintBadge.svelte';
  import StageChip from '../ui/StageChip.svelte';
  import TaskKey from '../ui/TaskKey.svelte';
  import TaskWaits from '../ui/TaskWaits.svelte';
  import WorkPlaceChip from '../ui/WorkPlaceChip.svelte';

  // `showSprint`: the list shows tasks of more than one sprint and doesn't group by them, so the card names its own
  let { task, showSprint = false }: { task: Task; showSprint?: boolean } = $props();

  // Its sprint and color, type, kind, claim, wait and review: the same as the Kanban card's (ATM-683)
  const card = $derived(taskCardState(task, dashboard));
  const { sprint, sprintColor: pc, stranded, kind, claim, wait, codeReview } = $derived(card);
  const ss = $derived(kindStyle(kind));
  const deps = $derived(task.dependencies ?? []);
  // The row's width (T-338): the description's start and the latest note on the left, who and when on the right
  const excerpt = $derived(task.description ? markdownPlainText(task.description) : '');
  const note = $derived(cardNote(task));
  const facts = $derived(cardFacts(task, dashboard.loadedAt));
  const ROLE = { created: 'Created by', worked: 'Worked on by', finished: 'Finished by' } as const;
  // An open issue in its conversation (ATM-1172)
  const mark = $derived(conversationMark(task));
</script>

<div class="task-card status-{task.status} kind-{kind ?? 'none'}" id="task-{task.id}" data-id={task.id}>
  <div class="task-id"><TaskKey {task} /></div>
  <div class="task-body">
    <!-- A real link to its details (ATM-698): a plain click opens them here, any other click is the browser's or the
         app's new tab -->
    <a
      class="task-name"
      href={dashboard.taskAddress(task)}
      onclick={(e) => followInPlace(e, () => dashboard.showDetail(taskLabel(task)))}>{task.name}</a
    >
    {#if excerpt}<div class="task-excerpt">{excerpt}</div>{/if}
    <div class="task-meta">
      {#if showSprint && dashboard.has('sprints')}
        <SprintBadge {sprint} color={pc} {stranded} name="task-card-sprint" />
      {/if}
      <!-- What describes it, as the user chose (ATM-905); then where it stands -->
      <CardChips {task} typed={dashboard.has('types_and_priorities')} />
      <span class="badge" style="background:{ss.bg};color:{ss.color}">{statusLabel(dashboard.vocab, task.status)}</span>
      <StageChip {task} />
      <WorkPlaceChip {task} />
      {#if mark}<span class="badge conversation-mark" data-mark={mark}>{CONVERSATION_MARKS[mark]}</span>{/if}
      <ClashChip {task} />
      <BranchChip {task} />
      {#if deps.length}
        <span class="deps-label">needs:</span>
        {#each deps as dep (dep)}
          {@const ref = dashboard.refOf(dep, task)}
          <button
            type="button"
            class="dep-link"
            data-dep={dep}
            title={ref.tip ?? (ref.task?.name || dep)}
            onclick={() => scrollToTask(dep)}><TaskKey label={ref.label} /></button
          >
        {/each}
      {/if}
    </div>
    {#if claim && dashboard.has('claims')}
      <div class="task-claim" title="Claimed by {claim.agent}">{claimSummary(claim, dashboard.loadedAt)}</div>
    {/if}
    {#if wait}
      <TaskWaits {wait} name="task-waiting" />
    {/if}
    <MadeInto {task} />
    {#if codeReview && dashboard.has('reviews') && dashboard.projectId && featureOn(customization.value, 'reviews')}
      <div class="card-review">
        <ReviewLink project={dashboard.projectId} reference={codeReview.ref} status={codeReview.status} prominent />
      </div>
    {/if}
    {#if note}
      <div class="task-note" data-kind={note.kind}>
        <span class="task-note-kind">{noteKindLabel(note.kind ?? 'note')}:</span>
        {markdownPlainText(note.text ?? '')}
      </div>
    {/if}
  </div>
  <div class="task-facts" class:empty={!facts.people.length && !facts.when && !facts.took}>
    {#each facts.people as p (p.role)}
      <div class="task-fact" data-role={p.role} title="{ROLE[p.role]} {p.who}">
        <span class="task-fact-label">{ROLE[p.role]}</span>
        <span class="task-fact-who">{p.who}</span>
      </div>
    {/each}
    {#if facts.when || facts.took}
      <div class="task-fact task-fact-time">{[facts.when, facts.took].filter(Boolean).join(' · ')}</div>
    {/if}
  </div>
  <div class="task-tags">
    <!-- An entry written as a link (T-391) shows its text: the details panel has the link -->
    {#each task.use_cases ?? [] as uc (uc)}<span class="uc-badge" title={markdownPlainText(uc)}
        >{markdownPlainText(uc)}</span
      >{/each}{#each task.requirements ?? [] as req (req)}<span class="req-badge">{markdownPlainText(req)}</span>{/each}
  </div>
</div>

<style>
  /* ATM-1144: from app.css; the row's frame (.task-card, its id, body, facts and tags) is shared with All projects' List
     and stays there. The row's width (T-338): the description's start and the latest note under the chips */
  .task-excerpt {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    margin: calc(-1 * var(--space-1)) 0 var(--space-4);
    font-size: var(--text-md);
    line-height: 18px;
    color: var(--text-muted);
  }
  .task-note {
    margin-top: var(--space-3);
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
  .task-note-kind {
    font-weight: 600;
    color: var(--text);
  }
  .task-fact-label {
    flex-shrink: 0;
    width: 84px;
  }
  .task-fact-who {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    color: var(--text);
  }
  .uc-badge {
    font-size: var(--text-xs);
    padding: var(--space-1) var(--space-3);
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--cyan) 12%, transparent);
    color: var(--cyan);
    font-family: 'SF Mono', 'Fira Code', monospace;
    cursor: pointer;
  }
  .uc-badge:hover {
    background: color-mix(in srgb, var(--cyan) 25%, transparent);
  }
  .req-badge {
    font-size: var(--text-xs);
    padding: var(--space-1) var(--space-3);
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--pink) 12%, transparent);
    color: var(--pink);
    font-family: 'SF Mono', 'Fira Code', monospace;
  }
  .deps-label {
    font-size: var(--text-xs);
    color: var(--text-muted);
    margin-right: var(--space-1);
  }
</style>
