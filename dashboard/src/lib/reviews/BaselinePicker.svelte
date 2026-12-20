<script lang="ts">
  import { Popover } from 'bits-ui';
  import Icon from '../ui/Icon.svelte';
  import { focusOnShow } from './focus';
  import './review-buttons.css';

  // A live review's baseline (ADR-018 §4.7, ATM-1123), in place of a review's round menu: what its working copy is
  // compared with, and, for a reader atm lets change it, another commit or a branch, which atm resolves to the commit
  // it is at. Its comments stay where they are anchored
  let {
    baseline,
    onbaseline,
  }: {
    /** The commit it is compared with now */
    baseline: string | null | undefined;
    /** Another revision asked for; why it wasn't taken, if it wasn't (the box keeps it). None: it can't be changed */
    onbaseline?: (revision: string) => Promise<string | null>;
  } = $props();

  const short = $derived(baseline ? baseline.slice(0, 7) : 'its baseline');
  let open = $state(false);
  let revision = $state('');
  let refused = $state<string | null>(null);
  let sending = $state(false);
  async function compare() {
    if (!onbaseline || !revision.trim()) return;
    sending = true;
    refused = await onbaseline(revision.trim());
    sending = false;
    if (!refused) {
      open = false;
      revision = '';
    }
  }
</script>

{#if onbaseline}
  <Popover.Root bind:open onOpenChange={(now) => now && (refused = null)}>
    <Popover.Trigger>
      {#snippet child({ props })}
        <button
          {...props}
          class="review-baseline"
          id="review-baseline"
          data-baseline={baseline ?? ''}
          title="What the working copy is compared with: change it to another commit or a branch"
          ><span>Working copy against <code>{short}</code></span><Icon name="chevron-down" size={14} /></button
        >
      {/snippet}
    </Popover.Trigger>
    <Popover.Portal>
      <Popover.Content
        side="bottom"
        align="start"
        sideOffset={6}
        preventScroll={false}
        trapFocus={false}
        onOpenAutoFocus={(e) => e.preventDefault()}
      >
        {#snippet child({ props, wrapperProps })}
          <div {...wrapperProps}>
            <form
              {...props}
              class="review-baseline-form"
              id="review-baseline-form"
              aria-label="Compare with"
              onsubmit={(e) => {
                e.preventDefault();
                void compare();
              }}
            >
              <label
                ><span>Compare the working copy with</span><input
                  id="review-baseline-revision"
                  bind:value={revision}
                  placeholder="A commit or a branch: main, HEAD~3, 1a2b3c4"
                  aria-label="Commit or branch"
                  autocomplete="off"
                  spellcheck="false"
                  {@attach focusOnShow}
                /></label
              >
              {#if refused}<p class="review-baseline-problem" role="alert">{refused}</p>{/if}
              <div class="review-baseline-actions">
                <button type="button" class="review-button" onclick={() => (open = false)}>Cancel</button>
                <button type="submit" class="review-button primary" disabled={sending || !revision.trim()}
                  >Compare</button
                >
              </div>
            </form>
          </div>
        {/snippet}
      </Popover.Content>
    </Popover.Portal>
  </Popover.Root>
{:else}
  <span class="review-baseline" id="review-baseline" data-baseline={baseline ?? ''}
    >Working copy against <code>{short}</code></span
  >
{/if}

<style>
  .review-baseline {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-1) var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: var(--text-sm);
    white-space: nowrap;
  }
  button.review-baseline {
    cursor: pointer;
  }
  button.review-baseline:hover {
    background: var(--surface2);
  }
  .review-baseline code {
    font-size: var(--text-xs);
  }
  .review-baseline-form {
    position: relative;
    z-index: 60;
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    width: min(24rem, 90vw);
    padding: var(--space-7);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: 0 12px 36px color-mix(in srgb, var(--overlay) 45%, transparent);
  }
  label {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
  input {
    padding: var(--space-3) var(--space-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font: inherit;
  }
  input:focus {
    outline: none;
    border-color: var(--accent);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 20%, transparent);
  }
  .review-baseline-problem {
    margin: 0;
    font-size: var(--text-sm);
    color: var(--red);
  }
  .review-baseline-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-4);
  }
</style>
