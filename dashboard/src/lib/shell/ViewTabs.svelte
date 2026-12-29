<script lang="ts" generics="T extends string">
  import { adjacent } from '../tabs';
  import Icon, { type IconName } from '../ui/Icon.svelte';

  interface Badge {
    count: number;
    says: string;
    id?: string;
  }

  interface TabKey {
    number: number;
    label: string;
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
    visitingOff = false,
    keys = {},
    keysShown = false,
  }: {
    views: readonly { id: T; label: string; icon: IconName }[];
    current: T;
    onselect: (view: T) => void;
    idPrefix: string;
    panel: (view: T) => string;
    label: string;
    badges?: Partial<Record<T, Badge>>;
    visiting?: T | null;
    onadd?: (view: T) => void;
    visitingOff?: boolean;
    keys?: Partial<Record<T, TabKey>>;
    keysShown?: boolean;
  } = $props();

  function accessibleName(label: string, badge: Badge | undefined, key: TabKey | undefined): string | undefined {
    const parts = [label, badge?.count ? `${badge.count} ${badge.says}` : null, key?.label ?? null];
    const named = parts.filter((part) => part !== null).join(', ');
    return named === label ? undefined : named;
  }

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
        {@const key = keys[view.id]}
        <button
          bind:this={buttons[view.id]}
          class="view-tab"
          class:visiting={visiting === view.id}
          title={visiting !== view.id
            ? undefined
            : visitingOff
              ? `${view.label} is off in Settings ▸ Features: shown for this link`
              : 'Not one of your tabs: shown for this link'}
          id="{idPrefix}{view.id}"
          data-view={view.id}
          role="tab"
          aria-selected={current === view.id}
          aria-controls={panel(view.id)}
          tabindex={current === view.id ? 0 : -1}
          aria-label={accessibleName(view.label, badge, key)}
          onclick={() => onselect(view.id)}
          {onkeydown}
          ><Icon name={view.icon} size={15} />{view.label}{#if keysShown && key}<span
              class="view-tab-key"
              aria-hidden="true">{key.number}</span
            >{:else if badge?.count}<span class="view-tab-badge" id={badge.id} title="{badge.count} {badge.says}"
            ></span>{/if}</button
        >
      {/each}
    </div>
    {#if visiting !== null && onadd}
      {#if visitingOff}
        <span class="view-tab-off" id="{idPrefix}off">{views.find((v) => v.id === visiting)?.label} is off</span>
      {/if}
      <button class="view-tab-add" id="{idPrefix}add" type="button" onclick={() => onadd(visiting)}
        >{visitingOff ? 'Turn on' : 'Add to my tabs'}</button
      >
    {/if}
  </div>
{/if}
