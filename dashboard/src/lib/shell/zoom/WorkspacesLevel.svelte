<script lang="ts">
  import { placeAddress } from '../../address';
  import { navigate } from '../../navigation';
  import { rovingFocus } from '../../roving-focus';
  import { dashboard } from '../../state.svelte';
  import { tabActions, wantsNewTab } from '../../tab-actions';
  import Icon from '../../ui/Icon.svelte';
  import WorkspaceMark, { workspaceName } from '../../ui/WorkspaceMark.svelte';
  import WorkspaceDraft from '../../workspaces/WorkspaceDraft.svelte';
  import { zoomTo } from './zoom';

  let { draft }: { draft: boolean } = $props();

  const tabs = tabActions();
  const plural = (n: number) => `${n} project${n === 1 ? '' : 's'}`;

  function follow(e: MouseEvent, href: string) {
    e.preventDefault();
    if (wantsNewTab(e)) tabs.open(href);
    else zoomTo(href, 'in', e.currentTarget as Element);
  }
</script>

<!-- The workspaces' level in the zoom shell (found trying it, ATM-1411): a card per workspace, which zooms into it, and
     New workspace; a workspace is edited on its own level -->
<section class="workspaces-level" id="workspaces-level">
  <header class="workspaces-level-head">
    <h2 class="workspaces-level-name">Workspaces</h2>
    <button
      class="workspaces-level-button"
      id="workspaces-level-new"
      disabled={draft}
      onclick={() => navigate(dashboard.workspacesScreen({ draft: true }))}
      ><Icon name="plus" size={14} /> New workspace</button
    >
  </header>
  {#if draft}
    <WorkspaceDraft />
  {:else}
    <div
      class="workspaces-level-grid"
      id="workspaces-level-grid"
      {@attach rovingFocus('.workspaces-level-card', '.workspaces-level-card.active')}
    >
      {#each dashboard.workspaces as workspace (workspace.id)}
        {@const href = placeAddress({ level: 'workspace', workspace: workspace.id })}
        <a
          class="workspaces-level-card"
          class:active={workspace.id === dashboard.workspace}
          data-id={workspace.id}
          {href}
          onclick={(e) => follow(e, href)}
        >
          <WorkspaceMark {workspace} size={32} />
          <span class="workspaces-level-card-text">
            <span class="workspaces-level-card-name">{workspaceName(workspace)}</span>
            <span class="workspaces-level-card-line"
              >{plural(workspace.projects)}{#if workspace.id === dashboard.workspace}<span
                  class="workspaces-level-active">active</span
                >{/if}</span
            >
          </span>
        </a>
      {/each}
    </div>
  {/if}
</section>

<style>
  .workspaces-level {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    padding: var(--space-6) 0;
  }
  .workspaces-level-head {
    align-items: center;
    display: flex;
    gap: var(--space-4);
  }
  .workspaces-level-name {
    font-size: var(--text-lg);
    margin: 0 auto 0 0;
  }
  .workspaces-level-button {
    align-items: center;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    color: var(--text);
    display: inline-flex;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-4);
  }
  .workspaces-level-grid {
    display: grid;
    gap: var(--space-6);
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
  }
  .workspaces-level-card {
    align-items: center;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    color: var(--text);
    display: flex;
    gap: var(--space-4);
    padding: var(--space-6);
    text-decoration: none;
  }
  .workspaces-level-card:hover {
    border-color: var(--text-muted);
  }
  .workspaces-level-card-text {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
  }
  .workspaces-level-card-name {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .workspaces-level-card-line {
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
  .workspaces-level-active {
    color: var(--accent);
    margin-left: var(--space-2);
  }
</style>
