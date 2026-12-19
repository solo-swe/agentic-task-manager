<script lang="ts">
  // A workspace on the Workspaces screen (ATM-844, docs/workspaces-sidebar-design.md §5.1). Its head: its mark (a
  // click picks its icon and color), its name (the pen edits it in place), Make active (as the switcher; in the web
  // app, which has none, Open workspace, its page: ATM-907) and Delete…
  // (never `default`). Below, its projects as cards (each removable; a missing one marked), Add project (a project atm
  // knows, or a folder in the app) and Remove missing projects (the app's). Each change is saved as it is made. Remove
  // and Delete confirm first, saying folders and tasks stay; they close the workspace's tabs in this window.
  import { untrack } from 'svelte';
  import { inApp } from '../api/http';
  import {
    deleteWorkspace,
    editWorkspace,
    loadMembers,
    loadRemoteMembers,
    pruneWorkspace,
    removeProject,
    removeRemoteEntry,
    type WorkspaceLook,
    type WorkspaceMember,
  } from '../api/workspace-changes';
  import { remoteHome } from '../api/remote';
  import { appTabs, type AppTab } from '../app-tabs.svelte';
  import type { RemoteProject, WorkspaceEntry } from '../load';
  import { stateWord } from '../machine-uses';
  import { machineLinks } from '../machines/links.svelte';
  import { navigate } from '../navigation';
  import { dashboard } from '../state.svelte';
  import { tabActions } from '../tab-actions';
  import Icon from '../ui/Icon.svelte';
  import { workspaceName } from '../ui/WorkspaceMark.svelte';
  import {
    byMachine,
    closingTabs,
    entryAsked,
    knownElsewhere,
    remoteClosingTabs,
    type MachineEntries,
    type MachineEntry,
  } from '../workspace-screen';
  import { makeActive } from './active';
  import WorkspaceAddProject from './WorkspaceAddProject.svelte';
  import WorkspaceLookPicker from './WorkspaceLookPicker.svelte';

  let {
    workspace,
    adding = false,
    askDelete = false,
    askRemove = null,
  }: {
    workspace: WorkspaceEntry;
    adding?: boolean;
    /** Its deletion asked as it opens (`&delete`: the sidebar switcher's Delete workspace…, ATM-843) */
    askDelete?: boolean;
    /** A project's removal asked as its projects are read (`&remove=<id>`: a project's right-click, ATM-845) */
    askRemove?: string | null;
  } = $props();

  const id = untrack(() => workspace.id);
  const active = $derived(id === dashboard.workspace);
  let members = $state.raw(new Map<string, WorkspaceMember[]>());
  const own = $derived(members.get(id) ?? []);
  // Its remote projects, by machine, after its own (ATM-1053): listed here, opened from the sidebar, removed from either
  // (ATM-1107)
  let remote = $state.raw<RemoteProject[]>([]);
  const machines = $derived(byMachine(remote));
  const count = $derived(own.length + remote.length);
  /** A machine's group heading: its name, and its connection's state while it isn't connected */
  function machineHeading(group: MachineEntries): string {
    const state = machineLinks.of(group.machine)?.state;
    return state && state.kind !== 'connected'
      ? `On ${group.machineName} · ${stateWord(state)}`
      : `On ${group.machineName}`;
  }
  const missing = $derived(own.filter((m) => m.missing));
  const known = $derived(
    knownElsewhere(
      members,
      dashboard.workspaces.map((w) => w.id),
      id,
    ),
  );
  let problem = $state<string | null>(null);

  /** Every workspace's members: this one's, and those another could add from */
  async function readMembers() {
    const [all, listed] = await Promise.all([
      Promise.all(dashboard.workspaces.map(async (w) => [w.id, await loadMembers(w.id)] as const)),
      loadRemoteMembers(id),
    ]);
    members = new Map(all);
    remote = listed;
  }
  // Read as it opens, and again each time the workspaces are: a project added elsewhere (the Add machine dialog's
  // projects, another window) shows here too
  $effect(() => {
    void dashboard.workspaces;
    void untrack(readMembers);
  });

  /** A change made: its refusal shown, or the lists read again */
  async function changed(result: { ok: true } | { ok: false; message: string }) {
    problem = result.ok ? null : result.message;
    await dashboard.loader.reloadWorkspaces();
    await readMembers();
  }

  async function saveLook(look: WorkspaceLook) {
    await changed(await editWorkspace(id, look));
  }

  // The name, edited in place: Enter or leaving the box saves it, Escape leaves it as it was
  let renaming = $state(false);
  let name = $state('');
  function rename() {
    name = workspace.name ?? '';
    renaming = true;
  }
  async function saveName() {
    if (!renaming) return;
    renaming = false;
    const next = name.trim();
    if (next !== (workspace.name ?? '')) await saveLook({ name: next });
  }

  // The confirmations: a project's removal, the workspace's deletion
  let removing = $state<WorkspaceMember | null>(null);
  let deleting = $state(false);
  $effect(() => {
    if (askDelete && id !== 'default') deleting = true;
  });
  // A remote entry's removal (ATM-1107): its row's ×, or a remote project's right-click
  let removingRemote = $state<{ group: MachineEntries; entry: MachineEntry } | null>(null);
  // Asked once, when the project is among those read: one of its own, else the remote entry that lists it
  let askedRemove: string | null = null;
  $effect(() => {
    if (!askRemove || askedRemove === askRemove) return;
    const member = own.find((m) => m.id === askRemove);
    if (member) {
      askedRemove = askRemove;
      removing = member;
      return;
    }
    const home = remoteHome(askRemove);
    const entry = home ? entryAsked(machines, home) : null;
    const group = entry && machines.find((g) => g.machine === home?.machine);
    if (entry && group) {
      askedRemove = askRemove;
      removingRemote = { group, entry };
    }
  });
  type Closing = { open: AppTab[]; pinned: AppTab[] };
  const none: Closing = { open: [], pinned: [] };
  /** Its tabs in this window a removal closes (the app's): of one project, or all of its */
  const closing = (project?: string): Closing => (inApp ? closingTabs(appTabs.tabs, id, project) : none);
  /** Those a remote entry's removal closes: of the projects no other entry lists any more */
  const closingRemote = (group: MachineEntries, entry: MachineEntry): Closing =>
    inApp ? remoteClosingTabs(appTabs.tabs, id, group, entry, remoteHome) : none;
  const tabsNote = ({ open, pinned }: Closing) => {
    const parts = [
      open.length ? `${open.length} open tab${open.length === 1 ? '' : 's'}` : '',
      pinned.length ? `${pinned.length} pinned tab${pinned.length === 1 ? '' : 's'}` : '',
    ].filter(Boolean);
    const one = open.length + pinned.length === 1;
    return parts.length ? ` Its ${parts.join(' and ')} in this window close${one ? 's' : ''}.` : '';
  };
  function closeTabs({ open, pinned }: Closing) {
    const tabs = tabActions();
    for (const tab of [...open, ...pinned]) tabs.close(tab.id);
  }

  async function remove(member: WorkspaceMember) {
    removing = null;
    const result = await removeProject(id, member.id);
    if (result.ok) closeTabs(closing(member.id));
    await changed(result);
  }

  async function removeRemote(group: MachineEntries, entry: MachineEntry) {
    removingRemote = null;
    // Read before the change: once the entry is gone, its projects' homes are forgotten
    const tabs = closingRemote(group, entry);
    const result = await removeRemoteEntry(id, {
      machine: group.machine,
      workspace: entry.workspace,
      project: entry.project,
    });
    if (result.ok) closeTabs(tabs);
    await changed(result);
  }

  async function destroy() {
    deleting = false;
    const result = await deleteWorkspace(id);
    if (!result.ok) {
      problem = result.message;
      return;
    }
    closeTabs(closing());
    await dashboard.loader.reloadWorkspaces();
    // The screen stays, on the workspace shown (`default`, when it was this one)
    if (active) makeActive('default');
    else navigate(dashboard.workspacesScreen({ selected: dashboard.workspace }), { replace: true });
  }

  const plural = (n: number, what: string) => `${n} ${what}${n === 1 ? '' : 's'}`;
