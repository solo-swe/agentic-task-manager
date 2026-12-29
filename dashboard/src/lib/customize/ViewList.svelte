<script lang="ts" generics="T extends string">
  import { tick, type Snippet } from 'svelte';
  import { isLastShown, move, setShown, toggle, type ViewTab } from '../customization';
  import Icon, { type IconName } from '../ui/Icon.svelte';

  let {
    id,
    title,
    view,
    entry: describe,
    onchange,
    keepOne = true,
    control,
    children,
    off = () => false,
    locked = () => false,
    onfeatures,
  }: {
    locked?: (tab: T) => boolean;
    id: string;
    title?: string;
    view: readonly ViewTab<T>[];
    entry: (tab: T) => { label: string; icon?: IconName };
    onchange: (view: ViewTab<T>[]) => void;
    keepOne?: boolean;
    control?: Snippet<[T]>;
    children?: Snippet;
    off?: (tab: T) => boolean;
    onfeatures?: (tab: T) => void;
  } = $props();

  const boxes: Partial<Record<string, HTMLInputElement>> = $state({});
  async function onkeydown(e: KeyboardEvent, tab: T) {
    const step = !e.altKey ? 0 : e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0;
    if (!step) return;
    e.preventDefault();
    onchange(move(view, tab, step));
    await tick();
    boxes[tab]?.focus();
  }

  let list = $state<HTMLUListElement>();
  const rows: Partial<Record<string, HTMLElement>> = $state({});
  let drag = $state<{ tab: T; from: number; to: number; grab: number; slots: number[] } | null>(null);
  let top = $state(0);

  function lift(e: PointerEvent, tab: T) {
    if (e.button !== 0 || !list) return;
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    const from = view.findIndex((t) => t.tab === tab);
    if (from < 0 || !rows[tab]) return;
    const slots = view.map((t) => rows[t.tab]?.offsetTop ?? 0);
    drag = { tab, from, to: from, grab: e.clientY - list.getBoundingClientRect().top - slots[from], slots };
    top = slots[from];
  }

  function follow(e: PointerEvent) {
    if (!drag || !list || !drag.slots.length) return;
    const { slots, grab } = drag;
    const last = slots.length - 1;
    top = Math.max(slots[0], Math.min(slots[last], e.clientY - list.getBoundingClientRect().top - grab));
    let to = 0;
    for (let i = 1; i <= last; i++) if (Math.abs(slots[i] - top) < Math.abs(slots[to] - top)) to = i;
    if (to !== drag.to) drag = { ...drag, to };
  }

  function drop() {
    if (!drag) return;
    const { tab, from, to } = drag;
    drag = null;
    if (to !== from) onchange(move(view, tab, to - from));
  }

  function shift(index: number): number {
    if (!drag || !drag.slots.length) return 0;
    const { from, to, slots } = drag;
    if (index === from) return top - slots[from];
    if (from < to && index > from && index <= to) return slots[index - 1] - slots[index];
    if (to < from && index >= to && index < from) return slots[index + 1] - slots[index];
    return 0;
  }
</script>

