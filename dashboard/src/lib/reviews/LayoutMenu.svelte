<script lang="ts">
  import { DropdownMenu } from 'bits-ui';
  import Icon from '../ui/Icon.svelte';
  import { isDiffMode, type DiffMode } from './diff';
  import './review-buttons.css';

  // The toolbar's Layout combo (ATM-1138): how the diffs are laid out, Split, Unified or Final, and, where the page has
  // them, Annotations on the line under the pointer (ATM-1133). Its button says the layout it has; the page keeps both.
  let {
    mode = $bindable(),
    annotating = $bindable(),
    annotatable,
  }: {
    mode: DiffMode;
    annotating: boolean;
    /** Whether the page can say what is behind a line: only then is Annotations offered */
    annotatable: boolean;
  } = $props();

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

<DropdownMenu.Root>
  <DropdownMenu.Trigger>
    {#snippet child({ props })}
      <button
        {...props}
        class="layout-trigger"
        id="review-layout"
        aria-label="Layout: {shown}; choose another{annotatable ? ', or Annotations' : ''}"
        title={annotatable ? 'How the diffs are laid out, and Annotations' : 'How the diffs are laid out'}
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
            {#if annotatable}
              <DropdownMenu.Separator class="layout-separator" />
              <DropdownMenu.CheckboxItem
                checked={annotating}
                closeOnSelect={false}
                onCheckedChange={() => (annotating = !annotating)}
              >
                {#snippet child({ props: itemProps, checked })}
                  <div {...itemProps} class="review-menu-item" id="review-annotate">
                    <span class="review-menu-check"
                      >{#if checked}<Icon name="check" size={13} />{/if}</span
                    >
                    <span class="review-menu-text"
                      ><span>Annotations</span><span class="review-menu-note"
                        >The tasks, reviews and comments behind the line under the pointer</span
                      ></span
                    >
                  </div>
                {/snippet}
              </DropdownMenu.CheckboxItem>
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
