<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import { commentOnTask, resolveThread } from '../api/task-edits';
  import type { ChangeResult } from '../api/review-changes';
  import { threadsOf, writerOf } from '../conversation';
  import CompMd from '../documents/CompMd.svelte';
  import { formatAgoOrDate } from '../format';
  import { shownTab } from '../shown-tab';
  import { dashboard } from '../state.svelte';
  import { park, unpark } from '../tab-parked';
  import type { Task } from '../types';

  let { task, writable }: { task: Task; writable: boolean } = $props();

  const threads = $derived(threadsOf(task));
  const key = $derived(task.key ?? task.id);
  type ConversationLeft = { drafts: Record<string, string>; issue: boolean };
  const shownOn = untrack(shownTab);
  const parkedAs = untrack(() => `task-conversation:${key}`);
  const left = unpark<ConversationLeft>(shownOn, parkedAs);
  let drafts = $state<Record<string, string>>(left?.drafts ?? {});
  let issue = $state(left?.issue ?? false);
  onDestroy(() => {
    if (issue || Object.values(drafts).some((d) => d.trim()))
      park(shownOn, parkedAs, { drafts, issue } satisfies ConversationLeft);
  });
  let busy = $state(false);
  let problem = $state<string | null>(null);

  async function changed(result: ChangeResult): Promise<boolean> {
    if (!result.ok) {
      problem = result.message;
      return false;
    }
    problem = null;
    await dashboard.loader.reload();
    return true;
  }

  async function write(thread: string) {
    const text = (drafts[thread] ?? '').trim();
    const project = dashboard.projectId;
    if (!text || !project || busy) return;
    busy = true;
    const comment = thread ? { text, reply_to: thread } : { text, ...(issue ? { issue: true } : {}) };
    if (await changed(await commentOnTask(project, key, comment))) {
      drafts[thread] = '';
      if (!thread) issue = false;
    }
    busy = false;
  }

  async function resolve(thread: string) {
    const project = dashboard.projectId;
    if (!project || busy) return;
    busy = true;
    await changed(await resolveThread(project, key, thread));
    busy = false;
  }

  const ago = (at: string | undefined) => (at ? formatAgoOrDate(at, dashboard.loadedAt) : '');
</script>

<div class="conversation" id="detail-conversation">
  {#each threads as thread (thread.id)}
    <div class="conversation-thread" data-thread={thread.id} data-issue={thread.issue}>
      {#each thread.comments as comment (comment.id)}
        {#if comment.resolved}
          <p class="conversation-event">Resolved by {writerOf(comment)} · {ago(comment.at)}</p>
        {:else}
          <div class="conversation-comment" data-comment={comment.id}>
            <div class="conversation-head">
              <span class="conversation-by">{writerOf(comment)}</span>
              <span class="conversation-at" title={comment.at}>{ago(comment.at)}</span>
              {#if comment.issue === true}<span class="badge conversation-issue">Issue</span>{/if}
            </div>
            {#if comment.text}<div class="conversation-text"><CompMd text={comment.text} /></div>{/if}
          </div>
        {/if}
      {/each}
      {#if writable}
        <div class="conversation-reply">
          <textarea
            class="conversation-box"
            rows="1"
            aria-label="Reply to {thread.id}"
            placeholder="Reply…"
            bind:value={drafts[thread.id]}></textarea>
          <button
            class="conversation-button"
            data-action="reply"
            disabled={busy || !(drafts[thread.id] ?? '').trim()}
            onclick={() => void write(thread.id)}>Reply</button
          >
          {#if thread.issue}
            <button
              class="conversation-button"
              data-action="resolve"
              disabled={busy}
              onclick={() => void resolve(thread.id)}>Resolve</button
            >
          {/if}
        </div>
      {/if}
    </div>
  {:else}
    <p class="conversation-empty">No conversation yet.</p>
  {/each}
  {#if writable}
    <div class="conversation-new">
      <textarea
        class="conversation-box"
        id="conversation-new"
        rows="2"
        aria-label="Start a thread"
        placeholder="Start a thread…"
        bind:value={drafts['']}></textarea>
      <div class="conversation-new-actions">
        <label class="conversation-issue-box"
          ><input type="checkbox" id="conversation-issue" bind:checked={issue} /> Issue: needs an outcome</label
        >
        <button
          class="conversation-button primary"
          id="conversation-start"
          disabled={busy || !(drafts[''] ?? '').trim()}
          onclick={() => void write('')}>Comment</button
        >
      </div>
    </div>
  {/if}
  {#if problem}<p class="conversation-problem" role="alert">{problem}</p>{/if}
</div>

<style>
  .conversation {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }
  .conversation-thread {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-4) var(--space-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }
  .conversation-thread[data-issue='true'] {
    border-color: var(--accent);
  }
  .conversation-head {
    display: flex;
    gap: var(--space-3);
    align-items: baseline;
    font-size: var(--text-sm);
  }
  .conversation-by {
    font-weight: 600;
  }
  .conversation-at,
  .conversation-event,
  .conversation-empty,
  .conversation-problem {
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
  .conversation-event,
  .conversation-empty {
    margin: 0;
  }
  .conversation-issue {
    color: var(--accent);
  }
  .conversation-reply,
  .conversation-new-actions {
    display: flex;
    gap: var(--space-3);
    align-items: flex-start;
  }
  .conversation-new {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .conversation-new-actions {
    justify-content: space-between;
    align-items: center;
  }
  .conversation-box {
    flex: 1;
    min-width: 0;
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font: inherit;
    resize: vertical;
  }
  .conversation-box:focus {
    outline: none;
    border-color: var(--accent);
  }
  .conversation-issue-box {
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
  .conversation-button {
    padding: var(--space-2) var(--space-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: var(--text-sm);
    cursor: pointer;
  }
  .conversation-button.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }
  .conversation-button:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