<section class="customize-view" aria-labelledby="{id}-title">
  {#if title}<h3 class="customize-title" id="{id}-title">{title}</h3>{/if}
  {@render children?.()}
  <ul class="customize-tabs" class:moving={drag !== null} {id} bind:this={list}>
    {#each view as entry, index (entry.tab)}
      {@const always = locked(entry.tab)}
      {@const about = describe(entry.tab)}
      {@const last = keepOne && isLastShown(view, entry.tab)}
      {#if off(entry.tab)}
        <li
          class="customize-tab off"
          data-tab={entry.tab}
          id="{id}-{entry.tab}-off"
          bind:this={rows[entry.tab]}
          style:translate={drag ? `0 ${shift(index)}px` : null}
        >
          <span class="customize-handle" aria-hidden="true"></span>
          {#if about.icon}<Icon name={about.icon} size={14} />{/if}
          <span class="customize-name">{about.label}</span>
          <button class="customize-off-link" onclick={() => onfeatures?.(entry.tab)}>Off in Features</button>
        </li>
      {:else}
        <li
          class="customize-tab"
          class:dragging={drag?.tab === entry.tab}
          class:hidden={!entry.shown && !always}
          data-tab={entry.tab}
          bind:this={rows[entry.tab]}
          style:translate={drag ? `0 ${shift(index)}px` : null}
        >
          <span
            class="customize-handle"
            aria-hidden="true"
            title="Drag to move; or ⌥↑ and ⌥↓"
            onpointerdown={(e) => lift(e, entry.tab)}
            onpointermove={follow}
            onpointerup={drop}
            onpointercancel={drop}><Icon name="grip-vertical" size={14} /></span
          >
          {#if about.icon}<Icon name={about.icon} size={14} />{/if}
          <label class="customize-name" for="{id}-{entry.tab}">{about.label}</label>
          {@render control?.(entry.tab)}
          {#if always}<span class="customize-always">Always shown</span>{/if}
          <label
            class="view-switch"
            class:locked={always}
            title={always ? 'Always shown' : last ? 'One tab stays shown' : undefined}
            ><input
              bind:this={boxes[entry.tab]}
              type="checkbox"
              id="{id}-{entry.tab}"
              checked={entry.shown || always}
              aria-disabled={always || last}
              aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown"
              onclick={(e) => (always || last) && e.preventDefault()}
              onchange={(e) => onchange((keepOne ? toggle : setShown)(view, entry.tab, e.currentTarget.checked))}
              onkeydown={(e) => onkeydown(e, entry.tab)}
            /><span class="toggle-track"></span></label
          >
        </li>
      {/if}
    {/each}
  </ul>
</section>

<style>
  /* Settings ▸ View (ATM-903, ATM-964): each view a list of its tabs, checked or not, moved by their handles.
     ATM-1144: from app.css */
  .customize-view {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
  }
  .customize-title {
    font-size: var(--text-md);
    font-weight: 600;
    margin: 0;
  }
  /* The rows as one group, a hairline between two (Settings' grouped lists) */
  .customize-tabs {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    list-style: none;
    margin: 0;
    overflow: hidden;
    padding: 0;
  }
  .customize-tab {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    min-height: var(--space-10);
    padding: var(--space-2) var(--space-5) var(--space-2) var(--space-3);
  }
  .customize-tabs > li + li {
    border-top: 1px solid var(--border);
  }
  /* A row moving: lifted over the others, following the pointer, which slide aside to open its place */
  .customize-tabs.moving {
    cursor: grabbing;
    overflow: visible;
    user-select: none;
  }
  .customize-tabs.moving > li {
    position: relative;
    transition: translate 0.15s ease;
  }
  .customize-tab.dragging {
    background: var(--surface2);
    border-radius: var(--radius-md);
    box-shadow:
      0 0 0 1px var(--border),
      0 8px 24px color-mix(in srgb, var(--overlay) 45%, transparent);
    transition: none !important;
    z-index: 2;
  }
  .customize-tab.dragging,
  .customize-tab.dragging + li {
    border-top-color: transparent !important;
  }
  /* A tab switched off: its name dimmed, so the shown ones read first */
  .customize-tab.hidden .customize-name,
  .customize-tab.hidden > :global(svg) {
    color: var(--text-muted);
  }
  .customize-name {
    cursor: pointer;
    flex: 1 1 auto;
    min-width: 0;
  }
  .customize-handle {
    color: var(--text-muted);
    cursor: grab;
    display: inline-flex;
    opacity: 0.6;
    touch-action: none;
    user-select: none;
    width: 14px;
  }
  .customize-tabs.moving .customize-handle {
    cursor: grabbing;
  }
  .customize-tab:hover .customize-handle {
    opacity: 1;
  }
  /* A tab of a feature turned off (ATM-964): grayed in its place, a link to its switch */
  .customize-tab.off {
    color: var(--text-muted);
  }
  .customize-tab.off .customize-name {
    cursor: default;
  }
  .customize-off-link {
    background: none;
    border: none;
    color: var(--accent);
    cursor: pointer;
    font: inherit;
    font-size: var(--text-xs);
    padding: 0;
  }
  /* A row's switch: the Features switches' (app.css), its checkbox kept in the tab order */
  .view-switch {
    cursor: pointer;
    display: inline-flex;
    flex: none;
  }
  .view-switch input {
    height: 0;
    opacity: 0;
    position: absolute;
    width: 0;
  }
  /* A tab always shown: its switch on, dimmed, never turned off */
  .view-switch.locked {
    cursor: default;
    opacity: 0.5;
  }
  .customize-always {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
</style>
