<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Dialog } from 'bits-ui';
  import { compactAt } from '../scroll';
  import HintScroll from './HintScroll.svelte';

  // A modal dialog (About, Help, What's new), on Bits UI's (T-431): focus moves into it and stays there while it is
  // open, and back to whatever opened it; Escape and a click outside close it; the page under it doesn't scroll. It
  // stays in the page while closed (the overlay's `open` class shows it), as the dashboard's other panels do.

  interface Props {
    /** Prefix for the element IDs: `<id>-overlay`, `<id>-panel`, and `<id>-body` for a scrolling one */
    id: string;
    title: string;
    open: boolean;
    onclose: () => void;
    children: Snippet;
    /**
     * A long dialog (Help, What's new): its title stays, with a hairline under it, and the content scrolls below it
     * without a scrollbar, the hints counting these items (a selector) above and below. Once the content has
     * scrolled, the title compacts, as the dashboard's title bar does.
     */
    scrollItem?: string;
    /** Where the focus goes when it opens, when not to its close button (a box to type in at once: the quick add) */
    focus?: () => HTMLElement | undefined;
  }

  let { id, title, open, onclose, children, scrollItem, focus }: Props = $props();

  let closeButton = $state<HTMLButtonElement>();
  /** The content has scrolled: the title compacts */
  let scrolled = $state(false);
</script>

<Dialog.Root {open} onOpenChange={(next) => !next && onclose()}>
  <Dialog.Overlay forceMount>
    {#snippet child({ props })}
      <div {...props} class="detail-overlay" class:open id="{id}-overlay">
        <Dialog.Content
          forceMount
          id="{id}-panel"
          onOpenAutoFocus={(e) => {
            // The close button, as before: the content may be long, and a link in it isn't where reading starts
            e.preventDefault();
            (focus?.() ?? closeButton)?.focus();
          }}
        >
          {#snippet child({ props })}
            <div {...props} class="detail-panel {id}" class:scrolling={!!scrollItem} class:scrolled aria-label={title}>
              <button bind:this={closeButton} class="detail-close" aria-label="Close" onclick={onclose}>&times;</button>
              <Dialog.Title>
                {#snippet child({ props })}<h3 {...props}>{title}</h3>{/snippet}
              </Dialog.Title>
              {#if scrollItem}
                <HintScroll
                  item={scrollItem}
                  outer="dialog-scroll"
                  id="{id}-body"
                  onscrolled={(top) => (scrolled = compactAt(top, scrolled))}
                >
                  {@render children()}
                </HintScroll>
              {:else}
                {@render children()}
              {/if}
            </div>
          {/snippet}
        </Dialog.Content>
      </div>
    {/snippet}
  </Dialog.Overlay>
</Dialog.Root>

<style>
  /* Over the page, dimmed, the dialog in its middle; shown while open (ATM-745: from app.css) */
  .detail-overlay {
    display: none;
    position: fixed;
    inset: 0;
    background: var(--overlay);
    z-index: 100;
    justify-content: center;
    align-items: center;
  }
  .detail-overlay.open {
    display: flex;
  }
  .detail-panel {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-xl);
    padding: var(--space-9);
    max-width: 640px;
    width: 90%;
    max-height: 80vh;
    overflow-y: auto;
    position: relative;
  }
  /* The title, and a heading in the content too, as before the move */
  .detail-panel :global(h3) {
    font-size: var(--text-2xl);
    margin-bottom: var(--space-7);
    padding-right: var(--space-10);
  }
  .detail-close {
    position: absolute;
    top: 16px;
    right: 16px;
    background: none;
    border: none;
    color: var(--text-muted);
    font-size: var(--text-3xl);
    cursor: pointer;
    line-height: 1;
  }
  .detail-close:hover {
    color: var(--text);
  }

  /* A scrolling dialog (scrollItem: Help, What's new; T-282): the title stays, with a hairline under it, and the
     content scrolls below it without a scrollbar. Once it has scrolled, the title compacts, as the dashboard's title
     bar does */
  .detail-panel.scrolling {
    overflow: hidden;
    display: flex;
    flex-direction: column;
    transition: padding-top 0.2s ease;
  }
  .detail-panel.scrolling.scrolled {
    padding-top: var(--space-7);
  }
  .detail-panel.scrolling > :global(h3) {
    margin: 0;
    padding-bottom: var(--space-6);
    border-bottom: 1px solid var(--border);
    transition:
      font-size 0.2s ease,
      padding 0.2s ease;
  }
  .detail-panel.scrolling.scrolled > :global(h3) {
    font-size: var(--text-xl);
    padding-bottom: var(--space-4);
  }
  .detail-panel.scrolling > .detail-close {
    transition: top 0.2s ease;
  }
  .detail-panel.scrolling.scrolled > .detail-close {
    top: 10px;
  }
  /* The scrolling content: HintScroll's wrapper (its `outer`), its scroller and its bottom hint. ATM-1144: from
     app.css */
  .detail-panel :global(.dialog-scroll) {
    flex: 1 1 auto;
  }
  .detail-panel :global(.dialog-scroll .hint-scroll-body) {
    padding-top: var(--space-6);
  }
  .detail-panel :global(.dialog-scroll .kanban-more.bottom) {
    border-radius: 0;
  }
</style>
