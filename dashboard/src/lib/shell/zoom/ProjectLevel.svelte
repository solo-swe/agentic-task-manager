<script lang="ts">
  import { addProjectPage, type Scope } from '../../address';
  import { shownProjectTabs } from '../../customization';
  import { customization } from '../../customization.svelte';
  import { levelTiles } from '../../level-tiles';
  import { rememberedTab } from '../../project-tabs';
  import { rovingFocus } from '../../roving-focus';
  import { dashboard } from '../../state.svelte';
  import { tabActions, wantsNewTab } from '../../tab-actions';
  import Icon from '../../ui/Icon.svelte';
  import { zoomTo } from './zoom';

  let { workspace, scope }: { workspace: string; scope: Scope } = $props();

  const tabs = tabActions();
  const summaries = $derived(
    dashboard.projects
      .filter((p) => !p.missing && (scope.kind === 'all' || p.id === scope.id))
      .flatMap((p) => (p.summary ? [p.summary] : [])),
  );
  const tiles = $derived(levelTiles(workspace, scope, customization.value, summaries));
  const last = $derived(
    scope.kind === 'all' ? dashboard.overviewTab : rememberedTab(scope.id, shownProjectTabs(customization.value)),
  );
  const onlyProject = $derived(
    scope.kind === 'project' && dashboard.workspaces.length === 1 && dashboard.projects.length === 1,
  );
  const storeSwitch = $derived(scope.kind === 'project' ? (summaries[0]?.store_switch ?? null) : null);

  function open(e: MouseEvent, href: string) {
    e.preventDefault();
    if (wantsNewTab(e)) tabs.open(href);
    else zoomTo(href, 'in', e.currentTarget as Element);
  }
</script>

<!-- A store switch this clone can't follow yet (ADR-022 §9): what to do, above the project's views -->
{#if storeSwitch}
  <p class="store-switch-notice" id="store-switch-notice" role="status">
    <Icon name="triangle-alert" size={16} /><span class="store-switch-line">{storeSwitch.line}</span>
  </p>
{/if}
<!-- A project's level in the zoom shell (ATM-1393, docs/zoom-shell-design.md §2): its views as tiles, the one last
     shown outlined. The only project's is the top of the shell, Add another project there too, to the workspace's
     page with Add project open (ATM-1411) -->
<section
  class="project-level"
  id="project-level"
  aria-label="Views"
  {@attach rovingFocus('.level-tile', '.level-tile.last')}
>
  {#each tiles as tile (tile.view)}
    <a
      class="level-tile"
      class:last={tile.view === last}
      data-view={tile.view}
      href={tile.address}
      onclick={(e) => open(e, tile.address)}
    >
      <span class="level-tile-name"><Icon name={tile.icon} size={16} />{tile.label}</span>
      {#if tile.line}<span class="level-tile-line">{tile.line}</span>{/if}
    </a>
  {/each}
  {#if onlyProject}
    {@const add = addProjectPage(workspace)}
    <a class="level-tile add" id="project-level-add" href={add} onclick={(e) => open(e, add)}
      ><span class="level-tile-name"><Icon name="plus" size={16} />Add another project</span></a
    >
  {/if}
</section>

<style>
  .store-switch-notice {
    align-items: center;
    background: var(--surface);
    border: 1px solid var(--yellow);
    border-radius: var(--radius-lg);
    color: var(--text);
    display: flex;
    gap: var(--space-3);
    margin: var(--space-6) 0 0;
    padding: var(--space-4) var(--space-5);
  }
  .store-switch-line {
    display: inline-block;
  }
  .store-switch-line::first-letter {
    text-transform: uppercase;
  }
  .store-switch-notice :global(svg) {
    color: var(--yellow);
    flex: none;
  }
  .project-level {
    display: grid;
    gap: var(--space-5);
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    padding: var(--space-6) 0;
  }
  .level-tile {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    color: var(--text);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-5);
    text-decoration: none;
  }
  .level-tile:hover {
    border-color: var(--text-muted);
  }
  .level-tile.add {
    border-style: dashed;
    color: var(--text-muted);
    justify-content: center;
  }
  .level-tile.last {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }
  .level-tile-name {
    align-items: center;
    display: flex;
    font-weight: 600;
    gap: var(--space-3);
  }
  .level-tile-line {
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
</style>
