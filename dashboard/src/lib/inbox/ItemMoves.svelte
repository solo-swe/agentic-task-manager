<script lang="ts">
  // An inbox item's moves as its details' actions (docs/inbox-as-tasks-design.md §5, ATM-1172): Discard, asking the
  // reason, while it is open; Restore once it is discarded. Inject stays the triage skill's. A status move on the task's
  // route (ATM-1182), as the user; atm decides who may move it (a person restores), and what it refuses is said here.
  import type { ChangeResult } from '../api/review-changes';
  import { moveItem } from '../api/task-edits';
  import { dashboard } from '../state.svelte';
  import type { Task } from '../types';
  import Dialog from '../ui/Dialog.svelte';
  import { taskKind } from '../vocab';

  let { task }: { task: Task } = $props();

  const key = $derived(task.key ?? task.id);
  // What the route takes: its `IN-<n>`, by its number (or the one its key ends with)
  const item = $derived(`IN-${task.number ?? Number(/-(\d+)$/.exec(key)?.[1] ?? 0)}`);
  const kind = $derived(taskKind(task));
  let discarding = $state(false);
  let reason = $state('');
  let busy = $state(false);
  let problem = $state<string | null>(null);

  async function changed(result: ChangeResult): Promise<boolean> {
    busy = false;
    if (!result.ok) {
      problem = result.message;
      return false;
    }
    problem = null;
    await dashboard.loader.reload();
    return true;
  }

  async function discard() {
    const project = dashboard.projectId;
    if (!project || !reason.trim() || busy) return;
    busy = true;
    if (await changed(await moveItem(project, item, { status: 'discarded', reason: reason.trim() }))) {
      discarding = false;
      reason = '';
    }
  }

  async function restore() {
    const project = dashboard.projectId;
    if (!project || busy) return;
    busy = true;
    await changed(await moveItem(project, item, { status: 'created' }));
  }
</script>

{#if kind === 'todo'}
  <button
    class="item-button"
    id="detail-discard"
    title="Discard the item, saying why"
    onclick={() => (discarding = true)}>Discard</button
  >
{:else if kind === 'skipped'}
  <button
    class="item-button"
    id="detail-restore"
    title="Bring the item back"
    disabled={busy}
    onclick={() => void restore()}>Restore</button
  >
{/if}
{#if problem}<span class="item-move-problem" role="alert">{problem}</span>{/if}

<Dialog id="inbox-discard" title="Discard {key}" open={discarding} onclose={() => (discarding = false)}>
  <form
    class="item-discard"
    onsubmit={(e) => {
      e.preventDefault();
      void discard();
    }}
  >
    <label for="inbox-discard-reason">Why? It stays in the inbox’s Discarded, and can be restored.</label>
    <textarea id="inbox-discard-reason" class="item-discard-reason" rows="3" bind:value={reason}></textarea>
    <div class="item-discard-actions">
      <button type="button" class="item-button" onclick={() => (discarding = false)}>Cancel</button>
      <button type="submit" class="item-button primary" id="inbox-discard-confirm" disabled={busy || !reason.trim()}
        >Discard</button
      >
    </div>
  </form>
</Dialog>

<style>
  .item-move-problem {
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
  .item-discard {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }
  .item-discard-reason {
    padding: var(--space-4) var(--space-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font: inherit;
    resize: vertical;
  }
  .item-discard-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-3);
  }
  .item-button {
    padding: var(--space-2) var(--space-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: var(--text-sm);
    cursor: pointer;
  }
  .item-button.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }
  .item-button:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
