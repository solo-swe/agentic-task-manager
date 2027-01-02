<script lang="ts">
  import { DropdownMenu } from 'bits-ui';
  import Icon from '../ui/Icon.svelte';
  import type { AnnotationReach } from './annotations';
  import { isDiffMode, type DiffMode } from './diff';
  import './review-buttons.css';

  let {
    mode = $bindable(),
    wrap = $bindable(),
    color = $bindable(),
    annotating = $bindable(),
    canvas = $bindable(false),
    colorable,
    annotatable,
    annotationReach = 'lines',
  }: {
    mode: DiffMode;
    wrap: boolean;
    color: boolean;
    annotating: boolean;
    canvas?: boolean;
    colorable: boolean;
    annotatable: boolean;
    /** Whether the view shown can show them: else the item says why, grayed out */
    annotationReach?: AnnotationReach;
  } = $props();

  const ANNOTATION_NOTES: Record<AnnotationReach, string> = {
    lines: 'The tasks, reviews and comments behind the line under the pointer',
    'rendered-only': 'Not in rendered documents: pick Source to see them',
    'no-commit': 'Not on this round: its files are in no commit',
  };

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

{#snippet option(id: string, name: string, note: string, checked: boolean, onchange: () => void, disabled = false)}
  <DropdownMenu.CheckboxItem {checked} {disabled} closeOnSelect={false} onCheckedChange={onchange}>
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
                ANNOTATION_NOTES[annotationReach],
                annotating,
                () => {
                  annotating = !annotating;
                },
                annotationReach !== 'lines',
              )}
            {/if}
            {@render option(
              'review-canvas',
              'Canvas (prototype)',
              'An early try at diffs that keep their place as you scroll',
              canvas,
              () => {
                canvas = !canvas;
              },
            )}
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
