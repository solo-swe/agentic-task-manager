<script lang="ts">
  import { clashSource } from '../clash-source.svelte';
  import { clashesOf } from '../clashes';
  import type { Task } from '../types';

  // A task with a clash for a person to settle (ATM-1233): which fields, in its title; nothing otherwise
  let { task }: { task: Task } = $props();
  const fields = $derived(clashesOf(clashSource.current, task.id).map((c) => c.field));
</script>

{#if fields.length}
  <span
    class="badge clash-chip"
    data-clashes={fields.length}
    title="Written differently on two machines, for you to settle: {fields.join(', ')}">Conflict</span
  >
{/if}

<style>
  .clash-chip {
    background: color-mix(in srgb, var(--red) 18%, var(--surface));
    color: var(--red);
  }
</style>
