<script lang="ts">
  import { DropdownMenu } from 'bits-ui';
  import Icon from '../ui/Icon.svelte';
  import { noteFirstLine, offeredSpans, roundNote, spanLabel, spanOf, viewOf, type RoundSpan } from './page';
  import type { ReviewPageData } from './types';
  import './review-buttons.css';

  // What the page shows (docs/review-page-design.md §3, ATM-1136): one menu for one round (what it changed since the
  // round before), a span of rounds together, or the whole review, each round's note under its name (ATM-1115), so
  // choosing what to look at says what each round was. A live review also offers its working copy as it is now
  let {
    page,
    live = false,
    onround,
  }: {
    page: Pick<ReviewPageData, 'rounds' | 'view'>;
    live?: boolean;
    /** `round` null: a live review's working copy now */
    onround: (round: number | null, against: number | null) => void;
  } = $props();

  const latest = $derived(page.rounds.reduce((n, r) => Math.max(n, r.number), 0));
  const shown = $derived(spanOf(page.view));
  const keyOf = (span: RoundSpan) => `${span.from}-${span.to}`;
  const value = $derived(page.view.now ? 'now' : keyOf(shown));
  const label = $derived(page.view.now ? 'Now, as it is being made' : spanLabel(shown, latest));
  /** The spans offered, and the one shown when the address asked for another */
  const spans = $derived.by(() => {
    const offered = offeredSpans(latest);
    return page.view.now || offered.some((s) => keyOf(s) === keyOf(shown)) ? offered : [...offered, shown];
  });
  const noteOf = (span: RoundSpan) => {
    if (span.from !== span.to) return null;
    const note = roundNote(page, span.to);
    return note ? noteFirstLine(note.note) : null;
  };
  function choose(next: string) {
    if (next === value) return;
    if (next === 'now') return onround(null, null);
    const [from, to] = next.split('-').map(Number);
    const view = viewOf({ from, to });
    onround(view.round, view.against);
  }
</script>

<DropdownMenu.Root>
  <DropdownMenu.Trigger>
    {#snippet child({ props })}
      <button
        {...props}
        class="review-round-menu"
        id="review-round"
        title="What is shown: a round, rounds together, or the whole review"
        ><span>{label}</span><Icon name="chevron-down" size={14} /></button
      >
    {/snippet}
  </DropdownMenu.Trigger>
  <DropdownMenu.Portal>
    <DropdownMenu.Content side="bottom" align="start" sideOffset={6} preventScroll={false} loop>
      {#snippet child({ props, wrapperProps })}
        <div {...wrapperProps}>
          <div {...props} class="review-menu review-round-list" id="review-round-menu">
            <DropdownMenu.RadioGroup {value} onValueChange={choose} aria-label="Show">
              {#if live}
                <DropdownMenu.RadioItem value="now">
                  {#snippet child({ props, checked })}
                    <div {...props} class="review-menu-item" data-span="now">
                      <span class="review-menu-check"
                        >{#if checked}<Icon name="check" size={13} />{/if}</span
                      >
                      <span class="review-menu-text"><span>Now, as it is being made</span></span>
                    </div>
                  {/snippet}
                </DropdownMenu.RadioItem>
              {/if}
              {#each spans as span (keyOf(span))}
                {@const note = noteOf(span)}
                <DropdownMenu.RadioItem value={keyOf(span)}>
                  {#snippet child({ props, checked })}
                    <div {...props} class="review-menu-item" data-span={keyOf(span)}>
                      <span class="review-menu-check"
                        >{#if checked}<Icon name="check" size={13} />{/if}</span
                      >
                      <span class="review-menu-text"
                        ><span>{span.from === span.to ? `Round ${span.to}` : spanLabel(span, latest)}</span
                        >{#if note}<span class="review-menu-note">{note}</span>{/if}</span
                      >
                    </div>
                  {/snippet}
                </DropdownMenu.RadioItem>
              {/each}
            </DropdownMenu.RadioGroup>
          </div>
        </div>
      {/snippet}
    </DropdownMenu.Content>
  </DropdownMenu.Portal>
</DropdownMenu.Root>

<style>
  .review-round-menu {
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
    cursor: pointer;
  }
  .review-round-menu:hover {
    background: var(--surface2);
  }
  .review-round-list {
    width: min(24rem, 90vw);
    max-height: 60vh;
    overflow: auto;
  }
</style>
