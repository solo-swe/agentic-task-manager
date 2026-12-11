<script lang="ts">
  // Settings ▸ Customization (ATM-903, docs/ui-simplification-design.md §5): which tabs the user's pages show, in which
  // order. The project view, which every project shows, and the All Projects view with its Overview's timeline strip;
  // then the chips task cards show, in which order, each as text or color (ATM-905, §5.2). Show everything and Back to
  // the defaults each ask first (§5.4); then how the Progress and Activity pills show (ATM-906, §5.3). Every change
  // shows at once and is kept by atm (§6).
  import {
    CHIP_LABELS,
    chipRows,
    defaultCustomization,
    everything,
    withChipRows,
    withLook,
    withView,
    type CardChipName,
    type ChipLook,
    type Customization,
    type PillStyle,
    type Page,
    type ViewTab,
  } from '../customization';
  import { customization } from '../customization.svelte';
  import { OVERVIEW_LABELS, VIEW_LABELS } from '../tabs';
  import ViewList from './ViewList.svelte';

  const c = $derived(customization.value);

  /** The reset asked about, until confirmed or canceled */
  let asking = $state<'everything' | 'defaults' | null>(null);

  const change = (next: Customization) => void customization.change(next);
  const changeView = (page: Page) => (view: ViewTab[]) => change(withView(c, page, view));
  const changeChips = (rows: ViewTab<CardChipName>[]) => change({ ...c, card_chips: withChipRows(c.card_chips, rows) });
  const PILLS: { style: PillStyle; label: string }[] = [
    { style: 'hidden', label: 'Hidden' },
    { style: 'basic', label: 'Basic: plain information, with its tooltip' },
    { style: 'advanced', label: 'Advanced: buttons that open their details' },
  ];
  const lookOf = (chip: CardChipName) => c.card_chips.find((x) => x.chip === chip)?.look ?? 'text';

  function reset() {
    change(asking === 'everything' ? everything() : defaultCustomization());
    asking = null;
  }

  /** Escape cancels the question, not the dialog */
  function escape(e: KeyboardEvent) {
    if (e.key !== 'Escape') return;
    e.preventDefault();
    e.stopPropagation();
    asking = null;
  }
</script>

<div class="customization" id="customization">
  <ViewList
    id="customize-project"
    title="Project view"
    view={c.project_view}
    labels={VIEW_LABELS}
    onchange={changeView('project')}
  >
    <p class="menu-note">The tabs every project shows.</p>
  </ViewList>

  <ViewList
    id="customize-all"
    title="All Projects view"
    view={c.all_projects_view}
    labels={OVERVIEW_LABELS}
    onchange={changeView('all')}
  >
    {#snippet after(tab)}
      {#if tab === 'projects'}
        <li class="customize-option">
          <label
            ><input
              type="checkbox"
              id="customize-timeline-strip"
              checked={c.timeline_strip}
              onchange={(e) => change({ ...c, timeline_strip: e.currentTarget.checked })}
            /> Show the timeline strip on Overview</label
          >
        </li>
      {/if}
    {/snippet}
  </ViewList>

  <ViewList
    id="customize-chips"
    title="Task cards"
    view={chipRows(c.card_chips)}
    labels={CHIP_LABELS}
    keepOne={false}
    onchange={changeChips}
  >
    <p class="menu-note">What cards show of each task, as its name or as a swatch of its color.</p>
    {#snippet control(chip)}
      <select
        class="customize-look"
        id="customize-chips-{chip}-look"
        aria-label="How cards show {CHIP_LABELS[chip]}"
        value={lookOf(chip)}
        onchange={(e) => change({ ...c, card_chips: withLook(c.card_chips, chip, e.currentTarget.value as ChipLook) })}
      >
        <option value="text">as text</option>
        <option value="color">as color</option>
      </select>
    {/snippet}
  </ViewList>

  <section class="customize-view" aria-labelledby="customize-pills-title">
    <h4 class="menu-label" id="customize-pills-title">Progress and activity pills</h4>
    <p class="menu-note">The two at the right of a page's header, beside the search.</p>
    <div class="customize-tabs" id="customize-pills" role="radiogroup" aria-labelledby="customize-pills-title">
      {#each PILLS as { style, label } (style)}
        <label class="customize-option"
          ><input
            type="radio"
            name="customize-pills"
            id="customize-pills-{style}"
            value={style}
            checked={c.pills === style}
            onchange={() => change({ ...c, pills: style })}
          />
          {label}</label
        >
      {/each}
    </div>
  </section>

  {#if customization.problem}
    <p class="customize-problem" id="customize-problem" role="alert">{customization.problem}</p>
  {/if}

  {#if asking}
    {@const action = asking === 'everything' ? 'Show everything' : 'Back to the defaults'}
    <div class="customize-confirm" id="customize-confirm" role="group" aria-label={action}>
      <p>
        {asking === 'everything'
          ? 'Every tab of both views, the timeline strip, every chip on cards, and the pills as buttons?'
          : 'Kanban only in projects, Overview only in All Projects, the priority only on cards, the pills basic?'}
      </p>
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
  {:else}
    <div class="customize-actions">
      <button class="customize-button" id="customize-everything" onclick={() => (asking = 'everything')}
        >Show everything</button
      >
      <button class="customize-button" id="customize-defaults" onclick={() => (asking = 'defaults')}
        >Back to the defaults</button
      >
    </div>
  {/if}
</div>
