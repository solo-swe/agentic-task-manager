<script lang="ts">
  // Add project… on the Workspaces screen (ATM-844, docs/workspaces-sidebar-design.md §5.1): one menu with two ways in.
  // A project atm knows (another workspace lists it), in the app and the browser; a folder, in the app only, picked in
  // the system's folder dialog or by its path: a folder with no project yet is set up only after a confirmation naming
  // it. In the app, a third: another machine's projects (ATM-1038), a new machine's through the Add machine dialog, or
  // those of a machine added before, chosen in the same dialog.
  import { Popover } from 'bits-ui';
  import { untrack } from 'svelte';
  import { inApp } from '../api/http';
  import type { Machine } from '$generated/api';
  import { listMachines } from '../api/machines';
  import { machineName } from '../machine-uses';
  import { addFolder, addKnownProject, chooseFolder, setUpFolder } from '../api/workspace-changes';
  import { openAddMachine } from '../machines/target.svelte';
  import Icon from '../ui/Icon.svelte';
  import type { KnownProject } from '../workspace-screen';

  let {
    workspace,
    known,
    opened = false,
    onchanged,
  }: {
    /** The workspace's ID */
    workspace: string;
    /** The projects atm knows that it doesn't list */
    known: readonly KnownProject[];
    /** Open as the screen shows (its address's `&add`) */
    opened?: boolean;
    /** A change made, or refused */
    onchanged: (result: { ok: true } | { ok: false; message: string }) => Promise<void>;
  } = $props();

  let open = $state(untrack(() => opened));
  let path = $state('');
  /** The folder with no project yet, waiting for the user's word to set one up */
  let setUp = $state<string | null>(null);
  let problem = $state<string | null>(null);
  let busy = $state(false);

  async function addKnown(project: KnownProject) {
    await onchanged(await addKnownProject(workspace, project.workspace, project.id));
  }

  /** A folder picked in the system's dialog, added as a typed one is */
  async function choose() {
    if (busy) return;
    busy = true;
    const picked = await chooseFolder();
    busy = false;
    if (!picked.ok) {
      problem = picked.message;
      return;
    }
    if (picked.path === null) return;
    path = picked.path;
    await addPath();
  }

  async function addPath() {
    const folder = path.trim();
    if (!folder || busy) return;
    busy = true;
    const added = await addFolder(workspace, folder);
    busy = false;
    if (!added.ok) {
      problem = added.message;
      return;
    }
    problem = null;
    if (added.setUp) {
      setUp = added.folder;
      return;
    }
    path = '';
    await onchanged({ ok: true });
  }

  // The machines added before, read each time it opens, in the app (ATM-1038)
  let machines = $state.raw<Machine[]>([]);
  $effect(() => {
    if (open && inApp) void listMachines().then((found) => (machines = found));
  });

  /** The Add machine dialog for this workspace: a new machine (null), or the projects of one added before */
  function fromMachine(machine: Machine | null) {
    open = false;
    openAddMachine({ workspace, machine: machine && { id: machine.id, name: machineName(machine) } });
  }

  async function confirmSetUp(folder: string) {
    busy = true;
    const made = await setUpFolder(workspace, folder);
    busy = false;
    setUp = null;
    if (made.ok) path = '';
    else problem = made.message;
    await onchanged(made);
  }
</script>

<Popover.Root
  bind:open
  onOpenChange={(next) => {
    if (!next) setUp = problem = null;
  }}
