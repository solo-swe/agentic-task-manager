<script lang="ts">
  // A new workspace (ATM-844, docs/workspaces-sidebar-design.md §5.1.1): unsaved until Create. The name is required and
  // unique; the icon is its initial until an emoji is given, the color the first no workspace has; projects atm knows
  // are optional. Create makes it, adds the projects picked, and makes it this window's; Cancel, or leaving the
  // screen, drops it.
  import { onMount } from 'svelte';
  import { addKnownProject, createWorkspace, loadMembers, type WorkspaceMember } from '../api/workspace-changes';
  import { workspacesPage } from '../address';
  import { navigate } from '../navigation';
  import { WORKSPACE_COLORS } from '../project-colors';
  import { focusOnShow } from '../reviews/focus';
  import { dashboard } from '../state.svelte';
  import WorkspaceMark from '../ui/WorkspaceMark.svelte';
  import { draftProblem, firstUnusedColor, knownElsewhere, workspaceId } from '../workspace-screen';
  import { makeActive } from './active';

  let name = $state('');
  let icon = $state('');
  /** The color picked; until then the first unused, as the workspaces are read */
  let picked_color = $state<string | null>(null);
  const color = $derived(picked_color ?? firstUnusedColor(dashboard.workspaces));
  let picked = $state<string[]>([]);
  let busy = $state(false);
  let refused = $state<string | null>(null);
  /** Shown once the user has typed: an empty box isn't a mistake yet */
  let touched = $state(false);

  const problem = $derived(draftProblem(name, dashboard.workspaces));
  const id = $derived(workspaceId(name.trim()));

  // The projects atm knows, from every workspace's members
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

  async function create() {
    touched = true;
    if (problem || busy) return;
    busy = true;
    const look = { name: name.trim(), color, ...(icon.trim() ? { icon: icon.trim() } : {}) };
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
    await dashboard.reloadWorkspaces();
    busy = false;
    refused = failed.length ? failed.join(' ') : null;
    makeActive(id);
  }
</script>

<form
  class="workspace-draft"
  id="workspace-draft"
  aria-label="New workspace"
  onsubmit={(e) => {
    e.preventDefault();
    void create();
  }}
>
  <h1 class="workspace-title">
    <WorkspaceMark workspace={{ id: id || '?', projects: 0, name: name.trim() || undefined, icon, color }} size={28} />
    New workspace
  </h1>
  <section class="workspace-section" aria-label="Look">
    <h2>Look</h2>
    <div class="workspace-look">
      <label>
        <span>Name</span>
        <input
          id="workspace-draft-name"
          bind:value={name}
          oninput={() => (touched = true)}
          placeholder="Name"
          required
          maxlength="64"
          {@attach focusOnShow}
        />
      </label>
      <label>
        <span>Icon</span>
        <input id="workspace-draft-icon" bind:value={icon} placeholder="An emoji" maxlength="16" />
      </label>
      <label>
        <span>Color</span>
        <select
          id="workspace-draft-color"
          value={color}
          onchange={(e) => (picked_color = (e.currentTarget as HTMLSelectElement).value)}
        >
          {#each WORKSPACE_COLORS as c (c)}<option value={c}>{c[0].toUpperCase() + c.slice(1)}</option>{/each}
        </select>
      </label>
    </div>
    {#if touched && problem}<p class="workspace-problem" id="workspace-draft-problem" role="alert">{problem}</p>{/if}
  </section>
  <section class="workspace-section" aria-label="Projects">
    <h2>Projects <span class="workspace-count">{picked.length}</span></h2>
    {#if known.length}
      <ul class="workspace-pick">
        {#each known as project (project.path)}
          <li>
            <label>
              <input type="checkbox" value={project.path} bind:group={picked} />
              <span class="workspace-project-name">{project.name}</span>
              <span class="workspace-project-path">{project.path}</span>
            </label>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="workspace-muted">No projects yet. Add them now or later.</p>
    {/if}
  </section>
  {#if refused}<p class="workspace-problem" role="alert">{refused}</p>{/if}
  <div class="workspace-actions">
    <button
      type="button"
      class="workspace-button"
      id="workspace-draft-cancel"
      onclick={() => navigate(workspacesPage({ selected: dashboard.workspace }), { replace: true })}>Cancel</button
    >
    <button type="submit" class="workspace-button primary" id="workspace-draft-create" disabled={!!problem || busy}
      >Create</button
    >
  </div>
</form>
