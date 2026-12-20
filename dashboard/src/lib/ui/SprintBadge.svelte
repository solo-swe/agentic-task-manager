<script lang="ts">
  import SprintMarker from '../progress/SprintMarker.svelte';

  // A card's sprint, in the sprint's color (ATM-745: the Kanban and Task List cards' one badge); `stranded`: its sprint
  // is closed, so no loop takes the task until it is moved. `name` is the card's own class for it
  let {
    sprint,
    color,
    stranded,
    name,
  }: { sprint: string | null | undefined; color: string; stranded: boolean; name: string } = $props();
</script>

<span
  class="badge {name}"
  data-sprint={sprint ?? 'backlog'}
  class:leftover={stranded}
  title={stranded ? `${sprint} is closed: no loop takes this task until it is moved` : undefined}
  style="background:color-mix(in srgb, {color} 12.5%, transparent);color:{color}"
  >{#if stranded}<SprintMarker state="closed" />{/if}{sprint ?? 'Backlog'}</span
>

<style>
  /* ATM-1144: from app.css. Its sprint closed with the task open (T-323): outlined in the leftovers' orange */
  .badge.leftover {
    outline: 1px dashed var(--orange);
  }
</style>
