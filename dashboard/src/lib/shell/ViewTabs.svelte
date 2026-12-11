<script lang="ts" generics="T extends string">
  // A page's views as one flat row of tabs (ATM-902, docs/ui-simplification-design.md §2): a project's Kanban, Task
  // List, Dependencies, … and All projects' Overview, Kanban, …, with no items above them. With a single tab there is
  // nothing to switch between, so no row is drawn (§2.2). Each tab is a step in the page's history; the arrow keys
  // move between them.
  import { adjacent } from '../tabs';
  import Icon, { type IconName } from '../ui/Icon.svelte';

  interface Badge {
    count: number;
    /** What the count is, for the accessible name and the tooltip ("waiting for you") */
    says: string;
    id?: string;
  }

  let {
    views,
    current,
    onselect,
    idPrefix,
    panel,
    label,
    badges = {},
    visiting = null,
    onadd,
  }: {
    views: readonly { id: T; label: string; icon: IconName }[];
    current: T;
    onselect: (view: T) => void;
    /** The buttons' ids: `<idPrefix><view>` (`tab-kanban`, `overview-tab-board`) */
    idPrefix: string;
    /** The id of the panel a tab controls, by its view */
    panel: (view: T) => string;
    label: string;
    badges?: Partial<Record<T, Badge>>;
    /** The tab shown though the user's view hides it (a link to it, §2.3): the last, dashed, until it is left */
    visiting?: T | null;
    /** Its *Add to my tabs* */
    onadd?: (view: T) => void;
  } = $props();

  // The buttons, for moving the focus with the arrow keys (`$state`, as `bind:this` into an object's property needs)
  const buttons: Partial<Record<string, HTMLButtonElement>> = $state({});

  function onkeydown(e: KeyboardEvent) {
    const step = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const next = adjacent(
      views.map((v) => v.id),
      current,
      step,
    );
    onselect(next);
    buttons[next]?.focus();
  }
</script>

{#if views.length > 1}
  <div class="view-tabs-row">
    <div class="view-tabs" role="tablist" aria-label={label}>
      {#each views as view (view.id)}
        {@const badge = badges[view.id]}
        <button
          bind:this={buttons[view.id]}
          class="view-tab"
          class:visiting={visiting === view.id}
          title={visiting === view.id ? 'Not one of your tabs: shown for this link' : undefined}
          id="{idPrefix}{view.id}"
          data-view={view.id}
          role="tab"
          aria-selected={current === view.id}
          aria-controls={panel(view.id)}
          tabindex={current === view.id ? 0 : -1}
          aria-label={badge?.count ? `${view.label}, ${badge.count} ${badge.says}` : undefined}
          onclick={() => onselect(view.id)}
          {onkeydown}
          ><Icon name={view.icon} size={15} />{view.label}{#if badge?.count}<span
              class="view-tab-badge"
              id={badge.id}
              title="{badge.count} {badge.says}">{badge.count}</span
            >{/if}</button
        >
      {/each}
    </div>
    {#if visiting !== null && onadd}
      <button class="view-tab-add" id="{idPrefix}add" type="button" onclick={() => onadd(visiting)}
        >Add to my tabs</button
      >
    {/if}
  </div>
{/if}
