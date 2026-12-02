<script lang="ts">
  // A workspace on the Workspaces screen (ATM-844, docs/workspaces-sidebar-design.md §5.1): Make active (as the
  // switcher), its look (name, icon, color: each saved as it changes), its projects (each removable; a missing one
  // marked), Add project… (a project atm knows, from another workspace), Remove missing projects (the app's), and
  // Delete workspace… (never `default`). Remove and Delete confirm first, saying folders and tasks stay; they close the
  // workspace's tabs in this window, the pinned ones too once the user has agreed.
  import { onMount, untrack } from 'svelte';
  import { inApp } from '../api/http';
  import {
    addKnownProject,
    deleteWorkspace,
    editWorkspace,
    loadMembers,
    pruneWorkspace,
    removeProject,
    type WorkspaceLook,
    type WorkspaceMember,
  } from '../api/workspace-changes';
  import { workspacesPage } from '../address';
  import { appTabs } from '../app-tabs.svelte';
  import type { WorkspaceEntry } from '../load';
  import { navigate } from '../navigation';
  import { WORKSPACE_COLORS } from '../project-colors';
  import { dashboard } from '../state.svelte';
  import { tabActions } from '../tab-actions';
  import Dialog from '../ui/Dialog.svelte';
  import Icon from '../ui/Icon.svelte';
  import WorkspaceMark, { workspaceName } from '../ui/WorkspaceMark.svelte';
  import { closingTabs, knownElsewhere } from '../workspace-screen';
  import { makeActive } from './active';

  let { workspace, adding = false }: { workspace: WorkspaceEntry; adding?: boolean } = $props();

  const id = untrack(() => workspace.id);
  const active = $derived(id === dashboard.workspace);
  let members = $state.raw(new Map<string, WorkspaceMember[]>());
  const own = $derived(members.get(id) ?? []);
  const missing = $derived(own.filter((m) => m.missing));
  const known = $derived(
    knownElsewhere(
      members,
      dashboard.workspaces.map((w) => w.id),
      id,
    ),
  );
  let problem = $state<string | null>(null);
  let addOpen = $state(untrack(() => adding));

  /** Every workspace's members: this one's, and those another could add from */
  async function readMembers() {
    const all = await Promise.all(dashboard.workspaces.map(async (w) => [w.id, await loadMembers(w.id)] as const));
    members = new Map(all);
  }
  onMount(() => void readMembers());

  /** A change made: its refusal shown, or the lists read again */
  async function changed(result: { ok: true } | { ok: false; message: string }) {
    problem = result.ok ? null : result.message;
    await dashboard.reloadWorkspaces();
    await readMembers();
  }

  // The look: each field saved as it changes (the name on leaving the box, or Enter)
  let name = $state(untrack(() => workspace.name ?? ''));
  let icon = $state(untrack(() => workspace.icon ?? ''));
  let color = $state(untrack(() => workspace.color ?? ''));
  async function saveLook(look: WorkspaceLook) {
    await changed(await editWorkspace(id, look));
  }

  // The confirmations: a project's removal, the workspace's deletion
  let removing = $state<WorkspaceMember | null>(null);
  let deleting = $state(false);
  /** Its tabs in this window a removal closes (the app's) */
  const closing = (project?: string) => (inApp ? closingTabs(appTabs.tabs, id, project) : { open: [], pinned: [] });
  const tabsNote = (project?: string) => {
    const { open, pinned } = closing(project);
    const parts = [
      open.length ? `${open.length} open tab${open.length === 1 ? '' : 's'}` : '',
      pinned.length ? `${pinned.length} pinned tab${pinned.length === 1 ? '' : 's'}` : '',
    ].filter(Boolean);
    return parts.length ? ` Its ${parts.join(' and ')} in this window close.` : '';
  };
  function closeTabs(project?: string) {
    const { open, pinned } = closing(project);
    const tabs = tabActions();
    for (const tab of [...open, ...pinned]) tabs.close(tab.id);
  }

  async function remove(member: WorkspaceMember) {
    removing = null;
    const result = await removeProject(id, member.id);
    if (result.ok) closeTabs(member.id);
    await changed(result);
  }

  async function destroy() {
    deleting = false;
    const result = await deleteWorkspace(id);
    if (!result.ok) {
      problem = result.message;
      return;
    }
    closeTabs();
    await dashboard.reloadWorkspaces();
    // The screen stays, on the workspace shown (another, when it was this one)
    const next = active ? 'default' : dashboard.workspace;
    if (active) makeActive(next);
    else navigate(workspacesPage({ selected: next }), { replace: true });
  }
</script>

