<script lang="ts">
  // A sprint's state at a glance (T-323): ▶ the active sprint, ✓ a closed one; a planned sprint has none
  import type { SprintState } from '../sprints';
  import Icon from '../ui/Icon.svelte';

  let { state }: { state: SprintState | undefined } = $props();
</script>

{#if state === 'active'}
  <span class="sprint-marker active" title="The active sprint" aria-label="active"><Icon name="play" size={9} /></span>
{:else if state === 'closed'}
  <span class="sprint-marker closed" title="Closed" aria-label="closed"><Icon name="check" size={11} /></span>
{/if}

<style>
  /* ATM-1144: from app.css. In the scope bar, its menu, the filters and lanes */
  .sprint-marker {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    width: 14px;
    height: 14px;
    margin-right: var(--space-1);
  }
  .sprint-marker.active {
    color: var(--green);
  }
  .sprint-marker.closed {
    color: var(--text-muted);
  }
</style>
