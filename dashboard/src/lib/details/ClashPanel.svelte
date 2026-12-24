<script lang="ts">
  import type { ClashValue, FieldClash } from '$generated/api';
  import { settleClash } from '../api/task-edits';
  import { clashSource } from '../clash-source.svelte';
  import { clashesOf, valueText } from '../clashes';
  import { formatDateTime } from '../format';
  import { dashboard } from '../state.svelte';
  import type { Task } from '../types';

  // A task's clashes (ATM-1233): each field two machines wrote differently, the value kept for now and each side's,
  // for the person to settle with a side or a value of their own. Nothing when it has none
  let { task }: { task: Task } = $props();
  const clashes = $derived(clashesOf(clashSource.current, task.id));

  /** Per clash: the side picked (its index), or -1 for the person's own text */
  let picked = $state<Record<string, number>>({});
  let own = $state<Record<string, string>>({});
  let refused = $state<Record<string, string>>({});
  let settling = $state<string | null>(null);

  const choice = (c: FieldClash) => picked[c.id] ?? 0;
  const chosen = (c: FieldClash): ClashValue | null =>
    choice(c) < 0 ? (own[c.id] ?? '') : (c.sides[choice(c)]?.value ?? null);

  async function settle(c: FieldClash) {
    const project = dashboard.projectId;
    if (!project) return;
    settling = c.id;
    const value = chosen(c);
    const result = await settleClash(project, { clash: c.id, ...(value === null ? {} : { value }) });
    settling = null;
    if (result.ok) {
      refused = { ...refused, [c.id]: '' };
      clashSource.replace((result.body as { clashes?: FieldClash[] }).clashes ?? []);
      return;
    }
    // Changed or settled meanwhile (or refused): read them again, and say so on the clash if it is still there
    refused = { ...refused, [c.id]: result.message };
    await clashSource.show(project);
  }
</script>

{#if clashes.length}
  <section class="clash-panel" id="detail-clashes" aria-label="Conflicts to settle">
    <h3 class="clash-title">Written differently on two machines</h3>
    {#each clashes as c (c.id)}
      <div class="clash" data-clash={c.id} data-field={c.field}>
        <div class="clash-field">
          <strong>{c.field}</strong>: kept for now <span class="clash-kept">{valueText(c.kept)}</span>
        </div>
        <div class="clash-sides" role="radiogroup" aria-label="The value {c.field} takes">
          {#each c.sides as side, i (i)}
            <label class="clash-side">
              <input
                type="radio"
                name="clash-{c.id}"
                checked={choice(c) === i}
                onchange={() => (picked = { ...picked, [c.id]: i })}
              />
              <span class="clash-value">{valueText(side.value)}</span>
              <span class="clash-by">{side.author ?? 'someone'}{side.at ? ` · ${formatDateTime(side.at)}` : ''}</span>
            </label>
          {/each}
          <label class="clash-side">
            <input
              type="radio"
              name="clash-{c.id}"
              checked={choice(c) < 0}
              onchange={() => (picked = { ...picked, [c.id]: -1 })}
            />
            <input
              class="clash-own"
              type="text"
              placeholder="Another value"
              value={own[c.id] ?? ''}
              oninput={(e) => {
                own = { ...own, [c.id]: e.currentTarget.value };
                picked = { ...picked, [c.id]: -1 };
              }}
            />
          </label>
        </div>
        {#if refused[c.id]}
          <p class="clash-refused" role="alert">
            {refused[c.id]}. Read again: here it is as it is now.
          </p>
        {/if}
        <button class="clash-settle" disabled={settling !== null} onclick={() => settle(c)}>Settle</button>
      </div>
    {/each}
  </section>
{/if}

<style>
  .clash-panel {
    margin: var(--space-6) 0;
    padding: var(--space-5) var(--space-6);
    border: 1px solid var(--border);
    border-left: 3px solid var(--red);
    border-radius: var(--radius-md);
    background: var(--surface);
  }
  .clash-title {
    margin: 0 0 var(--space-4);
    font-size: var(--text-md);
  }
  .clash + .clash {
    margin-top: var(--space-6);
    padding-top: var(--space-5);
    border-top: 1px solid var(--border);
  }
  .clash-sides {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: var(--space-3) 0;
  }
  .clash-side {
    display: flex;
    align-items: baseline;
    gap: var(--space-3);
  }
  .clash-by {
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
  .clash-own {
    flex: 1;
    font: inherit;
  }
  .clash-refused {
    color: var(--red);
    font-size: var(--text-sm);
  }
</style>
