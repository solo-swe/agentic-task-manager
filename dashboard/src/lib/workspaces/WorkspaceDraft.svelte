<script lang="ts">
  import { onMount } from 'svelte';
  import { addKnownProject, createWorkspace, loadMembers, type WorkspaceMember } from '../api/workspace-changes';
  import { placeAddress } from '../address';
  import { navigate } from '../navigation';
  import { focusOnShow } from '../reviews/focus';
  import { dashboard } from '../state.svelte';
  import Icon from '../ui/Icon.svelte';
  import { draftProblem, firstUnusedColor, knownElsewhere, workspaceId } from '../workspace-screen';
  import { makeActive } from './active';
  import WorkspaceLookPicker from './WorkspaceLookPicker.svelte';

  let name = $state('');
  let icon = $state('');
  let pickedColor = $state<string | null>(null);
  const color = $derived(pickedColor ?? firstUnusedColor(dashboard.workspaces));
  let picked = $state<string[]>([]);
  let busy = $state(false);
  let refused = $state<string | null>(null);
  let touched = $state(false);

  const problem = $derived(draftProblem(name, dashboard.workspaces));
  const id = $derived(workspaceId(name.trim()));

  let members = $state.raw(new Map<string, WorkspaceMember[]>());
  onMount(() => {
    void Promise.all(dashboard.workspaces.map(async (w) => [w.id, await loadMembers(w.id)] as const)).then(
      (all) => (members = new Map(all)),
    );
  });
  const known = $derived(
    knownElsewhere(
      members,
      dashboard.workspaces.map((w) => w.id),
      '',
    ),
  );
  const toggle = (path: string) =>
    (picked = picked.includes(path) ? picked.filter((p) => p !== path) : [...picked, path]);

  async function create() {
    touched = true;
    if (problem || busy) return;
    busy = true;
    const look = { name: name.trim(), color, ...(icon ? { icon } : {}) };
    const made = await createWorkspace(id, look);
    if (!made.ok) {
      refused = made.message;
      busy = false;
      return;
    }
    const failed: string[] = [];
    for (const project of known.filter((p) => picked.includes(p.path))) {
      const added = await addKnownProject(id, project.workspace, project.id);
      if (!added.ok) failed.push(`${project.name}: ${added.message}`);
    }
    await dashboard.loader.reloadWorkspaces();
    busy = false;
    refused = failed.length ? failed.join(' ') : null;
    if (dashboard.zoomShell) navigate(placeAddress({ level: 'workspace', workspace: id }));
    else makeActive(id);
  }
</script>

<form
  class="workspace-editor workspace-draft"
  id="workspace-draft"
  aria-label="New workspace"
  onsubmit={(e) => {
    e.preventDefault();
    void create();
  }}
>
  <header class="workspace-head">
    <WorkspaceLookPicker
      id="workspace-draft-look"
      workspace={{ id: id || '?', projects: 0, name: name.trim() || undefined, icon: icon || undefined, color }}
      onpick={(look) => {
        if (look.icon !== undefined) icon = look.icon;
        if (look.color !== undefined) pickedColor = look.color;
      }}
    />
    <div class="workspace-head-text">
      <input
        class="workspace-title-input"
        id="workspace-draft-name"
        bind:value={name}
        oninput={() => (touched = true)}
        placeholder="New workspace’s name"
        aria-label="Its name"
        required
        maxlength="64"
        {@attach focusOnShow}
      />
      {#if touched && problem}
        <p class="workspace-problem" id="workspace-draft-problem" role="alert">{problem}</p>
      {:else}
        <p class="workspace-sub">
          Not saved yet{#if picked.length}: {picked.length} project{picked.length === 1 ? '' : 's'} picked{/if}
        </p>
      {/if}
    </div>
    <div class="workspace-head-actions">
      <button
        type="button"
        class="workspace-button"
        id="workspace-draft-cancel"
        onclick={() => navigate(dashboard.workspacesScreen({ selected: dashboard.workspace }), { replace: true })}
        >Cancel</button
      >
      <button type="submit" class="workspace-button primary" id="workspace-draft-create" disabled={!!problem || busy}
        >Create</button
      >
    </div>
  </header>
  {#if refused}<p class="workspace-problem" role="alert">{refused}</p>{/if}

  <section class="workspace-section" aria-label="Projects">
    <div class="workspace-section-head">
      <h2>Projects <span class="workspace-count">{picked.length}</span></h2>
    </div>
    {#if known.length}
      <p class="workspace-sub">Pick the projects it starts with, or add them later.</p>
      <ul class="workspace-projects" id="workspace-pick">
        {#each known as project (project.path)}
          <li class="workspace-project pickable" class:picked={picked.includes(project.path)}>
            <button
              type="button"
              class="workspace-pick"
              data-id={project.id}
              aria-pressed={picked.includes(project.path)}
              onclick={() => toggle(project.path)}
            >
              <span class="workspace-project-top">
                <Icon name={picked.includes(project.path) ? 'circle-check' : 'folder'} size={16} />
                <span class="workspace-project-name">{project.name}</span>
              </span>
              <span class="workspace-project-path" title={project.path}>{project.path}</span>
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="workspace-empty">No projects yet. Add them once it is made.</p>
    {/if}
  </section>
</form>

<style>
  /* A new workspace's projects: a card is picked by a click. ATM-1144: from app.css */
  .workspace-project.pickable {
    padding: 0;
  }
  .workspace-pick {
    background: none;
    border: none;
    color: inherit;
    cursor: pointer;
    display: flex;
    flex-direction: column;
    font: inherit;
    gap: var(--space-2);
    padding: var(--space-5) var(--space-6);
    text-align: left;
    width: 100%;
  }
  .workspace-project.picked {
    background: color-mix(in srgb, var(--accent) 10%, var(--surface));
    border-color: var(--accent);
  }
  .workspace-project.picked .workspace-project-top {
    color: var(--accent);
  }
</style>
