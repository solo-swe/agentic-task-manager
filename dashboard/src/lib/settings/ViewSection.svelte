<script lang="ts">
  // Settings ▸ Header and tabs (ATM-964, docs/settings-page-design.md §3.3; the Customization dialog before,
  // ATM-903): what the dashboard's frame shows of what Features turns on, top down. Header: how the Progress and
  // Activity pills show (ATM-906); Tabs: each view's tabs in their order, those of a feature turned off grayed in their
  // place, over the tab row they make. The cards' chips are Look's (LookSection). Show all and Reset, beside the title, ask first
  // and never turn a feature on or off: Show all shows every tab, Reset takes the tabs and the pills back.
  import {
    alwaysShown,
    availableView,
    featureOn,
    tabFeature,
    withDefaultTabsAndPills,
    withEveryTab,
    withView,
    type Customization,
    type Feature,
    type PillStyle,
    type Page,
    type ViewTab,
  } from '../customization';
  import { customization } from '../customization.svelte';
  import { tabEntry } from '../tabs';
  import Icon from '../ui/Icon.svelte';
  import ViewList from '../customize/ViewList.svelte';

  let { onfeature }: { onfeature: (feature: Feature | null) => void } = $props();
  /** What Show all and Reset ask */
  const QUESTIONS = {
    everything: 'Show every tab of both views?',
    defaults: 'Back to Kanban only in a project, Overview only in All Projects, and the basic pills?',
  };

  const c = $derived(customization.value);

  /** The reset asked about, until confirmed or canceled */
  let asking = $state<'everything' | 'defaults' | null>(null);

  const change = (next: Customization) => void customization.change(next);
  const changeView = (page: Page) => (view: ViewTab[]) => change(withView(c, page, view));
  const offIn = (page: Page) => (tab: string) => !featureOn(c, tabFeature(page, tab));
  const toFeature = (page: Page) => (tab: string) => onfeature(tabFeature(page, tab));
  /** A view's tab row as the dashboard shows it (`availableView`, the tab bars' own rule), in its order */
  const shownTabs = (page: Page, view: readonly ViewTab[]) =>
    availableView(c, page, view)
      .filter((t) => t.shown)
      .map((t) => t.tab);
  const lockedIn = (page: Page) => (tab: string) => alwaysShown(page, tab);

  const PILLS: { style: PillStyle; label: string; detail: string }[] = [
    { style: 'hidden', label: 'Hidden', detail: 'No pills in the header' },
    { style: 'basic', label: 'Basic', detail: 'What they say, a tooltip on each' },
    { style: 'advanced', label: 'Advanced', detail: 'Buttons opening their details' },
  ];
  const pillsOff = $derived(
    [!featureOn(c, 'progress') && 'Progress', !featureOn(c, 'activity') && 'Activity'].filter(Boolean) as string[],
  );

  function reset() {
    change(asking === 'everything' ? withEveryTab(c) : withDefaultTabsAndPills(c));
    asking = null;
  }

  /** Escape cancels the question */
  function escape(e: KeyboardEvent) {
    if (e.key !== 'Escape') return;
    e.preventDefault();
    e.stopPropagation();
    asking = null;
  }
</script>