<article class="workspace-editor" id="workspace-editor" data-id={id}>
  <header class="workspace-header">
    <h1 class="workspace-title"><WorkspaceMark {workspace} size={28} /> {workspaceName(workspace)}</h1>
    <button
      class="workspace-button"
      id="workspace-make-active"
      disabled={active}
      title={active ? 'This window shows it' : 'Show it in this window'}
      onclick={() => makeActive(id)}>{active ? 'Active' : 'Make active'}</button
    >
  </header>
  {#if problem}<p class="workspace-problem" role="alert">{problem}</p>{/if}

  <section class="workspace-section" aria-label="Look">
    <h2>Look</h2>
    <div class="workspace-look">
      <label>
        <span>Name</span>
        <input
          id="workspace-name"
          bind:value={name}
          placeholder={id}
          maxlength="64"
          onchange={() => void saveLook({ name: name.trim() })}
        />
      </label>
      <label>
        <span>Icon</span>
        <input
          id="workspace-icon"
          bind:value={icon}
          placeholder="An emoji"
          maxlength="16"
          onchange={() => void saveLook({ icon: icon.trim() })}
        />
      </label>
      <label>
        <span>Color</span>
        <select id="workspace-color" bind:value={color} onchange={() => void saveLook({ color })}>
          <option value="">None</option>
          {#each WORKSPACE_COLORS as c (c)}<option value={c}>{c[0].toUpperCase() + c.slice(1)}</option>{/each}
        </select>
      </label>
    </div>
  </section>

  <section class="workspace-section" aria-label="Projects">
    <h2>Projects <span class="workspace-count" id="workspace-project-count">{own.length}</span></h2>
    {#if own.length}
      <ul class="workspace-projects" id="workspace-projects">
        {#each own as member (member.id)}
          <li class:missing={member.missing} data-id={member.id}>
            <span class="workspace-project-name">{member.name}</span>
            <span class="workspace-project-path">{member.path}</span>
            {#if member.missing}<span class="workspace-missing">missing</span>{/if}
            <button
              class="workspace-remove"
              aria-label="Remove {member.name} from {workspaceName(workspace)}"
              title="Remove it from this workspace"
              onclick={() => (removing = member)}><Icon name="x" size={13} /></button
            >
          </li>
        {/each}
      </ul>
    {:else}
      <p class="workspace-muted">No projects yet.</p>
    {/if}
    <div class="workspace-actions start">
      <button
        class="workspace-button primary"
        id="workspace-add"
        aria-expanded={addOpen}
        onclick={() => (addOpen = !addOpen)}><Icon name="plus" size={14} /> Add project…</button
      >
      {#if missing.length}
        <button
          class="workspace-button"
          id="workspace-prune"
          disabled={!inApp}
          title={inApp ? 'Remove the projects whose folder is gone' : 'In the app, or with atm workspace prune'}
          onclick={async () => await changed(await pruneWorkspace(id))}>Remove missing projects</button
        >
      {/if}
    </div>
    {#if addOpen}
      <div class="workspace-add-panel" id="workspace-add-panel" role="group" aria-label="Add a project">
        <h3>A project atm knows</h3>
        {#if known.length}
          <ul class="workspace-known">
            {#each known as project (project.path)}
              <li>
                <button
                  class="workspace-known-project"
                  data-id={project.id}
                  onclick={async () => await changed(await addKnownProject(id, project.workspace, project.id))}
                >
                  <span class="workspace-project-name">{project.name}</span>
                  <span class="workspace-project-path">{project.path}</span>
                </button>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="workspace-muted">Every project atm knows is here already.</p>
        {/if}
      </div>
    {/if}
  </section>

  {#if id !== 'default'}
    <section class="workspace-section danger" aria-label="Delete">
      <button class="workspace-button danger" id="workspace-delete" onclick={() => (deleting = true)}
        >Delete workspace…</button
      >
    </section>
  {/if}
</article>

<Dialog
  id="workspace-remove"
  title="Remove {removing?.name ?? ''}?"
  open={!!removing}
  onclose={() => (removing = null)}
>
  {#if removing}
    {@const member = removing}
    <p>
      {member.name} leaves {workspaceName(workspace)} only. Its folder and its tasks stay, and so do the other workspaces
      that list it.{tabsNote(member.id)}
    </p>
    <div class="workspace-actions">
      <button class="workspace-button" onclick={() => (removing = null)}>Cancel</button>
      <button class="workspace-button danger" id="workspace-remove-confirm" onclick={() => void remove(member)}
        >Remove</button
      >
    </div>
  {/if}
</Dialog>

<Dialog
  id="workspace-delete"
  title="Delete {workspaceName(workspace)}?"
  open={deleting}
  onclose={() => (deleting = false)}
>
  <p>
    It lists {own.length} project{own.length === 1 ? '' : 's'}. They stay in their folders, with their tasks, and in the
    other workspaces that list them.{tabsNote()}
  </p>
  <div class="workspace-actions">
    <button class="workspace-button" onclick={() => (deleting = false)}>Cancel</button>
    <button class="workspace-button danger" id="workspace-delete-confirm" onclick={() => void destroy()}>Delete</button>
  </div>
</Dialog>
