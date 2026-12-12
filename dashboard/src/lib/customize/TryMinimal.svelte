<script lang="ts">
  // The invitation to try the minimal style (ATM-961, docs/ui-simplification-design.md §7): once, after the update,
  // to someone whose earlier preferences got Show everything. At the page's corner, never over the work: the same
  // sample header and card drawn twice, Everything (as now) beside Minimal (the defaults), with Try minimal and Keep
  // everything. Tried, Switch back stays in the corner for a while (and in Settings ▸ View, as Show everything, for
  // good).
  import {
    CHIP_LABELS,
    defaultCustomization,
    everything,
    shownChips,
    shownTabs,
    type CardChipName,
    type Customization,
  } from '../customization';
  import { customization } from '../customization.svelte';
  import { VIEW_LABELS } from '../tabs';
  import Icon from '../ui/Icon.svelte';

  /** The sample card's chip of each kind */
  const SAMPLE_CHIP: Record<CardChipName, string> = {
    priority: 'P1',
    kind: 'feature',
    labels: 'API',
    components: 'Core',
  };
  const STYLES: { name: string; of: Customization }[] = [
    { name: 'Everything', of: everything() },
    { name: 'Minimal', of: defaultCustomization() },
  ];
</script>

{#if customization.invitation === 'offered'}
  <aside class="try-minimal" id="try-minimal" aria-labelledby="try-minimal-title">
    <div class="try-minimal-head">
      <h2 class="try-minimal-title" id="try-minimal-title">Try the minimal style?</h2>
      <button
        class="try-minimal-close"
        aria-label="Keep everything"
        title="Keep everything"
        onclick={() => customization.dismissInvitation()}><Icon name="x" size={14} /></button
      >
    </div>
    <p class="try-minimal-note">
      atm now shows only what most people use. You still have everything; you can change it any time in Settings, under
      View.
    </p>
    <div class="try-minimal-previews">
      {#each STYLES as { name, of } (name)}
        <figure class="try-minimal-preview" data-style={name.toLowerCase()}>
          <figcaption class="try-minimal-name">{name}</figcaption>
          <div class="try-minimal-tabs" aria-label="{name}: the project’s tabs">
            {#each shownTabs(of.project_view) as tab (tab)}<span class="try-minimal-tab">{VIEW_LABELS[tab]}</span
              >{/each}
          </div>
          <div class="try-minimal-card" aria-label="{name}: a task card">
            <span class="try-minimal-chips">
              <span class="try-minimal-key">T-7</span>
              {#each shownChips(of.card_chips) as { chip } (chip)}
                <span class="try-minimal-chip" title={CHIP_LABELS[chip]}>{SAMPLE_CHIP[chip]}</span>
              {/each}
            </span>
            <span class="try-minimal-card-name">Two-factor sign-in</span>
          </div>
        </figure>
      {/each}
    </div>
    <div class="try-minimal-actions">
      <button class="update-pill" id="try-minimal-yes" onclick={() => customization.tryMinimal()}>Try minimal</button>
      <button class="try-minimal-keep" id="try-minimal-no" onclick={() => customization.dismissInvitation()}
        >Keep everything</button
      >
    </div>
  </aside>
{:else if customization.invitation === 'tried'}
  <div class="try-minimal tried" id="try-minimal-tried" role="status">
    <span class="try-minimal-note">You’re trying the minimal style.</span>
    <button class="update-pill" id="try-minimal-back" onclick={() => customization.switchBack()}>Switch back</button>
    <button
      class="try-minimal-close"
      aria-label="Keep the minimal style"
      title="Keep the minimal style"
      onclick={() => customization.dismissInvitation()}><Icon name="x" size={14} /></button
    >
  </div>
{/if}

<style>
  /* At the page's bottom right corner, over the status bar's end, never over the middle of the work */
  .try-minimal {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    bottom: calc(24px + var(--space-3));
    box-shadow: 0 8px 24px color-mix(in srgb, var(--overlay) 60%, transparent);
    color: var(--text);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    max-width: min(420px, calc(100vw - 2 * var(--space-4)));
    padding: var(--space-4);
    position: fixed;
    right: var(--space-4);
    z-index: 40;
  }
  .try-minimal.tried {
    align-items: center;
    flex-direction: row;
    padding: var(--space-2) var(--space-3);
  }
  .try-minimal-head {
    align-items: center;
    display: flex;
    justify-content: space-between;
  }
  .try-minimal-title {
    font-size: var(--text-md);
    margin: 0;
  }
  .try-minimal-note {
    color: var(--text-muted);
    font-size: var(--text-sm);
    margin: 0;
  }
  .try-minimal-close {
    background: none;
    border: none;
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    display: inline-flex;
    padding: var(--space-1);
  }
  .try-minimal-close:hover {
    background: var(--surface);
    color: var(--text);
  }
  .try-minimal-previews {
    display: grid;
    gap: var(--space-3);
    grid-template-columns: 1fr 1fr;
  }
  .try-minimal-preview {
    background: var(--surface);
    border-radius: var(--radius-md);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    min-width: 0;
    padding: var(--space-2);
  }
  .try-minimal-name {
    font-size: var(--text-xs);
    font-weight: 600;
    text-transform: uppercase;
  }
  .try-minimal-tabs,
  .try-minimal-chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
  }
  .try-minimal-tab {
    border-bottom: 1px solid var(--border);
    font-size: var(--text-xs);
  }
  .try-minimal-tab:first-child {
    border-bottom-color: var(--accent);
  }
  .try-minimal-card {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    padding: var(--space-2);
  }
  .try-minimal-key {
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }
  .try-minimal-chip {
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    font-size: var(--text-xs);
    padding: 0 var(--space-1);
  }
  .try-minimal-card-name {
    font-size: var(--text-sm);
  }
  .try-minimal-actions {
    display: flex;
    gap: var(--space-2);
    justify-content: flex-end;
  }
  .try-minimal-keep {
    background: none;
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    color: var(--text);
    font-size: var(--text-sm);
    padding: var(--space-1) var(--space-3);
  }
  .try-minimal-keep:hover {
    background: var(--surface);
  }
</style>