{#snippet tabRow(page: Page, tabs: string[])}
  <!-- The tab row the view will have, in its order, each tab as the tab bar names it -->
  <div class="tab-row-preview" aria-hidden="true">
    {#each tabs.map((tab) => tabEntry(page, tab)) as tab, i (tab.id)}
      <span class="tab-row-tab" class:first={i === 0}><Icon name={tab.icon} size={12} />{tab.label}</span>
    {/each}
  </div>
{/snippet}

<section class="settings-section customization" id="settings-tabs" aria-labelledby="settings-tabs-title">
  <!-- The title, and Show all and Reset beside it: what they change is what is under it -->
  <div class="section-head">
    <h1 class="settings-title" id="settings-tabs-title">Header and tabs</h1>
    {#if !asking}
      <div class="section-actions">
        <button class="section-action" id="customize-everything" onclick={() => (asking = 'everything')}
          ><Icon name="eye" size={14} />Show all</button
        >
        <button class="section-action" id="customize-defaults" onclick={() => (asking = 'defaults')}
          ><Icon name="rotate-ccw" size={14} />Reset</button
        >
      </div>
    {/if}
  </div>
  {#if asking}
    {@const action = asking === 'everything' ? 'Show all' : 'Reset'}
    <div class="customize-confirm" id="customize-confirm" role="group" aria-label={action}>
      <p>{QUESTIONS[asking]}</p>
      <div class="customize-actions">
        <button
          class="customize-button"
          id="customize-confirm-no"
          {@attach (b: HTMLButtonElement) => b.focus()}
          onkeydown={escape}
          onclick={() => (asking = null)}>Cancel</button
        >
        <button class="customize-button primary" id="customize-confirm-yes" onkeydown={escape} onclick={reset}
          >{action}</button
        >
      </div>
    </div>
  {/if}

  <h2 class="settings-label" id="customize-header-title">Header</h2>
  <p class="settings-note" id="customize-pills-note">The Progress and Activity pills in a page’s header.</p>
  <div
    class="pill-cards"
    id="customize-pills"
    role="radiogroup"
    aria-labelledby="customize-header-title customize-pills-note"
  >
    {#each PILLS as { style, label, detail } (style)}
      <label class="pill-card" class:selected={c.pills === style}
        ><input
          type="radio"
          name="customize-pills"
          id="customize-pills-{style}"
          value={style}
          checked={c.pills === style}
          onchange={() => change({ ...c, pills: style })}
        />
        <!-- A header, as it will look -->
        <span class="pill-mock" aria-hidden="true">
          <span class="pill-mock-title"></span>
          {#if style !== 'hidden'}
            <span class="pill-mock-pill" class:button={style === 'advanced'}
              ><span class="pill-mock-ring"></span>62%{#if style === 'advanced'}<Icon
                  name="chevron-down"
                  size={10}
                />{/if}</span
            >
            <span class="pill-mock-pill" class:button={style === 'advanced'}
              ><span class="pill-mock-dot"></span>3 active{#if style === 'advanced'}<Icon
                  name="chevron-down"
                  size={10}
                />{/if}</span
            >
          {/if}
        </span>
        <span class="pill-card-label">{label}</span>
        <span class="pill-card-detail">{detail}</span></label
      >
    {/each}
  </div>
  {#if pillsOff.length}
    <p class="settings-note" id="customize-pills-off">
      {pillsOff.join(' and ')}
      {pillsOff.length === 1 ? 'is' : 'are'} off in Features: {pillsOff.length === 1
        ? 'its pill is'
        : 'their pills are'}
      gone from the header.
    </p>
  {/if}

  <h2 class="settings-label" id="customize-tabs-title">Tabs</h2>
  <p class="settings-note">The tabs each view shows, in their order. Drag a row by its handle to move it.</p>
  <div class="view-columns aligned">
    <ViewList
      id="customize-project"
      title="In a project"
      view={c.project_view}
      entry={(tab) => tabEntry('project', tab)}
      onchange={changeView('project')}
      off={offIn('project')}
      locked={lockedIn('project')}
      onfeatures={toFeature('project')}
    >
      {@render tabRow('project', shownTabs('project', c.project_view))}
    </ViewList>
    <ViewList
      id="customize-all"
      title="In All Projects"
      view={c.all_projects_view}
      entry={(tab) => tabEntry('all', tab)}
      onchange={changeView('all')}
      off={offIn('all')}
      locked={lockedIn('all')}
      onfeatures={toFeature('all')}
    >
      {@render tabRow('all', shownTabs('all', c.all_projects_view))}
    </ViewList>
  </div>

  {#if customization.problem}
    <p class="customize-problem" id="customize-problem" role="alert">{customization.problem}</p>
  {/if}
</section>

<style>
  /* ATM-1144: from app.css, to the first comment below */
  .customization {
    display: flex;
    flex-direction: column;
    gap: var(--space-7);
  }
  /* Show all or Reset, asked first: the question and its answers on one line */
  .customize-confirm {
    align-items: center;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    display: flex;
    flex-wrap: wrap;
    font-size: var(--text-sm);
    gap: var(--space-4);
    justify-content: space-between;
    padding: var(--space-3) var(--space-3) var(--space-3) var(--space-5);
  }
  .customize-confirm p {
    margin: 0;
  }
  .customize-actions {
    display: flex;
    gap: var(--space-3);
    justify-content: flex-end;
    margin-top: var(--space-3);
  }
  .customize-confirm .customize-actions {
    margin: 0;
  }
  /* The rest is this section's own */
  .customization > :global(.settings-note) {
    margin: calc(-1 * var(--space-4)) 0 0;
  }
  .section-head {
    align-items: center;
    display: flex;
    gap: var(--space-6);
    justify-content: space-between;
  }
  .section-actions {
    display: flex;
    gap: var(--space-2);
  }
  /* Quiet, as a toolbar's: they matter less than what is under them */
  .section-action {
    align-items: center;
    background: none;
    border: 1px solid transparent;
    border-radius: var(--radius-md);
    color: var(--text-muted);
    cursor: pointer;
    display: inline-flex;
    font: inherit;
    font-size: var(--text-sm);
    gap: var(--space-3);
    padding: var(--space-2) var(--space-4);
  }
  .section-action:hover {
    background: var(--surface);
    border-color: var(--border);
    color: var(--text);
  }
  .view-columns {
    align-items: start;
    display: grid;
    gap: var(--space-8);
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
  }
  /* Side by side, the two views' title, tab row and list share their rows: a tab row that wraps moves both lists */
  .view-columns.aligned {
    row-gap: var(--space-4);
  }
  .view-columns.aligned > :global(.customize-view) {
    display: grid;
    grid-row: span 3;
    grid-template-rows: subgrid;
  }
  /* Each list as long as its own rows, not the other's */
  .view-columns.aligned > :global(.customize-view > .customize-tabs) {
    align-self: start;
  }
  /* The tab row a view will have: its tabs as the tab bar shows them, the first selected */
  .tab-row-preview {
    /* As tall as the other view's when that one wraps (they share a row), its tabs their own size, at the top */
    align-content: flex-start;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    min-height: var(--space-10);
    padding: var(--space-3);
  }
  .tab-row-tab {
    align-items: center;
    border-radius: var(--radius-md);
    color: var(--text-muted);
    display: inline-flex;
    font-size: var(--text-xs);
    gap: var(--space-2);
    padding: var(--space-1) var(--space-3);
  }
  .tab-row-tab.first {
    background: var(--surface2);
    color: var(--text);
  }
  .pill-cards {
    display: grid;
    gap: var(--space-5);
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
  }
  .pill-card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-5);
  }
  .pill-card:hover {
    border-color: var(--text-muted);
  }
  .pill-card.selected {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }
  .pill-card input {
    height: 0;
    opacity: 0;
    position: absolute;
    width: 0;
  }
  .pill-card:has(input:focus-visible) {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .pill-card-label {
    font-weight: 600;
  }
  .pill-card-detail {
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
  /* A header in small: a title, then the pills as text or as buttons */
  .pill-mock {
    align-items: center;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    display: flex;
    gap: var(--space-3);
    margin-bottom: var(--space-3);
    min-height: var(--space-10);
    padding: var(--space-3) var(--space-4);
  }
  .pill-mock-title {
    background: var(--surface2);
    border-radius: var(--radius-sm);
    height: 8px;
    margin-right: auto;
    width: 48px;
  }
  .pill-mock-pill {
    align-items: center;
    border: 1px solid transparent;
    border-radius: var(--radius-lg);
    color: var(--text-muted);
    display: inline-flex;
    font-size: var(--text-xs);
    gap: var(--space-2);
    padding: 0 var(--space-3);
  }
  .pill-mock-pill.button {
    background: var(--surface);
    border-color: var(--border);
    color: var(--text);
  }
  .pill-mock-ring {
    border: 2px solid var(--green);
    border-left-color: var(--surface2);
    border-radius: var(--radius-round);
    height: 10px;
    width: 10px;
  }
  .pill-mock-dot {
    background: var(--accent);
    border-radius: var(--radius-round);
    height: 6px;
    width: 6px;
  }
</style>
