<script lang="ts">
  // A machine on the Workspaces screen (docs/remote-projects-design.md §4, §6, ATM-1042): how it is reached, its
  // connection's state, what atm there says it is; Reconnect, Rename and Remove machine, which removes it at once (its
  // projects leave this app's workspaces, nothing on the machine changes: adding it back is one step); and the
  // workspaces that list its projects.
  import { machineName, stateWord, machineLine } from '../machine-uses';
  import { navigate } from '../navigation';
  import { dashboard } from '../state.svelte';
  import Icon from '../ui/Icon.svelte';
  import { workspaceName } from '../ui/WorkspaceMark.svelte';
  import { machineLinks } from './links.svelte';
  import { machineList } from './machine-list.svelte';

  let { machine: id }: { machine: string } = $props();

  const machine = $derived(machineList.of(id));
  const link = $derived(machineLinks.of(id));
  const connected = $derived(link?.state.kind === 'connected');
  const uses = $derived(machineList.usesOf(id));
  const nameOf = (workspace: string) => {
    const found = dashboard.workspaces.find((w) => w.id === workspace);
    return found ? workspaceName(found) : workspace;
  };

  // What atm there is, asked once it is connected
  $effect(() => {
    if (connected && !machineList.facts[id]) void machineList.ask(id);
  });

  let renaming = $state(false);
  let name = $state('');
  function rename() {
    name = machine ? machineName(machine) : '';
    renaming = true;
  }
  async function saveName() {
    if (!renaming) return;
    renaming = false;
    if (machine && name.trim() && name.trim() !== machineName(machine)) {
      await machineList.rename(id, name);
      // Its projects' marks carry the new name
      void dashboard.loader.reload();
    }
  }

  async function remove() {
    const called = machine?.name ?? id;
    const workspaces = await machineList.remove(id);
    if (!workspaces) return;
    machineList.notice = workspaces.length
      ? `${called} is removed, and its projects from ${workspaces.map(nameOf).join(', ')}. Nothing on ${called} changed.`
      : `${called} is removed. Nothing on ${called} changed.`;
    navigate(dashboard.workspacesScreen({ selected: dashboard.workspace }), { replace: true });
    await dashboard.loader.reloadWorkspaces();
    void dashboard.loader.reload();
  }
</script>

{#if machine}
  <article class="workspace-editor machine-detail" id="machine-detail" data-id={id}>
    <header class="workspace-head">
      <span class="machine-mark"><Icon name="server" size={22} /></span>
      <div class="workspace-head-text">
        {#if renaming}
          <input
            class="workspace-title-input"
            id="machine-name"
            bind:value={name}
            placeholder={machine.id}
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
          <h1 class="workspace-title"><span class="workspace-title-name">{machineName(machine)}</span></h1>
        {/if}
        <p class="workspace-sub" id="machine-state" data-state={link?.state.kind ?? 'none'}>{stateWord(link?.state)}</p>
      </div>
    </header>
    {#if machineList.problem}<p class="workspace-problem" role="alert">{machineList.problem}</p>{/if}
    {#if machineLinks.problem}<p class="workspace-problem" role="alert">{machineLinks.problem}</p>{/if}

    <section class="workspace-section" aria-label="Connection">
      <div class="workspace-section-head"><h2>Connection</h2></div>
      <p class="machine-line" id="machine-line">{machineLine(machine, machineList.facts[id] ?? null)}</p>
      {#if link?.words}<p class="workspace-sub machine-words" id="machine-words">{link.words}</p>{/if}
      <div class="workspace-actions machine-actions">
        <button
          class="workspace-button"
          id="machine-reconnect"
          title="Connect to {machineName(machine)} again now"
          onclick={() => void machineLinks.retry(id)}><Icon name="refresh-cw" size={14} /> Reconnect</button
        >
        <button class="workspace-button" id="machine-rename" onclick={rename}
          ><Icon name="pencil" size={14} /> Rename</button
        >
        <button
          class="workspace-button danger quiet"
          id="machine-remove"
          title="Removes it and its projects from this app’s workspaces at once; nothing on {machineName(
            machine,
          )} changes, and adding it back is one step"
          onclick={() => void remove()}><Icon name="trash-2" size={14} /> Remove machine</button
        >
      </div>
    </section>

    <section class="workspace-section" aria-label="In workspaces">
      <div class="workspace-section-head"><h2>In workspaces</h2></div>
      {#if uses.length}
        <ul class="workspace-projects" id="machine-uses">
          {#each uses as use (use.workspace)}
            <li class="workspace-project" data-workspace={use.workspace}>
              <div class="workspace-project-top">
                <span class="workspace-project-name">{nameOf(use.workspace)}</span>
              </div>
              <span class="workspace-project-path">{use.projects}</span>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="workspace-empty" id="machine-unused">
          No workspace lists its projects yet: Add project… in a workspace, then From another machine.
        </p>
      {/if}
    </section>
  </article>
{:else}
  <p class="workspaces-none" id="machine-none">There is no machine {id}.</p>
{/if}

<style>
  .machine-mark {
    align-items: center;
    background: var(--surface2);
    border-radius: var(--radius-md);
    color: var(--text-muted);
    display: inline-flex;
    height: 44px;
    justify-content: center;
    width: 44px;
  }
  .machine-line {
    margin: 0 0 var(--space-3);
  }
  .machine-words {
    margin: 0 0 var(--space-3);
  }
  .machine-actions {
    justify-content: flex-start;
  }
  .workspaces-none {
    color: var(--text-muted);
  }
</style>