>
  <Popover.Trigger>
    {#snippet child({ props })}
      <button {...props} class="workspace-button primary" id="workspace-add"
        ><Icon name="plus" size={14} /> Add project</button
      >
    {/snippet}
  </Popover.Trigger>
  <Popover.Portal>
    <Popover.Content role="dialog" aria-label="Add a project" side="bottom" align="end" sideOffset={6}>
      {#snippet child({ props, wrapperProps })}
        <div {...wrapperProps}>
          <div {...props} class="menu workspace-add-menu" id="workspace-add-panel">
            <span class="menu-label">A project atm knows</span>
            {#if known.length}
              <ul class="workspace-known">
                {#each known as project (project.path)}
                  <li>
                    <button class="workspace-known-project" data-id={project.id} onclick={() => void addKnown(project)}>
                      <span class="workspace-project-name">{project.name}</span>
                      <span class="workspace-project-path">{project.path}</span>
                    </button>
                  </li>
                {/each}
              </ul>
            {:else}
              <p class="menu-note" id="workspace-known-none">Every project atm knows is in this workspace.</p>
            {/if}
            <span class="menu-label">A folder</span>
            {#if !inApp}
              <p class="menu-note" id="workspace-folder-app">A folder is added in the atm app.</p>
            {:else if setUp}
              {@const folder = setUp}
              <div class="workspace-set-up" id="workspace-set-up" role="group" aria-label="Set up a project">
                <p>
                  {folder} has no atm project yet. Set one up there? atm adds its
                  <code>.agentic-task-manager</code> folder; nothing else in the folder changes.
                </p>
                <div class="workspace-actions">
                  <button class="workspace-button" onclick={() => (setUp = null)}>Cancel</button>
                  <button
                    class="workspace-button primary"
                    id="workspace-set-up-confirm"
                    disabled={busy}
                    onclick={() => void confirmSetUp(folder)}>Set up</button
                  >
                </div>
              </div>
            {:else}
              <button
                class="workspace-button"
                id="workspace-folder-choose"
                disabled={busy}
                onclick={() => void choose()}><Icon name="folder" size={14} /> Choose a folder…</button
              >
              <form
                class="workspace-folder"
                onsubmit={(e) => {
                  e.preventDefault();
                  void addPath();
                }}
              >
                <input
                  id="workspace-folder-path"
                  bind:value={path}
                  placeholder="Or its path: /path/to/the/folder"
                  aria-label="The folder’s path"
                  spellcheck="false"
                  autocomplete="off"
                />
                <button type="submit" class="workspace-button" id="workspace-folder-add" disabled={!path.trim() || busy}
                  >Add</button
                >
              </form>
            {/if}
            {#if inApp}
              <span class="menu-label">Another machine</span>
              <button class="workspace-button" id="workspace-from-machine" onclick={() => fromMachine(null)}
                ><Icon name="server" size={14} /> From another machine…</button
              >
              {#if machines.length}
                <ul class="workspace-known" id="workspace-machines">
                  {#each machines as machine (machine.id)}
                    <li>
                      <button
                        class="workspace-known-project"
                        data-machine={machine.id}
                        onclick={() => fromMachine(machine)}
                      >
                        <span class="workspace-project-name">{machineName(machine)}</span>
                        <span class="workspace-project-path">{machine.host}</span>
                      </button>
                    </li>
                  {/each}
                </ul>
              {/if}
            {/if}
            {#if problem}<p class="workspace-problem" role="alert">{problem}</p>{/if}
          </div>
        </div>
      {/snippet}
    </Popover.Content>
  </Popover.Portal>
</Popover.Root>

<style>
  /* Placed by Bits UI's wrapper under its button */
  .workspace-add-menu {
    position: static;
    width: 420px;
    max-height: 70vh;
    overflow-y: auto;
  }
  .workspace-known {
    display: flex;
    flex-direction: column;
    font-size: var(--text-sm);
    gap: var(--space-1);
    list-style: none;
    margin: 0;
    padding: 0;
  }
  #workspace-folder-choose {
    align-self: flex-start;
  }
  .workspace-folder {
    display: flex;
    gap: var(--space-3);
    margin-top: var(--space-3);
  }
  .workspace-folder input {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    color: var(--text);
    flex: 1;
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    min-width: 0;
    padding: var(--space-3) var(--space-4);
  }
  .workspace-folder input:focus {
    border-color: var(--accent);
    outline: none;
  }
  .workspace-set-up p {
    font-size: var(--text-sm);
    margin: 0;
    overflow-wrap: anywhere;
  }
  /* A project atm knows, a row of the list. ATM-1144: from app.css */
  .workspace-known-project {
    align-items: center;
    background: none;
    border: none;
    border-radius: var(--radius-md);
    color: var(--text);
    cursor: pointer;
    display: flex;
    font: inherit;
    gap: var(--space-4);
    padding: var(--space-3) var(--space-4);
    text-align: left;
    width: 100%;
  }
  .workspace-known-project:hover {
    background: var(--surface2);
  }
  .workspace-known-project .workspace-project-path {
    flex: 1;
  }
</style>
