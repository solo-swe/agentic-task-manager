<script lang="ts">
  import { DropdownMenu } from 'bits-ui';
  import Icon from '../ui/Icon.svelte';
  import { isDiffMode, type DiffMode } from './diff';
  import './review-buttons.css';

  // The toolbar's Layout combo (ATM-1138): how the diffs are laid out, Split, Unified or Final; their long lines
  // wrapped; where the range has other tasks' lines, which lines are colored, this review's or all (ATM-1129); and,
  // where the page has them, Annotations on the line under the pointer (ATM-1133). Its button says the layout it has;
  // the page keeps them all.
  let {
    mode = $bindable(),
    wrap = $bindable(),
    color = $bindable(),
    annotating = $bindable(),
    colorable,
    annotatable,
  }: {
    mode: DiffMode;
    wrap: boolean;
    /** This review's lines colored, the range's others gray; else all colored */
    color: boolean;
    annotating: boolean;
    /** Whether the range has other tasks' lines to color apart: only then is the choice offered */
    colorable: boolean;
    /** Whether the page can say what is behind a line: only then is Annotations offered */
    annotatable: boolean;
  } = $props();

  /** The two colorings (ATM-1129), as the radio group names them */
  const COLORINGS = [
    { value: 'review', name: 'Color this review’s lines', note: 'Other tasks’ changes in the range in gray' },
    { value: 'all', name: 'Color all lines', note: 'Every change in the range colored' },
  ] as const;

  const LAYOUTS: readonly { mode: DiffMode; name: string; note: string }[] = [
    { mode: 'split', name: 'Split', note: 'Before and after, side by side' },
    { mode: 'unified', name: 'Unified', note: 'Before and after, one under the other' },
    { mode: 'final', name: 'Final', note: 'The file after the change, nothing marked' },
  ];
  const shown = $derived(LAYOUTS.find((l) => l.mode === mode)?.name ?? 'Split');

  function choose(value: string) {
    if (isDiffMode(value)) mode = value;
  }
</script>

{#snippet option(id: string, name: string, note: string, checked: boolean, onchange: () => void)}
  <DropdownMenu.CheckboxItem {checked} closeOnSelect={false} onCheckedChange={onchange}>
    {#snippet child({ props, checked: on })}
      <div {...props} class="review-menu-item" {id}>
        <span class="review-menu-check"
          >{#if on}<Icon name="check" size={13} />{/if}</span
        >
        <span class="review-menu-text"><span>{name}</span><span class="review-menu-note">{note}</span></span>
      </div>
    {/snippet}
  </DropdownMenu.CheckboxItem>
{/snippet}

<DropdownMenu.Root>
  <DropdownMenu.Trigger>
    {#snippet child({ props })}
      <button
        {...props}
        class="layout-trigger"
        id="review-layout"
        aria-label="Layout: {shown}; choose another, or how lines are drawn"
        title="How the diffs are laid out, and how their lines are drawn"
        ><span class="layout-name">Layout:</span> {shown}<Icon name="chevron-down" size={13} /></button
      >
    {/snippet}
  </DropdownMenu.Trigger>
  <DropdownMenu.Portal>
    <DropdownMenu.Content side="bottom" align="start" sideOffset={6} preventScroll={false} loop>
      {#snippet child({ props, wrapperProps })}
        <div {...wrapperProps}>
          <div {...props} class="review-menu layout-menu" id="review-layout-menu">
            <DropdownMenu.RadioGroup value={mode} onValueChange={choose} aria-label="Layout">
              {#each LAYOUTS as layout (layout.mode)}
                <DropdownMenu.RadioItem value={layout.mode}>
                  {#snippet child({ props: itemProps, checked })}
                    <div {...itemProps} class="review-menu-item" data-layout={layout.mode}>
                      <span class="review-menu-check"
                        >{#if checked}<Icon name="check" size={13} />{/if}</span
                      >
                      <span class="review-menu-text"
                        ><span>{layout.name}</span><span class="review-menu-note">{layout.note}</span></span
                      >
                    </div>
                  {/snippet}
                </DropdownMenu.RadioItem>
              {/each}
            </DropdownMenu.RadioGroup>
            <DropdownMenu.Separator class="layout-separator" />
            {@render option('review-wrap', 'Wrap long lines', 'In Split too, its two sides kept level', wrap, () => {
              wrap = !wrap;
            })}
            {#if annotatable}
              {@render option(
                'review-annotate',
                'Annotations',
                'The tasks, reviews and comments behind the line under the pointer',
                annotating,
                () => {
                  annotating = !annotating;
                },
              )}
            {/if}
            {#if colorable}
              <DropdownMenu.Separator class="layout-separator" />
              <DropdownMenu.RadioGroup
                value={color ? 'review' : 'all'}
                onValueChange={(value) => (color = value === 'review')}
                aria-label="Colors"
                id="review-color"
              >
                {#each COLORINGS as coloring (coloring.value)}
                  <DropdownMenu.RadioItem value={coloring.value} closeOnSelect={false}>
                    {#snippet child({ props: itemProps, checked })}
                      <div {...itemProps} class="review-menu-item" data-coloring={coloring.value}>
                        <span class="review-menu-check"
                          >{#if checked}<Icon name="check" size={13} />{/if}</span
                        >
                        <span class="review-menu-text"
                          ><span>{coloring.name}</span><span class="review-menu-note">{coloring.note}</span></span
                        >
                      </div>
                    {/snippet}
                  </DropdownMenu.RadioItem>
                {/each}
              </DropdownMenu.RadioGroup>
            {/if}
          </div>
        </div>
      {/snippet}
    </DropdownMenu.Content>
  </DropdownMenu.Portal>
</DropdownMenu.Root>

<style>
  .layout-trigger {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: var(--text-sm);
    white-space: nowrap;
    cursor: pointer;
  }
  .layout-trigger:hover,
  .layout-trigger[data-state='open'] {
    border-color: color-mix(in srgb, var(--text-muted) 60%, var(--border));
  }
  .layout-name {
    color: var(--text-muted);
  }
  :global(.layout-menu) {
    min-width: 260px;
    max-width: 320px;
  }
  :global(.layout-separator) {
    height: 1px;
    margin: var(--space-2) 0;
    background: var(--border);
  }
</style>
