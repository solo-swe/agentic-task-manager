<script lang="ts" generics="T extends string">
  // One view of the user's customization (ATM-903, docs/ui-simplification-design.md §5.1): its tabs in their order,
  // each switched on (shown) or off, as a group of rows. Drag a row by its handle, or ⌥↑ and ⌥↓ on its switch, to move
  // it; the last tab shown can't be switched off, so a page always has one. The cards' chips are listed the same way
  // (ATM-905, §5.2), where none need stay on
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
    /** Whether a row is always shown (a project's Kanban, All Projects' Overview): moved, never switched off */
    locked?: (tab: T) => boolean;
    /** Prefix of its elements' ids: `<id>-<tab>` for a tab's switch */
    id: string;
    /** Its heading; none when the page heads it itself, with an element whose id is `<id>-title` (Look's labels) */
    title?: string;
    view: readonly ViewTab<T>[];
    /** A row's name, and its icon if it has one (a tab's: tabs.ts `tabEntry`) */
    entry: (tab: T) => { label: string; icon?: IconName };
    onchange: (view: ViewTab<T>[]) => void;
    /** Whether one row stays on: a view's tabs, not the cards' chips */
    keepOne?: boolean;
    /** What a row has before its switch (a chip's text or color) */
    control?: Snippet<[T]>;
    /** What comes between the title and the rows */
    children?: Snippet;
    /** Whether a row's feature is turned off (ATM-964, docs/settings-page-design.md §3.3): grayed in its place, neither
     * switched nor moved, its switch kept for when it is turned on */
    off?: (tab: T) => boolean;
    /** A grayed row's "off in Features": the Features section, at the row's switch */
    onfeatures?: (tab: T) => void;
  } = $props();

  // The switches, to keep the focus on the one moved (`$state`, as `bind:this` into an object's property needs)
  const boxes: Partial<Record<string, HTMLInputElement>> = $state({});
  async function onkeydown(e: KeyboardEvent, tab: T) {
    const step = !e.altKey ? 0 : e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0;
    if (!step) return;
    e.preventDefault();
    onchange(move(view, tab, step));
    await tick();
    boxes[tab]?.focus();
  }

  // Moving a row with the pointer, as a list in the system settings does: pressed on its handle, the row lifts and
  // follows the pointer, the others slide aside to open its new place, and let go it drops there. The rows stay where
  // they are in the page while it moves (each slides by a transform); the view changes once, on the drop
  let list = $state<HTMLUListElement>();
  const rows: Partial<Record<string, HTMLElement>> = $state({});
  /** The row carried: where it was, where it goes, and how far the pointer is into it */
  let drag = $state<{ tab: T; from: number; to: number; grab: number; slots: number[] } | null>(null);
  /** The carried row's top, in the list's coordinates, following the pointer */
  let top = $state(0);

  function lift(e: PointerEvent, tab: T) {
    if (e.button !== 0 || !list) return;
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    const from = view.findIndex((t) => t.tab === tab);
    if (from < 0 || !rows[tab]) return;
    // Each row's place, measured as the drag starts
    const slots = view.map((t) => rows[t.tab]?.offsetTop ?? 0);
    drag = { tab, from, to: from, grab: e.clientY - list.getBoundingClientRect().top - slots[from], slots };
    top = slots[from];
  }

  function follow(e: PointerEvent) {
    if (!drag || !list || !drag.slots.length) return;
    const { slots, grab } = drag;
    const last = slots.length - 1;
    top = Math.max(slots[0], Math.min(slots[last], e.clientY - list.getBoundingClientRect().top - grab));
    // The slot whose place is nearest the row's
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

  /** How far a row slides while another is carried: the carried one to the pointer, those between its old and new
   * place by one slot, toward its old place */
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
