<script lang="ts">
  // Settings ▸ Look (ATM-964, docs/settings-page-design.md §3.1): the mode, as the ⋯ menu's switch; how the board is
  // drawn; the color theme, a list, its colors under it, each one the person can change (the theme then reads Custom);
  // the chips task cards show, each as text or color (ATM-905, a section of its own before); and beside them a small
  // board in the look chosen, its cards' chips the cards' own (CardChips)
  import { tick } from 'svelte';
  import {
    BOARD_STYLES,
    MODE_LABELS,
    MODE_PREFS,
    THEME_COLORS,
    THEMES,
    hexColor,
    type BoardStyle,
    type ModePref,
    type ThemeColor,
  } from '../appearance';
  import { PICKER_FALLBACK } from '../../themes';
  import {
    CHIP_LABELS,
    chipRows,
    featureOn,
    withChipRows,
    withLook,
    type CardChipName,
    type ChipLook,
    type Feature,
    type ViewTab,
  } from '../customization';
  import { customization } from '../customization.svelte';
  import ViewList from '../customize/ViewList.svelte';
  import type { KanbanCard as KanbanCardData } from '../kanban';
  import KanbanCard from '../kanban/KanbanCard.svelte';
  import { dashboard } from '../state.svelte';
  import { kindStyle } from '../theme';
  import type { Task } from '../types';
  import Icon, { type IconName } from '../ui/Icon.svelte';

  /** "Off in Features" on the Components chip: Features, at its switch */
  let { onfeature }: { onfeature: (feature: Feature | null) => void } = $props();

  const MODE_ICONS: Record<ModePref, IconName> = { system: 'monitor', light: 'sun', dark: 'moon' };
  const BOARD_ICONS: Record<BoardStyle, IconName> = {
    cards: 'square-kanban',
    'sticky-notes': 'paperclip',
    'hand-drawn': 'pencil',
  };

  /** The person changed a color in the mode shown: the theme is theirs */
  const custom = $derived(Object.keys(dashboard.themeColors[dashboard.mode] ?? {}).length > 0);
  const themeName = $derived(THEMES.find((t) => t.id === dashboard.theme)?.name ?? dashboard.theme);

  /** The colors shown now, as the page computes them: the theme's, with the person's over them */
  let colors = $state<Partial<Record<ThemeColor, string>>>({});
  $effect(() => {
    // Read again whenever what decides them changes (the page applies them in an effect of its own, App.svelte)
    void [dashboard.theme, dashboard.mode, dashboard.themeColors, dashboard.boardStyle];
    void tick().then(() => {
      const computed = getComputedStyle(document.documentElement);
      colors = Object.fromEntries(
        THEME_COLORS.map(({ token }) => [token, hexColor(computed.getPropertyValue(`--${token}`)) ?? PICKER_FALLBACK]),
      );
    });
  });

  /** Custom chosen in the list, before any color is changed: its colors are shown, from the theme chosen before */
  let customizing = $state(false);
  const showCustom = $derived(custom || customizing);

  function chooseTheme(e: Event) {
    const value = (e.currentTarget as HTMLSelectElement).value;
    customizing = value === 'custom';
    if (!customizing) dashboard.setTheme(value);
  }

  // The cards' chips (ATM-905): which, in what order, each as text or color
  const c = $derived(customization.value);
  const changeChips = (rows: ViewTab<CardChipName>[]) =>
    void customization.change({ ...c, card_chips: withChipRows(c.card_chips, rows) });
  const lookOf = (chip: CardChipName) => c.card_chips.find((x) => x.chip === chip)?.look ?? 'text';
  const setLook = (chip: CardChipName, look: ChipLook) =>
    void customization.change({ ...c, card_chips: withLook(c.card_chips, chip, look) });

  /** A task the preview's board shows: enough of one for the board's card */
  const task = (
    id: string,
    status: string,
    name: string,
    type: string,
    priority: string,
    labels: string[],
    components: string[],
  ) => ({ id, key: id, status, name, type, priority, labels, components }) as unknown as Task;
  /** The preview's board: the first two columns, with a card of each kind of note, as the board makes them */
  const PREVIEW: { title: string; color: string; cards: KanbanCardData[] }[] = [
    {
      title: 'To do',
      color: kindStyle('todo').color,
      cards: [
        {
          task: task('T-12', 'todo', 'Sketch the onboarding flow', 'feature', 'P1', ['ux'], ['web']),
          readiness: { ready: true },
          nextUp: false,
        },
        {
          task: task('T-14', 'todo', 'Fix the session timeout', 'bugfix', 'P0', ['auth'], ['api']),
          nextUp: false,
        },
      ],
    },
    {
      title: 'In progress',
      color: kindStyle('active').color,
      cards: [
        {
          task: task('T-9', 'in_progress', 'Write the contributing guide', 'docs', 'P2', ['docs'], []),
          nextUp: false,
        },
      ],
    },
  ];
