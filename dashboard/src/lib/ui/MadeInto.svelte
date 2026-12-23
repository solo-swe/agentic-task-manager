<script lang="ts">
  // The tasks an inbox item became (docs/inbox-as-tasks-design.md §4.2, ATM-1172), on its card: each by its key, with
  // what it is now, as atm derives it (`derived.made_into`); nothing for a task none were made from
  import type { Task } from '../types';

  let { task }: { task: Task } = $props();
  const made = $derived(task.derived?.made_into ?? []);
</script>

{#if made.length}
  <div class="made-into" title="The tasks it became">
    →
    {#each made as now, i (now.key)}{i ? ', ' : ''}<span
        class="made-task"
        data-made={now.key}
        data-kind={now.found ? (now.kind ?? '') : 'missing'}
        title={now.found ? now.name : 'atm can’t find this task'}>{now.key}</span
      >{/each}
  </div>
{/if}

<style>
  .made-into {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  /* What each is now: done in green, a task atm can't find in italics */
  .made-task[data-kind='done'] {
    color: var(--green);
  }
  .made-task[data-kind='missing'] {
    font-style: italic;
  }
</style>
