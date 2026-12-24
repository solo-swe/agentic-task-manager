<script lang="ts">
  import { dashboard } from '../state.svelte';
  import type { Task } from '../types';
  import Icon from './Icon.svelte';

  // The branch a task is shown from, when a linked git worktree has it further along than the main one (T-179);
  // nothing otherwise: as atm's view says (ATM-1242), or as the loaded tasks were merged
  let { task }: { task: Task } = $props();
  const branch = $derived(task.derived?.from_worktree ?? dashboard.branches.get(task.id));
</script>

{#if branch}
  <span class="branch-chip" data-branch={branch} title="As on branch {branch} (a git worktree of this project)"
    ><Icon name="git-branch" size={11} />{branch}</span
  >
{/if}

<style>
  /* ATM-1144: from app.css */
  .branch-chip {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    max-width: 160px;
    overflow: hidden;
    font-family: 'SF Mono', 'Fira Code', monospace;
    font-size: var(--text-xs);
    padding: var(--space-1) var(--space-3);
    border-radius: var(--radius-lg);
    color: var(--cyan);
    background: color-mix(in srgb, var(--cyan) 12%, transparent);
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .branch-chip :global(.icon) {
    flex: none;
  }
</style>
