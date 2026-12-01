<script lang="ts">
  // An inbox item's thread and its reply box (ATM-812, docs/inbox-replies-design.md §6): each reply with its kind, who
  // and when, its text rendered as task text is (CompMD, untrusted); a question says whether it is answered, an answer
  // which question it answers. The box under it: the kind (a note; a question while the item is open; an answer,
  // picking the question), the text, Enter sends, ⇧Enter a new line. Its draft is kept on its tab, as the quick-add
  // box's is. Who may write what is atm's rule (ATM-810): what it refuses shows here.
  import { onDestroy, untrack } from 'svelte';
  import { inApp } from '../api/http';
  import { replyToItem, type InboxItem, type InboxReply } from '../api/inbox';
  import { itemName } from '../inbox-name';
  import type { ChangeResult } from '../api/review-changes';
  import { appTabs } from '../app-tabs.svelte';
  import CompMd from '../documents/CompMd.svelte';
  import { formatAgoOrDate } from '../format';
  import { replyChoices, replyOf } from '../inbox-replies';
  import { park, unpark } from '../tab-parked';

  let {
    item,
    project,
    onchanged,
  }: {
    item: InboxItem;
    project: string;
    /** A reply sent, or refused: the page shows what atm said, and asks for the inbox again; whether it was made */
    onchanged: (result: ChangeResult) => Promise<boolean>;
  } = $props();

  const replies = $derived(item.replies ?? []);
  const choices = $derived(replyChoices(item));

  // The draft, kept on the tab it was written on (docs/tabs-and-navigation-design.md §4.2), by item
  const shownOn = untrack(() => (inApp ? appTabs.active || undefined : undefined));
  const draftKey = untrack(() => `inbox-reply-${item.id}`);
  const kept = unpark<{ kind: string; body: string }>(shownOn, draftKey);
  let body = $state(kept?.body ?? '');
  let kind = $state(kept?.kind ?? 'note');
  onDestroy(() => {
    if (body) park(shownOn, draftKey, { kind, body });
  });
  // A kind the item no longer offers (its question answered, the item decided): a note
  $effect(() => {
    if (!choices.some((c) => c.value === kind)) kind = 'note';
  });

  let sending = $state(false);
  async function send() {
    const text = body.trim();
    if (!text || sending) return;
    sending = true;
    if (await onchanged(await replyToItem(project, item.id, { ...replyOf(kind), body: text }))) {
      body = '';
      kind = 'note';
    }
    sending = false;
  }

  function onkey(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      void send();
    }
  }

  const ago = (at: string | undefined) => (at ? formatAgoOrDate(at, Date.now()) : '');
  /** What a reply is, in words: a question answered or not, the question an answer answers */
  function replyLabel(reply: InboxReply): string {
    if (reply.kind === 'question') return reply.open ? 'question, open' : 'question, answered';
    if (reply.kind === 'answer') return reply.answers ? `answer to ${reply.answers}` : 'answer';
    return 'note';
  }
</script>

<section class="inbox-thread" id="inbox-thread-{item.id}" aria-label="{itemName(item)}: thread">
  {#if replies.length}
    <ol class="inbox-replies">
      {#each replies as reply (reply.id)}
        <li
          class="inbox-reply"
          data-reply={reply.id}
          data-kind={reply.kind}
          data-open={reply.kind === 'question' ? String(!!reply.open) : undefined}
        >
          <div class="inbox-reply-head">
            <span class="inbox-reply-id">{reply.id}</span>
            <span class="inbox-reply-kind">{replyLabel(reply)}</span>
            <span>{reply.by ?? ''}{reply.from_project ? ` (${reply.from_project})` : ''}</span>
            <span title={reply.at}>{ago(reply.at)}</span>
          </div>
          <div class="inbox-reply-body"><CompMd text={reply.body} /></div>
        </li>
      {/each}
    </ol>
  {/if}
  <form
    class="inbox-reply-box"
    onsubmit={(e) => {
      e.preventDefault();
      void send();
    }}
  >
    <select class="inbox-reply-kind-choice" aria-label="What the reply is" bind:value={kind}>
      {#each choices as choice (choice.value)}<option value={choice.value}>{choice.label}</option>{/each}
    </select>
    <textarea
      class="inbox-reply-text"
      rows="2"
      placeholder="Reply… (Enter sends, ⇧Enter a new line)"
      aria-label="Reply to {itemName(item)}"
      bind:value={body}
      onkeydown={onkey}></textarea>
    <button type="submit" class="inbox-reply-send" disabled={sending || !body.trim()}>Reply</button>
  </form>
</section>

<style>
  .inbox-thread {
    border-left: 2px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    padding-left: var(--space-5);
  }
  .inbox-replies {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .inbox-reply-head {
    color: var(--text-muted);
    display: flex;
    flex-wrap: wrap;
    font-size: var(--text-xs);
    gap: var(--space-3);
  }
  .inbox-reply-id {
    font-family: 'SF Mono', Menlo, Consolas, monospace;
  }
  .inbox-reply-kind {
    font-weight: 600;
  }
  .inbox-reply[data-open='true'] .inbox-reply-kind {
    color: var(--accent);
  }
  .inbox-reply-box {
    align-items: flex-start;
    display: flex;
    gap: var(--space-3);
  }
  .inbox-reply-kind-choice,
  .inbox-reply-send {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    color: var(--text);
    font: inherit;
    font-size: var(--text-sm);
    height: 28px;
    padding: 0 var(--space-3);
  }
  .inbox-reply-send {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
    cursor: pointer;
  }
  .inbox-reply-send:disabled {
    cursor: default;
    opacity: 0.5;
  }
  .inbox-reply-text {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    color: var(--text);
    flex: 1;
    font: inherit;
    min-width: 0;
    padding: var(--space-3) var(--space-4);
    resize: vertical;
  }
  .inbox-reply-text:focus {
    border-color: var(--accent);
    outline: none;
  }
</style>
