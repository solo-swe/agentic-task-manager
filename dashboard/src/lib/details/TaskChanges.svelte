<script lang="ts">
  // A task's history and undo in its details (ATM-1246): Undo takes its last change back and Redo makes the last undone
  // one again, from the user's own undo list (ATM-1244), through atm's rules: what atm refuses (no way back, a field set
  // since) is said here. Below them, who changed which fields and when, where the store keeps a history (sidedb); a
  // store that keeps none shows none. Asked again with each change atm tells of.
  import type { TaskChangesAnswer } from '$generated/api';
  import { undoTask } from '../api/task-edits';
  import { formatAgoOrDate } from '../format';
  import { dashboard } from '../state.svelte';
  import type { Collection } from '../collections';
  import type { Task } from '../types';
  import { changeName, loadTaskChanges } from './task-changes';

  let {
    task,
    collection = 'tasks',
    onshown,
  }: {
    task: Task;
    collection?: Collection;
    /** Told whether it shows anything: the details' rail has an entry for it then */
    onshown?: (shown: boolean) => void;
  } = $props();

  const key = $derived(task.key ?? task.id);
  let answer = $state.raw<TaskChangesAnswer | null>(null);
  let busy = $state(false);
  let problem = $state<string | null>(null);
  let asked = 0;

  $effect(() => {
    void dashboard.dataVersion;
    const project = dashboard.projectId;
    const of = key;
    const from = collection;
    if (!project || !of) return;
    const mine = ++asked;
    loadTaskChanges(project, of, from).then(
      (got) => {
        if (mine === asked) answer = got;
      },
      (e: unknown) => console.error('Loading the task’s history failed:', e),
    );
  });

  async function run(way: 'undo' | 'redo') {
    const project = dashboard.projectId;
    if (!project || !key || busy) return;
    busy = true;
    const result = await undoTask(project, key, way);
    problem = result.ok ? null : result.message;
    if (result.ok) await dashboard.loader.reload();
    busy = false;
  }

  const revisions = $derived(answer?.history?.revisions ?? []);
  const showing = $derived(!!answer && !!(answer.undo || answer.redo || answer.history || problem));
  $effect(() => onshown?.(showing));
  const ago = (at: string | null) => (at ? formatAgoOrDate(at, dashboard.loadedAt) : '');
</script>

{#if answer && showing}
  <div class="detail-section" id="detail-changes">
    <div class="label">History</div>
    {#if answer.undo || answer.redo}
      <div class="changes-actions">
        {#if answer.undo}
          <button class="btn btn-sm" id="detail-undo" disabled={busy} onclick={() => run('undo')}
            >Undo {changeName(answer.undo)}</button
          >
        {/if}
        {#if answer.redo}
          <button class="btn btn-sm" id="detail-redo" disabled={busy} onclick={() => run('redo')}
            >Redo {changeName(answer.redo)}</button
          >
        {/if}
      </div>
    {/if}
    {#if problem}<p class="changes-problem" role="alert">{problem}</p>{/if}
    {#if answer.history}
      <ul class="changes-revisions" id="detail-revisions">
        {#each revisions as revision (revision.name)}
          <li class="changes-revision" data-revision={revision.name}>
            <span class="changes-by">{revision.author ?? 'someone'}</span>
            <span class="changes-at" title={revision.at ?? ''}>{ago(revision.at)}</span>
            <span class="changes-fields">{revision.changed ? revision.changed.join(', ') : 'fields unknown'}</span>
          </li>
        {:else}
          <li class="changes-revision detail-muted">No changes recorded</li>
        {/each}
      </ul>
      {#if answer.history.more}<p class="detail-muted changes-more">Older changes not shown</p>{/if}
    {/if}
  </div>
{/if}

<style>
  .changes-actions {
    display: flex;
    gap: var(--space-2);
    margin-bottom: var(--space-2);
  }
  .changes-problem {
    color: var(--red);
    font-size: var(--text-sm);
    margin: 0 0 var(--space-2);
  }
  .changes-revisions {
    list-style: none;
    margin: 0;
    padding: 0;
    font-size: var(--text-sm);
  }
  .changes-revision {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    padding: var(--space-1) 0;
  }
  .changes-by {
    font-weight: 600;
  }
  .changes-at,
  .changes-more {
    color: var(--text-muted);
  }
</style>