</script>

<article class="workspace-editor" id="workspace-editor" data-id={id}>
  <header class="workspace-head">
    <WorkspaceLookPicker {workspace} onpick={(look) => void saveLook(look)} />
    <div class="workspace-head-text">
      {#if renaming}
        <input
          class="workspace-title-input"
          id="workspace-name"
          bind:value={name}
          placeholder={id}
          maxlength="64"
          aria-label="Its name"
          {@attach (box: HTMLInputElement) => {
            box.focus();
            box.select();
          }}
          onblur={() => void saveName()}
          onkeydown={(e) => {
            if (e.key === 'Enter') void saveName();
            else if (e.key === 'Escape') {
              e.preventDefault();
              renaming = false;
            }
          }}
        />
      {:else}
        <h1 class="workspace-title">
          <span class="workspace-title-name">{workspaceName(workspace)}</span>
          <button
            class="workspace-icon-button"
            id="workspace-rename"
            title="Rename"
            aria-label="Rename {workspaceName(workspace)}"
            onclick={rename}><Icon name="pencil" size={14} /></button
          >
        </h1>
      {/if}
      <p class="workspace-sub">
        {plural(count, 'project')}{#if missing.length}, {missing.length} missing{/if}{#if active}<span
            class="workspace-active-badge">Active in this window</span
          >{/if}
      </p>
    </div>
    <div class="workspace-head-actions">
      {#if active}
        <!-- Nothing to switch to -->
      {:else if inApp}
        <button class="workspace-button" id="workspace-make-active" onclick={() => makeActive(id)}>Make active</button>
      {:else}
        <!-- The web app's way to another workspace (ATM-907, docs/ui-simplification-design.md §4): its page, where the
             chevron lists its projects -->
        <button class="workspace-button" id="workspace-open" onclick={() => dashboard.openWorkspace(id)}
          >Open workspace</button
        >
      {/if}
      {#if id !== 'default'}
        <button
          class="workspace-button danger quiet"
          id="workspace-delete"
          title="Delete this workspace; its projects stay"
          onclick={() => (deleting = true)}><Icon name="trash-2" size={14} /> Delete…</button
        >
      {/if}
    </div>
  </header>
  {#if deleting}
    {@render confirmation({
      id: 'workspace-delete-dialog-panel',
      label: `Delete ${workspaceName(workspace)}?`,
      text: `It lists ${plural(own.length, 'project')}. They stay in their folders, with their tasks, and in the other workspaces that list them.${tabsNote(closing())}`,
      action: 'Delete',
      confirmId: 'workspace-delete-confirm',
      cancel: () => (deleting = false),
      confirm: () => void destroy(),
    })}
  {/if}
  {#if problem}<p class="workspace-problem" role="alert">{problem}</p>{/if}

  <section class="workspace-section" aria-label="Projects">
    <div class="workspace-section-head">
      <h2>Projects <span class="workspace-count" id="workspace-project-count">{count}</span></h2>
      <div class="workspace-head-actions">
        {#if missing.length}
          <button
            class="workspace-button"
            id="workspace-prune"
            disabled={!inApp}
            title={inApp ? 'Remove the projects whose folder is gone' : 'In the app, or with atm workspace prune'}
            onclick={async () => await changed(await pruneWorkspace(id))}>Remove missing</button
          >
        {/if}
        <WorkspaceAddProject workspace={id} {known} opened={adding} onchanged={changed} />
      </div>
    </div>
    {#if own.length}
      <ul class="workspace-projects" id="workspace-projects">
        {#each own as member (member.id)}
          <li class="workspace-project" class:missing={member.missing} data-id={member.id}>
            <div class="workspace-project-top">
              <Icon name="folder" size={16} />
              <span class="workspace-project-name">{member.name}</span>
              {#if member.missing}<span class="workspace-missing">missing</span>{/if}
              <button
                class="workspace-remove"
                aria-label="Remove {member.name} from {workspaceName(workspace)}"
                title="Remove it from this workspace"
                onclick={() => {
                  removingRemote = null;
                  removing = member;
                }}><Icon name="x" size={14} /></button
              >
            </div>
            <span class="workspace-project-path" title={member.path}>{member.path}</span>
            {#if removing?.id === member.id}
              {@render confirmation({
                id: 'workspace-remove-panel',
                label: `Remove ${member.name}?`,
                text: `${member.name} leaves ${workspaceName(workspace)} only. Its folder and its tasks stay, and so do the other workspaces that list it.${tabsNote(closing(member.id))}`,
                action: 'Remove',
                confirmId: 'workspace-remove-confirm',
                cancel: () => (removing = null),
                confirm: () => void remove(member),
              })}
            {/if}
          </li>
        {/each}
      </ul>
    {:else if !remote.length}
      <p class="workspace-empty">No projects yet. Add one atm knows, or a folder.</p>
    {/if}
    {#each machines as group (group.machine)}
      <section class="workspace-machine-group" data-machine={group.machine} aria-label={machineHeading(group)}>
        <h3 class="workspace-machine-heading">{machineHeading(group)}</h3>
        <ul class="workspace-projects">
          {#each group.entries as entry (entry.key)}
            <li class="workspace-project remote" data-entry={entry.key}>
              <div class="workspace-project-top">
                <Icon name={entry.all ? 'layers' : 'server'} size={16} />
                <span class="workspace-project-name">{entry.label}</span>
                <button
                  class="workspace-remove"
                  aria-label="Remove {entry.label} on {group.machineName} from {workspaceName(workspace)}"
                  title="Remove it from this workspace"
                  onclick={() => {
                    removing = null;
                    removingRemote = { group, entry };
                  }}><Icon name="x" size={14} /></button
                >
              </div>
              {#if removingRemote?.group.machine === group.machine && removingRemote.entry.key === entry.key}
                {@render confirmation({
                  id: 'workspace-remove-panel',
                  label: `Remove ${entry.label} on ${group.machineName}?`,
                  text: `${entry.all ? 'They leave' : 'It leaves'} ${workspaceName(workspace)} only. Nothing on ${group.machineName} changes, and the machine stays in your machines.${tabsNote(closingRemote(group, entry))}`,
                  action: 'Remove',
                  confirmId: 'workspace-remove-confirm',
                  cancel: () => (removingRemote = null),
                  confirm: () => void removeRemote(group, entry),
                })}
              {/if}
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  </section>
</article>

{#snippet confirmation(ask: {
  id: string;
  label: string;
  text: string;
  action: string;
  confirmId: string;
  cancel: () => void;
  confirm: () => void;
})}
  <!-- Asked in place, where the change is made, not over the page: Cancel has the focus, Escape is Cancel -->
  {@const escape = (e: KeyboardEvent) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      ask.cancel();
    }
  }}
  <div class="workspace-confirm" id={ask.id} role="group" aria-label={ask.label}>
    <p><strong>{ask.label}</strong> {ask.text}</p>
    <div class="workspace-actions">
      <button
        class="workspace-button"
        {@attach (b: HTMLButtonElement) => b.focus()}
        onkeydown={escape}
        onclick={ask.cancel}>Cancel</button
      >
      <button class="workspace-button danger" id={ask.confirmId} onkeydown={escape} onclick={ask.confirm}
        >{ask.action}</button
      >
    </div>
  </div>
{/snippet}

<style>
  /* ATM-1144: from app.css; what the Workspaces screens share (the head, the project cards, the buttons) stays there.
     The pen: faint until the title is pointed at */
  .workspace-icon-button {
    background: none;
    border: none;
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    cursor: pointer;
    display: inline-flex;
    opacity: 0.5;
    padding: var(--space-2);
  }
  .workspace-title:hover .workspace-icon-button,
  .workspace-icon-button:focus-visible {
    opacity: 1;
  }
  .workspace-icon-button:hover {
    background: var(--surface2);
    color: var(--text);
  }
  .workspace-active-badge {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    border-radius: var(--radius-pill);
    color: var(--accent);
    font-size: var(--text-xs);
    font-weight: 600;
    padding: 0 var(--space-4);
  }
  .workspace-missing {
    color: var(--orange);
    font-size: var(--text-xs);
  }
  /* Remove: shown on hover or focus, as the design has it */
  .workspace-remove {
    background: none;
    border: none;
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    cursor: pointer;
    display: inline-flex;
    opacity: 0;
    padding: var(--space-1);
  }
  .workspace-project:hover .workspace-remove,
  .workspace-remove:focus-visible {
    opacity: 1;
  }
  .workspace-remove:hover {
    color: var(--red);
  }
  /* A machine's projects in the workspace, after its own (ATM-1053) */
  .workspace-machine-group {
    margin-top: var(--space-7);
  }
  .workspace-machine-heading {
    color: var(--text-muted);
    font-size: var(--text-sm);
    font-weight: 600;
    margin: 0 0 var(--space-4);
  }
  /* Remove and Delete asked in place (ATM-844): under the project's card, under the workspace's head */
  .workspace-confirm {
    background: var(--surface2);
    border: 1px solid var(--red);
    border-radius: var(--radius-md);
    font-size: var(--text-sm);
    margin-top: var(--space-3);
    padding: var(--space-4) var(--space-5);
  }
  .workspace-confirm p {
    margin: 0;
  }
  .workspace-confirm .workspace-actions {
    margin-top: var(--space-3);
  }
</style>
