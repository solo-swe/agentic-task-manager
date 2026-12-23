<script lang="ts">
  // *Asked of you* (ATM-814, docs/inbox-replies-design.md §4): on this project's Inbox page, the items it left in the
  // user's other projects that wait on an answer from here, read across the registered projects. Each says the
  // project it is in, the item and its open questions, and links to that project's inbox, where it is answered (as a
  // person there, ATM-810's rule). Shown only when there is one; asked again with the page's inbox.
  import { untrack } from 'svelte';
  import type { AskedItem } from '$generated/api';
  import { loadAsked } from '../api/inbox';
  import { itemName } from '../inbox-name';
  import type { Validators } from '../api/http';
  import CompMd from '../documents/CompMd.svelte';
  import { latest } from '../latest';
  import { itemAddress } from '../sidebar';
  import { dashboard } from '../state.svelte';

  let { project, refresh = 0 }: { project: string; refresh?: number } = $props();

  let asked = $state.raw<AskedItem[]>([]);
  let validators: Validators | undefined;
  let askedFor = '';
  const loads = latest();

  async function load() {
    const id = project;
    if (id !== askedFor) [validators, asked] = [undefined, []];
    askedFor = id;
    const ask = loads.ask();
    try {
      const result = await loadAsked(id, undefined, validators);
      if (ask.current() && !result.unchanged) [asked, validators] = [result.asked, result.validators];
    } catch (e) {
      // Another project's inbox is extra: this page works without it (logged only)
      console.error('Asking what other projects ask of this one failed:', e);
    } finally {
      ask.done();
    }
  }
  // Asked for this project, and again each time the page asks for its own inbox
  $effect(() => {
    void [project, refresh];
    untrack(() => void load());
  });

  /** The open questions on an item, in its thread's order */
  const questionsOf = (entry: AskedItem) => (entry.item.replies ?? []).filter((r) => r.kind === 'question' && r.open);
  const firstLine = (text: string) =>
    text
      .trim()
      .split('\n')[0]
      .replace(/^#+\s*/, '');
</script>

{#if asked.length}
  <section class="inbox-asked" id="inbox-asked" aria-labelledby="inbox-asked-heading">
    <h2 class="inbox-asked-heading" id="inbox-asked-heading">Asked of you</h2>
    <p class="inbox-asked-lead">
      Questions other projects ask about what this one left in their inbox. Answer them there.
    </p>
    <ul class="inbox-asked-items">
      {#each asked as entry (`${entry.project}:${entry.item.id}`)}
        <li class="inbox-asked-item" data-project={entry.project} data-item={entry.item.id}>
          <div class="inbox-asked-head">
            <span class="inbox-asked-project">{entry.project_name}</span>
            <span class="inbox-id">{itemName(entry.item)}</span>
            <span class="inbox-asked-title">{firstLine(entry.item.text ?? '')}</span>
            {#if itemAddress(dashboard.workspace, entry.project, 'inbox')}
              <a class="inbox-asked-open" href={itemAddress(dashboard.workspace, entry.project, 'inbox')}
                >Answer in {entry.project_name}'s inbox</a
              >
            {/if}
          </div>
          {#each questionsOf(entry) as question (question.id)}
            <div class="inbox-asked-question" data-reply={question.id}>
              <span class="inbox-asked-by">{question.id} · {question.by ?? ''}</span>
              <CompMd text={question.body ?? ''} />
            </div>
          {/each}
        </li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  .inbox-asked {
    border: 1px solid var(--accent);
    border-radius: var(--radius-lg);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-6) var(--space-7);
  }
  .inbox-asked-heading {
    font-size: var(--text-md);
    margin: 0;
  }
  .inbox-asked-lead {
    color: var(--text-muted);
    font-size: var(--text-sm);
    margin: 0;
  }
  .inbox-asked-items {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .inbox-asked-head {
    align-items: baseline;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4);
  }
  .inbox-asked-project {
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    font-size: var(--text-xs);
    padding: 0 var(--space-3);
  }
  .inbox-id {
    color: var(--text-muted);
    font-family: 'SF Mono', Menlo, Consolas, monospace;
  }
  .inbox-asked-title {
    font-weight: 600;
  }
  .inbox-asked-open {
    color: var(--accent);
    font-size: var(--text-sm);
    margin-left: auto;
  }
  .inbox-asked-question {
    border-left: 2px solid var(--border);
    padding-left: var(--space-5);
  }
  .inbox-asked-by {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
</style>
