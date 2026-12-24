<script lang="ts">
  import { stageOf } from '../stages';
  import type { Task } from '../types';
  import { workPlaceOf } from '../work-place';
  import Icon from './Icon.svelte';

  // Where the task's work is (ATM-1217): its release, its branch, or that the base has it. "In main" says no more than
  // the stage chip's Merged beside it, so it is left out then
  let { task }: { task: Task } = $props();
  const place = $derived(workPlaceOf(task));
  const shown = $derived(place && !(place.kind === 'merged' && stageOf(task) === 'merged') ? place : null);
</script>

{#if shown}
  <span class="work-place-chip" data-place={shown.kind} title={shown.sentence}
    ><Icon name={shown.kind === 'released' ? 'tag' : 'git-branch'} size={11} />{shown.chip}</span
  >
{/if}

<style>
  .work-place-chip {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    max-width: 160px;
    overflow: hidden;
    font-family: 'SF Mono', 'Fira Code', monospace;
    font-size: var(--text-xs);
    padding: var(--space-1) var(--space-3);
    border-radius: var(--radius-lg);
    color: var(--text-muted);
    background: color-mix(in srgb, var(--text-muted) 12%, transparent);
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .work-place-chip[data-place='released'],
  .work-place-chip[data-place='merged'] {
    color: var(--green);
    background: color-mix(in srgb, var(--green) 12%, transparent);
  }
  .work-place-chip :global(.icon) {
    flex: none;
  }
</style>
