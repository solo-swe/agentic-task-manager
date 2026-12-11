<script lang="ts" generics="T extends string">
  // One view of the user's customization (ATM-903, docs/ui-simplification-design.md §5.1): its tabs in their order,
  // each checked (shown) or not. Drag a row by its handle, or ⌥↑ and ⌥↓ on its checkbox, to move it; the last tab
  // checked can't be unchecked, so a page always has one. The cards' chips are listed the same way (ATM-905, §5.2),
  // where none need stay checked
  import { tick, type Snippet } from 'svelte';
  import { isLastShown, move, moveBefore, setShown, toggle, type ViewTab } from '../customization';

  let {
    id,
    title,
    view,
    labels,
    onchange,
    keepOne = true,
    control,
    after,
    children,
  }: {
    /** Prefix of its elements' ids: `<id>-<tab>` for a tab's checkbox */
    id: string;
    title: string;
    view: readonly ViewTab<T>[];
    labels: Record<T, string>;
    onchange: (view: ViewTab<T>[]) => void;
    /** Whether one row stays checked: a view's tabs, not the cards' chips */
    keepOne?: boolean;
    /** What a row has after its label (a chip's text or color) */
    control?: Snippet<[T]>;
    /** What follows a tab's row (All Projects' timeline strip, under its Overview) */
    after?: Snippet<[T]>;
    /** What comes before the list, under the title */
    children?: Snippet;
  } = $props();

  // The checkboxes, to keep the focus on the one moved (`$state`, as `bind:this` into an object's property needs)
  const boxes: Partial<Record<string, HTMLInputElement>> = $state({});
  /** The tab a drag carries, if any */
  let carried = $state<T | null>(null);

  async function onkeydown(e: KeyboardEvent, tab: T) {
    const step = !e.altKey ? 0 : e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0;
    if (!step) return;
    e.preventDefault();
    onchange(move(view, tab, step));
    await tick();
    boxes[tab]?.focus();
  }

  function ondrop(e: DragEvent, before: T | null) {
    e.preventDefault();
    if (carried !== null) onchange(moveBefore(view, carried, before));
    carried = null;
  }
</script>

<section class="customize-view" aria-labelledby="{id}-title">
  <h4 class="menu-label" id="{id}-title">{title}</h4>
  {@render children?.()}
  <ul class="customize-tabs" {id}>
    {#each view as entry (entry.tab)}
      {@const last = keepOne && isLastShown(view, entry.tab)}
      <li
        class="customize-tab"
        class:dragging={carried === entry.tab}
        data-tab={entry.tab}
        ondragover={(e) => carried !== null && e.preventDefault()}
        ondrop={(e) => ondrop(e, entry.tab)}
      >
        <span
          class="customize-handle"
          draggable="true"
          aria-hidden="true"
          title="Drag to move; or ⌥↑ and ⌥↓"
          ondragstart={(e) => {
            carried = entry.tab;
            e.dataTransfer?.setData('text/plain', entry.tab);
          }}
          ondragend={() => (carried = null)}>⠿</span
        >
        <label title={last ? 'One tab stays shown' : undefined}
          ><input
            bind:this={boxes[entry.tab]}
            type="checkbox"
            id="{id}-{entry.tab}"
            checked={entry.shown}
            aria-disabled={last}
            aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown"
            onclick={(e) => last && e.preventDefault()}
            onchange={(e) => onchange((keepOne ? toggle : setShown)(view, entry.tab, e.currentTarget.checked))}
            onkeydown={(e) => onkeydown(e, entry.tab)}
          />
          {labels[entry.tab]}</label
        >
        {@render control?.(entry.tab)}
      </li>
      {@render after?.(entry.tab)}
    {/each}
    <li
      class="customize-end"
      aria-hidden="true"
      ondragover={(e) => carried !== null && e.preventDefault()}
      ondrop={(e) => ondrop(e, null)}
    ></li>
  </ul>
</section>