</script>

<section class="settings-section look" id="settings-look" aria-labelledby="settings-look-title">
  <h1 class="settings-title" id="settings-look-title">Look</h1>
  <div class="look-layout">
    <div class="look-choices">
      <h2 class="settings-label" id="settings-mode-title">Mode</h2>
      <div class="mode-switch look-mode" role="radiogroup" aria-labelledby="settings-mode-title" id="settings-mode">
        {#each MODE_PREFS as pref (pref)}
          <button
            class="mode-btn"
            class:active={dashboard.modePref === pref}
            id="settings-mode-{pref}"
            role="radio"
            aria-checked={dashboard.modePref === pref}
            onclick={() => dashboard.setModePref(pref)}
            ><Icon name={MODE_ICONS[pref]} size={14} /> {MODE_LABELS[pref]}</button
          >
        {/each}
      </div>

      <h2 class="settings-label" id="settings-board-title">Board</h2>
      <div class="board-styles" role="radiogroup" aria-labelledby="settings-board-title" id="settings-board">
        {#each BOARD_STYLES as style (style.id)}
          <button
            class="board-style"
            class:selected={dashboard.boardStyle === style.id}
            id="settings-board-{style.id}"
            role="radio"
            aria-checked={dashboard.boardStyle === style.id}
            onclick={() => dashboard.setBoardStyle(style.id)}
            ><Icon name={BOARD_ICONS[style.id]} size={16} />{style.name}</button
          >
        {/each}
      </div>

      <h2 class="settings-label"><label for="settings-theme">Color theme</label></h2>
      <div class="theme-row">
        <select
          class="settings-select"
          id="settings-theme"
          value={showCustom ? 'custom' : dashboard.theme}
          onchange={chooseTheme}
        >
          {#each THEMES as theme (theme.id)}<option value={theme.id}>{theme.name}</option>{/each}
          <option value="custom">Custom</option>
        </select>
        {#if custom}
          <button class="customize-button" id="settings-theme-reset" onclick={() => dashboard.resetThemeColors()}
            >Reset to {themeName}</button
          >
        {/if}
      </div>
      {#if showCustom}
        <p class="settings-note">
          Starts from {themeName}. Click a color to change it: it changes in {dashboard.mode} mode only.
        </p>
        <div class="theme-colors" id="settings-theme-colors">
          {#each THEME_COLORS as { token, name } (token)}
            <label class="theme-color" title="{name}: {colors[token] ?? ''}">
              <input
                type="color"
                id="settings-color-{token}"
                value={colors[token] ?? PICKER_FALLBACK}
                oninput={(e) => dashboard.setThemeColor(token, e.currentTarget.value)}
              />
              <span class="theme-color-name">{name}</span>
            </label>
          {/each}
        </div>
      {/if}

      <!-- The cards' chips (ATM-905): which, in what order, each as its name or as a dot of its color; headed as the
           other choices are -->
      <h2 class="settings-label" id="customize-chips-title">Task cards</h2>
      <p class="settings-note look-chips-note">
        The chips a card shows, each as its name or as a dot of its color. Where a task stands (its sprint, stage,
        review, branch) shows when it applies.
      </p>
      <ViewList
        id="customize-chips"
        view={chipRows(c.card_chips)}
        entry={(chip) => ({ label: CHIP_LABELS[chip] })}
        keepOne={false}
        onchange={changeChips}
        off={(chip) => chip === 'components' && !featureOn(c, 'components')}
        onfeatures={() => onfeature('components')}
      >
        {#snippet control(chip)}
          <div class="chip-look" role="radiogroup" aria-label="How cards show {CHIP_LABELS[chip]}">
            {#each ['text', 'color'] as const as look (look)}
              <button
                class="chip-look-option"
                class:active={lookOf(chip) === look}
                id="customize-chips-{chip}-{look}"
                role="radio"
                aria-checked={lookOf(chip) === look}
                onclick={() => setLook(chip, look)}>{look === 'text' ? 'Text' : 'Color'}</button
              >
            {/each}
          </div>
        {/snippet}
      </ViewList>
    </div>

    <!-- The look chosen, on a small board drawn by the board's own rules (the same classes, so every theme and board
         style draws it as it draws the Kanban) -->
    <figure class="look-preview" id="settings-look-preview" aria-labelledby="settings-preview-title">
      <figcaption class="settings-label" id="settings-preview-title">Preview</figcaption>
      <div class="kanban-board" inert>
        {#each PREVIEW as column (column.title)}
          <section class="kanban-column">
            <header class="kanban-column-header">
              <span class="kanban-column-title" style:--column-color={column.color}>{column.title}</span>
              <span class="kanban-count">{column.cards.length}</span>
            </header>
            <div class="kanban-scroll">
              <div class="kanban-cards">
                {#each column.cards as card (card.task.id)}<KanbanCard {card} />{/each}
              </div>
            </div>
          </section>
        {/each}
      </div>
    </figure>
  </div>
</section>

<style>
  .look-layout {
    align-items: start;
    display: grid;
    gap: var(--space-10);
    grid-template-columns: minmax(280px, 1fr) minmax(0, 560px);
  }
  @media (max-width: 1100px) {
    .look-layout {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  .look-choices {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    min-width: 0;
  }
  .look-mode {
    max-width: 360px;
  }
  .look-mode .mode-btn {
    padding: var(--space-3) var(--space-4);
  }
  .theme-row {
    align-items: center;
    display: flex;
    gap: var(--space-4);
  }
  .theme-row select {
    min-width: 240px;
  }
  .theme-colors {
    display: grid;
    gap: var(--space-4) var(--space-6);
    grid-template-columns: repeat(3, max-content);
  }
  .theme-color {
    align-items: center;
    cursor: pointer;
    display: flex;
    gap: var(--space-3);
    font-size: var(--text-sm);
  }
  /* A small round swatch: the picker's own frame and padding taken away */
  .theme-color input {
    appearance: none;
    background: none;
    block-size: 18px;
    border: 1px solid var(--border);
    border-radius: 50%;
    cursor: pointer;
    flex: none;
    inline-size: 18px;
    overflow: hidden;
    padding: 0;
  }
  .theme-color input::-webkit-color-swatch-wrapper {
    padding: 0;
  }
  .theme-color input::-webkit-color-swatch {
    border: none;
    border-radius: 50%;
  }
  .theme-color input::-moz-color-swatch {
    border: none;
    border-radius: 50%;
  }
  .theme-color-name {
    color: var(--text-muted);
  }
  .board-styles {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4);
  }
  .board-style {
    align-items: center;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    color: var(--text);
    cursor: pointer;
    display: inline-flex;
    font: inherit;
    gap: var(--space-4);
    padding: var(--space-4) var(--space-6);
  }
  .board-style:hover {
    border-color: var(--text-muted);
  }
  .board-style.selected {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }
  /* The preview: a board of two columns at its own size, as the Kanban draws it, in a box of its own */
  .look-preview {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    margin: 0;
    padding: var(--space-6);
    position: sticky;
    top: var(--space-9);
  }
  .look-preview figcaption {
    margin: 0;
  }
  .look-preview .kanban-board {
    pointer-events: none;
  }
  .look-preview .kanban-column {
    min-width: 0;
  }
  .look-chips-note {
    margin: 0;
  }
  /* A chip's text or color: two segments */
  .chip-look {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    display: inline-flex;
    padding: var(--space-1);
  }
  .chip-look-option {
    background: none;
    border: none;
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    cursor: pointer;
    font: inherit;
    font-size: var(--text-xs);
    padding: var(--space-1) var(--space-4);
  }
  .chip-look-option.active {
    background: var(--surface2);
    color: var(--text);
  }
</style>
