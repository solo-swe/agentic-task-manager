<script lang="ts">
  import type { Scope } from '../../address';
  import { shownProjectTabs } from '../../customization';
  import { customization } from '../../customization.svelte';
  import { levelTiles } from '../../level-tiles';
  import { rememberedTab } from '../../project-tabs';
  import { dashboard } from '../../state.svelte';
  import { tabActions, wantsNewTab } from '../../tab-actions';
  import Icon from '../../ui/Icon.svelte';
  import WorkspaceEditor from '../../workspaces/WorkspaceEditor.svelte';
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
  const entry = $derived(dashboard.workspaces.find((w) => w.id === workspace) ?? null);
  const onlyProject = $derived(
    scope.kind === 'project' && dashboard.workspaces.length === 1 && dashboard.projects.length === 1,
  );
  let adding = $state(false);

  function open(e: MouseEvent, href: string) {
    e.preventDefault();
    if (wantsNewTab(e)) tabs.open(href);
    else zoomTo(href, 'in', e.currentTarget as Element);
  }
</script>

<!-- A project's level in the zoom shell (ATM-1393, docs/zoom-shell-design.md §2): its views as tiles, the one last
     shown outlined. The only project's is the top of the shell, Add another project there too (ATM-1411) -->
{#if adding && entry}
  <section class="project-level-adding" id="project-level-adding">
    <button class="project-level-done" id="project-level-add-done" onclick={() => (adding = false)}>Done</button>
    <WorkspaceEditor workspace={entry} adding />
  </section>
{:else}
  <section class="project-level" id="project-level" aria-label="Views">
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
    {#if onlyProject && entry}
      <button class="level-tile add" id="project-level-add" onclick={() => (adding = true)}
        ><span class="level-tile-name"><Icon name="plus" size={16} />Add another project</span></button
      >
    {/if}
  </section>
{/if}

<style>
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
    cursor: pointer;
    font: inherit;
    justify-content: center;
    text-align: left;
  }
  .project-level-adding {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    padding: var(--space-6) 0;
  }
  .project-level-done {
    align-self: flex-end;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    color: var(--text);
    cursor: pointer;
    font: inherit;
    padding: var(--space-2) var(--space-4);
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
