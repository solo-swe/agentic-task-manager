<script lang="ts" generics="T extends string">
  // One view of the user's customization (ATM-903, docs/ui-simplification-design.md §5.1): its tabs in their order,
  // each checked (shown) or not. Drag a row by its handle, or ⌥↑ and ⌥↓ on its checkbox, to move it; the last tab
  // checked can't be unchecked, so a page always has one.
  import { tick, type Snippet } from 'svelte';
  import { isLastShown, moved, movedBefore, toggled, type ViewTab } from '../customization';

  let {
    id,
    title,
    view,
    labels,
    onchange,
    after,
    children,
  }: {
    /** Prefix of its elements' ids: `<id>-<tab>` for a tab's checkbox */
    id: string;
    title: string;
    view: readonly ViewTab<T>[];
    labels: Record<T, string>;
    onchange: (view: ViewTab<T>[]) => void;
    /** What follows a tab's row (All Projects' timeline strip, under its Overview) */
    after?: Snippet<[T]>;
    /** What comes before the list, under the title */
    children?: Snippet;
  } = $props();

  // The checkboxes, to keep the focus on the one moved (`$state`, as `bind:this` into an object's property needs)
  const boxes: Partial<Record<string, HTMLInputElement>> = $state({});
  /** The tab being dragged, if any */
  let dragged = $state<T | null>(null);

  async function onkeydown(e: KeyboardEvent, tab: T) {
    const step = !e.altKey ? 0 : e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0;
    if (!step) return;
    e.preventDefault();
    onchange(moved(view, tab, step));
    await tick();
    boxes[tab]?.focus();
  }

  function ondrop(e: DragEvent, before: T | null) {
    e.preventDefault();
    if (dragged !== null) onchange(movedBefore(view, dragged, before));
    dragged = null;
  }
</script>

<section class="customize-view" aria-labelledby="{id}-title">
  <h4 class="menu-label" id="{id}-title">{title}</h4>
  {@render children?.()}
  <ul class="customize-tabs" {id}>
    {#each view as entry (entry.tab)}
      {@const last = isLastShown(view, entry.tab)}
      <li
        class="customize-tab"
        class:dragging={dragged === entry.tab}
        data-tab={entry.tab}
        ondragover={(e) => dragged !== null && e.preventDefault()}
        ondrop={(e) => ondrop(e, entry.tab)}
      >
        <span
          class="customize-handle"
          draggable="true"
          aria-hidden="true"
          title="Drag to move; or ⌥↑ and ⌥↓"
          ondragstart={(e) => {
            dragged = entry.tab;
            e.dataTransfer?.setData('text/plain', entry.tab);
          }}
          ondragend={() => (dragged = null)}>⠿</span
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
            onchange={(e) => onchange(toggled(view, entry.tab, e.currentTarget.checked))}
            onkeydown={(e) => onkeydown(e, entry.tab)}
          />
          {labels[entry.tab]}</label
        >
      </li>
      {@render after?.(entry.tab)}
    {/each}
    <li
      class="customize-end"
      aria-hidden="true"
      ondragover={(e) => dragged !== null && e.preventDefault()}
      ondrop={(e) => ondrop(e, null)}
    ></li>
  </ul>
</section>
