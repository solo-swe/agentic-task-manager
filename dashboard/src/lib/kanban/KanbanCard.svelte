<script lang="ts">
  import { claimSummary } from '../claims';
  import { CONVERSATION_MARKS, conversationMark } from '../conversation';
  import MadeInto from '../ui/MadeInto.svelte';
  import { featureOn } from '../customization';
  import { customization } from '../customization.svelte';
  import { taskLabel } from '../keys';
  import { followInPlace } from '../new-tab-clicks';
  import ReviewLink from '../details/ReviewLink.svelte';
  import type { KanbanCard } from '../kanban';
  import { dashboard } from '../state.svelte';
  import { taskCardState } from '../card-state';
  import { REVIEW_STATE_LABELS } from '../review';
  import { priorityOf } from '../vocab';
  import BranchChip from '../ui/BranchChip.svelte';
  import ClashChip from '../ui/ClashChip.svelte';
  import CardChips from '../ui/CardChips.svelte';
  import SprintBadge from '../ui/SprintBadge.svelte';
  import StageChip from '../ui/StageChip.svelte';
  import TaskKey from '../ui/TaskKey.svelte';
  import TaskWaits from '../ui/TaskWaits.svelte';
  import WorkPlaceChip from '../ui/WorkPlaceChip.svelte';

  // `showSprint`: the board shows tasks of more than one sprint, so the card names its own (SR-7.3)
  let { card, showSprint = false }: { card: KanbanCard; showSprint?: boolean } = $props();
  const task = $derived(card.task);
  // Its sprint and color, type, kind, claim, wait and review: the same as the Task List card's (ATM-683); a link on
  // the card for its code review opens the review, not the task
  const state = $derived(taskCardState(task, dashboard));
  const { sprint, sprintColor: pc, stranded, kind, claim, wait, codeReview } = $derived(state);
  // The tasks it waits for, by their keys (ADR-007)
  const waitingOn = $derived(
    card.readiness && !card.readiness.ready
      ? card.readiness.waitingOn.map((id) => dashboard.refOf(id, task).label).join(', ')
      : '',
  );
  const href = $derived(dashboard.taskAddress(task));
  // What the collection's policy shows (ATM-1172): an inbox item has no sprint, claim, loop or review; its
  // conversation's state and its tasks instead
  const loop = $derived(dashboard.has('claims'));
  const reviewed = $derived(dashboard.has('reviews'));
  const mark = $derived(conversationMark(task));
</script>

<div
  class="kanban-card status-{task.status} kind-{kind ?? 'none'}"
  class:next-up={card.nextUp}
  data-id={task.id}
  data-type={task.type}
  data-priority={priorityOf(dashboard.vocab, task)}
>
  <div class="kanban-card-top">
    <span class="kanban-card-id"><TaskKey {task} /></span>
    {#if showSprint && dashboard.has('sprints')}
      <SprintBadge {sprint} color={pc} {stranded} name="kanban-card-sprint" />
    {/if}
    <!-- What describes it, as the user chose (ATM-905); then where it stands, when that applies -->
    <CardChips {task} compact typed={dashboard.has('types_and_priorities')} />
    <StageChip {task} />
    <WorkPlaceChip {task} />
    {#if mark}<span class="badge conversation-mark" data-mark={mark}>{CONVERSATION_MARKS[mark]}</span>{/if}
    <ClashChip {task} />
    {#if reviewed && kind === 'review' && task.review_state && task.review_state !== 'waiting'}
      <span class="badge review-state-chip" data-review-state={task.review_state}
        >{REVIEW_STATE_LABELS[task.review_state] ?? task.review_state}</span
      >
    {/if}
    {#if task.with === 'user'}<span class="badge with-user-chip" title="Done together with you">with you</span>{/if}
    <BranchChip {task} />
    {#if loop && card.nextUp}<span class="kanban-next-up">Next up</span>{/if}
  </div>
  <!-- A real link to its details (ATM-698): Copy Link, ⌘-click and a middle click work as on any link; a plain
       click opens them here. It covers the card (`.card-link`), under the card's own links -->
  <a
    class="kanban-card-name card-link"
    {href}
    onclick={(e) => followInPlace(e, () => dashboard.showDetail(taskLabel(task)))}>{task.name}</a
  >
  {#if loop && claim}
    <div class="kanban-claim" title="Claimed by {claim.agent}">{claimSummary(claim, dashboard.loadedAt)}</div>
  {/if}
  {#if wait}
    <TaskWaits {wait} name="kanban-waiting" />
  {/if}
  {#if reviewed && codeReview && dashboard.projectId && featureOn(customization.value, 'reviews')}
    <div class="card-review">
      <ReviewLink project={dashboard.projectId} reference={codeReview.ref} status={codeReview.status} prominent />
    </div>
  {/if}
  <MadeInto {task} />
  {#if loop && card.readiness}
    {#if card.readiness.ready}
      <div class="kanban-readiness ready">Ready</div>
    {:else}
      <div class="kanban-readiness waiting">Waiting on {waitingOn}</div>
    {/if}
  {/if}
</div>
