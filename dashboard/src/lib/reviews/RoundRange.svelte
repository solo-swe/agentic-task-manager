<script lang="ts">
  import { DropdownMenu } from 'bits-ui';
  import { formatWhen } from '../format';
  import Icon from '../ui/Icon.svelte';
  import { noteFirstLine, roundNote } from './page';
  import type { ReviewPage } from '$generated/api';
  import './review-buttons.css';

  let {
    page,
    onround,
  }: {
    page: Pick<ReviewPage, 'rounds' | 'view'>;
    onround: (round: number | null, against: number | null) => void;
  } = $props();

  const rounds = $derived([...page.rounds].sort((a, b) => b.number - a.number));
  const end = $derived(page.view.round);
  const start = $derived(page.view.against);

  const noteOf = (n: number) => {
    const note = roundNote(page, n);
    return note ? noteFirstLine(note.note) : null;
  };
  const whenOf = (at: string) => {
    const ts = Date.parse(at);
    return Number.isNaN(ts) ? at : formatWhen(ts, Date.now());
  };
  function chooseEnd(value: string) {
    const next = Number(value);
    if (next === end) return;
    onround(next, start !== null && start < next ? start : null);
  }
  function chooseStart(value: string) {
    const next = Number(value) || null;
    if (next === start) return;
    onround(end, next);
  }
</script>

{#snippet roundItem(n: number, by: string, at: string, disabled: boolean)}
  {@const note = noteOf(n)}
  <DropdownMenu.RadioItem value={String(n)} {disabled}>
    {#snippet child({ props, checked })}
      <div {...props} class="review-menu-item review-range-item" data-round={n}>
        <span class="review-menu-check"
          >{#if checked}<Icon name="check" size={13} />{/if}</span
        >
        <span class="review-menu-text"
          ><span>Round {n}</span>{#if note}<span class="review-menu-note">{note}</span>{/if}<span
            class="review-range-by"
            >{by}{#if at}&nbsp;· {whenOf(at)}{/if}</span
          ></span
        >
      </div>
    {/snippet}
  </DropdownMenu.RadioItem>
{/snippet}

<span class="review-range" role="group" aria-label="Rounds shown">
  <DropdownMenu.Root>
    <DropdownMenu.Trigger>
      {#snippet child({ props })}
        <button
          {...props}
          class="review-range-end"
          id="review-round"
          aria-label="Showing round {end}; choose another"
          title="The round shown: what it is, against the start after the dots">Round {end}</button
        >
      {/snippet}
    </DropdownMenu.Trigger>
    <DropdownMenu.Portal>
      <DropdownMenu.Content side="bottom" align="start" sideOffset={6} preventScroll={false} loop>
        {#snippet child({ props, wrapperProps })}
          <div {...wrapperProps}>
            <div {...props} class="review-menu review-range-list" id="review-round-menu">
              <DropdownMenu.RadioGroup value={String(end)} onValueChange={chooseEnd} aria-label="Round shown">
                {#each rounds as r (r.number)}
                  {@render roundItem(r.number, r.by, r.at, start !== null && r.number <= start)}
                {/each}
              </DropdownMenu.RadioGroup>
            </div>
          </div>
        {/snippet}
      </DropdownMenu.Content>
    </DropdownMenu.Portal>
  </DropdownMenu.Root>
  <span class="review-range-dots" aria-hidden="true">..</span>
  <DropdownMenu.Root>
    <DropdownMenu.Trigger>
      {#snippet child({ props })}
        <button
          {...props}
          class="review-range-end review-range-start"
          id="review-against"
          aria-label={start === null
            ? 'Against the baseline; choose a round'
            : `Against round ${start}; choose another`}
          title="What the round is shown against: an earlier round, or the review's baseline"
          >{start === null ? 'baseline' : `Round ${start}`}</button
        >
      {/snippet}
    </DropdownMenu.Trigger>
    <DropdownMenu.Portal>
      <DropdownMenu.Content side="bottom" align="start" sideOffset={6} preventScroll={false} loop>
        {#snippet child({ props, wrapperProps })}
          <div {...wrapperProps}>
            <div {...props} class="review-menu review-range-list" id="review-against-menu">
              <DropdownMenu.RadioGroup value={String(start ?? 0)} onValueChange={chooseStart} aria-label="Against">
                {#each rounds as r (r.number)}
                  {@render roundItem(r.number, r.by, r.at, r.number >= end)}
                {/each}
                <DropdownMenu.RadioItem value="0">
                  {#snippet child({ props, checked })}
                    <div {...props} class="review-menu-item review-range-item" data-round="0">
                      <span class="review-menu-check"
                        >{#if checked}<Icon name="check" size={13} />{/if}</span
                      >
                      <span class="review-menu-text"
                        ><span>Baseline</span><span class="review-menu-note">Where the review started</span></span
                      >
                    </div>
                  {/snippet}
                </DropdownMenu.RadioItem>
              </DropdownMenu.RadioGroup>
            </div>
          </div>
        {/snippet}
      </DropdownMenu.Content>
    </DropdownMenu.Portal>
  </DropdownMenu.Root>
</span>

<style>
  .review-range {
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-1);
    white-space: nowrap;
  }
  /* Subtle: text that is a button, underlined on hover, never a box (c15: buttons, not combos) */
  .review-range-end {
    padding: var(--space-1) var(--space-2);
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .review-range-start {
    font-weight: normal;
    color: var(--text-muted);
  }
  .review-range-end:hover,
  .review-range-end[aria-expanded='true'] {
    background: var(--surface2);
    color: var(--accent);
  }
  .review-range-dots {
    color: var(--text-muted);
  }
  .review-range-list {
    width: min(24rem, 90vw);
    max-height: 60vh;
    overflow: auto;
  }
  .review-range-by {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .review-range-item[data-disabled] {
    opacity: 0.45;
    cursor: default;
  }
</style>
