<script lang="ts">
  // The Add machine dialog (docs/remote-projects-design.md §3.2, §3.3, ATM-1037), the app's only: the host, a user
  // and a port, with the hosts of ~/.ssh/config suggested under the host field when they come quickly; then the first
  // connection's steps in place, one at a time, as the app tells them (corridor installing its bridge, with its
  // progress; a Tailscale approval in the browser; a new host key's fingerprint to confirm), and each failure with what
  // to do. Nothing is kept until atm answers on the machine; once it has, its name can be changed. Closing the dialog
  // only stops listening: a connection already started goes on in the app. Opened for a workspace here (ATM-1038:
  // Add project's From another machine…), the machine's projects are chosen for it next; for a machine added before,
  // the dialog starts there.
  import type { ConnectionNotice, Machine, MachineSuggestion } from '$generated/api';
  import { addMachine, machineSuggestions, renameMachine } from '../api/machines';
  import type { MachineForm } from '../api/machines';
  import { machineName } from '../machine-uses';
  import { openUrl } from '../api/shell';
  import {
    connectingView,
    formOf,
    MACHINES_HELP_TOPIC,
    matchingSuggestions,
    shortName,
    sourceLabel,
  } from '../add-machine';
  import { dashboard } from '../state.svelte';
  import Dialog from '../ui/Dialog.svelte';
  import { workspaceName } from '../ui/WorkspaceMark.svelte';
  import MachineProjects from './MachineProjects.svelte';
  import { machineList } from './machine-list.svelte';
  import { machineDialog, type ChosenMachine } from './target.svelte';

  const open = $derived(dashboard.dialog === 'add-machine');

  type View =
    | { step: 'form' }
    | { step: 'connecting' }
    | { step: 'host_key'; fingerprint: string }
    | { step: 'failure'; title: string; message: string }
    | { step: 'added'; machine: Machine; version: string }
    | { step: 'projects'; machine: ChosenMachine; workspace: string };

  /** The workspace here projects are added to, by its name */
  const nameOf = (id: string) => {
    const known = dashboard.workspaces.find((w) => w.id === id);
    return known ? workspaceName(known) : id;
  };

  let fields = $state({ host: '', user: '', port: '' });
  let problem = $state<string | null>(null);
  let view = $state.raw<View>({ step: 'form' });
  let notice = $state.raw<ConnectionNotice | null>(null);
  let suggestions = $state.raw<MachineSuggestion[]>([]);
  let hostFocused = $state(false);
  let name = $state('');
  let renameProblem = $state<string | null>(null);
  /** The attempt the dialog listens to: closing it, or starting over, leaves an earlier one's answer unread */
  let attempt = 0;
  /** The form of the attempt, kept to trust its host key */
  let form: MachineForm | null = null;

  const called = $derived(shortName(fields.host.trim()) || 'the machine');
  const shown = $derived(hostFocused ? matchingSuggestions(suggestions, fields.host) : []);
  const progress = $derived(notice ? connectingView(notice.state, called) : { step: 'connecting' as const });

  // Opening it asks for the suggestions, once; a fresh form each time
  $effect(() => {
    if (!open) return;
    attempt += 1;
    fields = { host: '', user: '', port: '' };
    problem = null;
    view = { step: 'form' };
    notice = null;
    suggestions = [];
    const { workspace, machine } = machineDialog;
    if (workspace && machine) {
      view = { step: 'projects', machine, workspace };
      return;
    }
    void machineSuggestions().then((found) => (suggestions = found));
  });

  function close() {
    attempt += 1;
    dashboard.closeDialog();
  }

  /** Help's topic on machines (docs/help.md, *Projects on another machine*), the dialog closed to show it */
  function openSetupHelp() {
    close();
    dashboard.openHelp(MACHINES_HELP_TOPIC);
  }

  async function connect(fingerprint: string | null) {
    if (!fingerprint) {
      const made = formOf(fields);
      if (!made.ok) {
        problem = made.message;
        return;
      }
      form = made.form;
    }
    if (!form) return;
    problem = null;
    notice = null;
    view = { step: 'connecting' };
    const mine = ++attempt;
    const result = await addMachine(form, fingerprint, (told) => {
      if (mine === attempt) notice = told;
    });
    if (mine !== attempt) return;
    if (!result.ok) {
      // What the callback told meanwhile (TypeScript can't see it set `notice`)
      const last = notice as ConnectionNotice | null;
      const failure = last ? connectingView(last.state, called) : null;
      view = {
        step: 'failure',
        title: failure?.step === 'failure' ? failure.title : `Couldn’t add ${called}`,
        message: result.message,
      };
    } else if (result.outcome === 'host_key_unknown') {
      view = { step: 'host_key', fingerprint: result.fingerprint };
    } else {
      name = machineName(result.machine);
      renameProblem = null;
      view = { step: 'added', machine: result.machine, version: result.version };
    }
  }

  async function done(machine: Machine) {
    const wanted = name.trim();
    if (wanted && wanted !== machineName(machine)) {
      const renamed = await renameMachine(machine.id, wanted);
      if (!renamed.ok) {
        renameProblem = renamed.message;
        return;
      }
    }
    // The Workspaces screen's machines list it now (ATM-1042)
    void machineList.load();
    const workspace = machineDialog.workspace;
    if (workspace)
      view = { step: 'projects', machine: { id: machine.id, name: wanted || machineName(machine) }, workspace };
    else close();
  }

  async function projectsAdded() {
    await dashboard.loader.reloadWorkspaces();
    close();
  }

  const title = $derived.by(() => {
    if (view.step === 'projects') return `Add projects from ${view.machine.name} to ${nameOf(view.workspace)}`;
    return view.step === 'form' ? 'Add a machine' : `Add a machine: ${called}`;
  });

  function pick(suggestion: MachineSuggestion) {
    fields.host = suggestion.host;
    hostFocused = false;
  }
</script>

<Dialog id="add-machine" {title} {open} onclose={close}>
  {#if view.step === 'form'}
    <form
      class="add-machine-form"
      id="add-machine-form"
      onsubmit={(e) => {
        e.preventDefault();
        void connect(null);
      }}
    >
      <div class="add-machine-host">
        <input
          id="add-machine-host"
          bind:value={fields.host}
          placeholder="Host: a name, an address or a ~/.ssh/config alias"
          aria-label="Host"
          autocomplete="off"
          spellcheck="false"
          onfocus={() => (hostFocused = true)}
          onblur={() => setTimeout(() => (hostFocused = false), 150)}
        />
        {#if shown.length}
          <ul class="add-machine-suggestions" id="add-machine-suggestions" aria-label="Suggestions">
            {#each shown as suggestion (suggestion.host)}
              <li>
                <button
                  type="button"
                  data-host={suggestion.host}
                  onmousedown={(e) => e.preventDefault()}
                  onclick={() => pick(suggestion)}
                >
                  <span class="add-machine-suggestion-host">{suggestion.host}</span>
                  <span class="add-machine-suggestion-source">{sourceLabel(suggestion)}</span>
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      </div>
      <div class="add-machine-row">
        <input
          id="add-machine-user"
          bind:value={fields.user}
          placeholder="User (optional)"
          aria-label="User"
          autocomplete="off"
          spellcheck="false"
        />
        <input
          id="add-machine-port"
          bind:value={fields.port}
          placeholder="Port (optional)"
          aria-label="Port"
          inputmode="numeric"
          autocomplete="off"
        />
      </div>
      {#if problem}<p class="add-machine-problem" id="add-machine-problem" role="alert">{problem}</p>{/if}
      <p class="add-machine-note">
        atm uses your ssh setup: keys, the agent, ~/.ssh/config. Passwords aren’t supported yet. The machine needs atm
        running there: <code>atm service start</code>.
      </p>
      <div class="add-machine-actions">
        <button type="button" class="workspace-button" onclick={close}>Cancel</button>
        <button type="submit" class="workspace-button primary" id="add-machine-connect">Connect</button>
      </div>
    </form>
  {:else if view.step === 'connecting'}
    <section class="add-machine-step" id="add-machine-connecting" aria-live="polite">
      {#if progress.step === 'installing'}
        <h4>Installing corridor on {called}</h4>
        <progress
          id="add-machine-progress"
          value={progress.total > 0 ? progress.sent : undefined}
          max={progress.total > 0 ? progress.total : undefined}
          aria-label={progress.label}
        ></progress>
        <p>{progress.label}</p>
        <p class="add-machine-note">
          Once per corridor version. It runs only while the app is connected, and reaches atm there.
        </p>
      {:else if progress.step === 'approval'}
        <h4>Approve in your browser (Tailscale)</h4>
        <p>Your tailnet asks you to approve this connection. The dialog goes on by itself once you have.</p>
        <div class="add-machine-actions">
          <button type="button" class="workspace-button" onclick={close}>Cancel</button>
          <button
            type="button"
            class="workspace-button primary"
            id="add-machine-approve"
            onclick={() => void openUrl(progress.url)}>Open approval page</button
          >
        </div>
      {:else if progress.step === 'failure'}
        <h4>{progress.title}</h4>
        <p>{notice?.words}</p>
      {:else}
        <h4>Connecting to {called}…</h4>
        {#if notice?.words}<p>{notice.words}</p>{/if}
      {/if}
    </section>
  {:else if view.step === 'host_key'}
    <section class="add-machine-step" id="add-machine-host-key">
      <h4>A new host key</h4>
      <p>{called}’s key isn’t known yet. Check it matches the machine’s before trusting it:</p>
      <p class="add-machine-fingerprint" id="add-machine-fingerprint">{view.fingerprint}</p>
      <p class="add-machine-note">On the machine, <code>ssh-keygen -lf</code> on its host key shows its fingerprint.</p>
      <div class="add-machine-actions">
        <button type="button" class="workspace-button" onclick={close}>Cancel</button>
        <button
          type="button"
          class="workspace-button primary"
          id="add-machine-trust"
          onclick={() => view.step === 'host_key' && void connect(view.fingerprint)}>Trust and connect</button
        >
      </div>
    </section>
  {:else if view.step === 'failure'}
    <section class="add-machine-step add-machine-failure" id="add-machine-failure" role="alert">
      <h4>{view.title}</h4>
      <p>{view.message}</p>
      <!-- What a machine needs, step by step, in Help (ATM-1060) -->
      <p class="add-machine-note">
        <button type="button" class="add-machine-help" id="add-machine-help" onclick={openSetupHelp}
          >How to set up a machine</button
        >
      </p>
      <div class="add-machine-actions">
        <button type="button" class="workspace-button" onclick={close}>Close</button>
        <button
          type="button"
          class="workspace-button primary"
          id="add-machine-retry"
          onclick={() => (view = { step: 'form' })}>Try again</button
        >
      </div>
    </section>
  {:else if view.step === 'projects'}
    {#key `${view.machine.id} ${view.workspace}`}
      <MachineProjects
        machine={view.machine}
        workspace={view.workspace}
        workspaceName={nameOf(view.workspace)}
        oncancel={close}
        onadded={() => void projectsAdded()}
      />
    {/key}
  {:else}
    <form
      class="add-machine-step"
      id="add-machine-added"
      onsubmit={(e) => {
        e.preventDefault();
        if (view.step === 'added') void done(view.machine);
      }}
    >
      <h4>{machineName(view.machine)} is added</h4>
      {#if machineDialog.workspace}
        <p>atm {view.version} answered there. Next, choose its projects for {nameOf(machineDialog.workspace)}.</p>
      {:else}
        <p>atm {view.version} answered there. A workspace’s <em>Add project</em> adds its projects there.</p>
      {/if}
      <label class="add-machine-name"
        >Its name in atm <input id="add-machine-name" bind:value={name} maxlength="64" /></label
      >
      {#if renameProblem}<p class="add-machine-problem" role="alert">{renameProblem}</p>{/if}
      <div class="add-machine-actions">
        <button type="submit" class="workspace-button primary" id="add-machine-done"
          >{machineDialog.workspace ? 'Choose its projects' : 'Done'}</button
        >
      </div>
    </form>
  {/if}
</Dialog>

<style>
  .add-machine-form,
  .add-machine-step {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: min(480px, 80vw);
  }
  .add-machine-step h4 {
    margin: 0;
  }
  .add-machine-step p {
    margin: 0;
  }
  input {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    color: var(--text);
    font: inherit;
    padding: var(--space-3) var(--space-4);
    width: 100%;
  }
  input:focus {
    border-color: var(--accent);
    outline: none;
  }
  /* Under the host field, in place: the fields below move down while it shows */
  .add-machine-suggestions {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    list-style: none;
    margin: var(--space-1) 0 0;
    padding: var(--space-1);
  }
  .add-machine-suggestions button {
    align-items: baseline;
    background: none;
    border: none;
    border-radius: var(--radius-sm);
    color: var(--text);
    cursor: pointer;
    display: flex;
    font: inherit;
    gap: var(--space-3);
    justify-content: space-between;
    padding: var(--space-2) var(--space-3);
    text-align: left;
    width: 100%;
  }
  .add-machine-suggestions button:hover,
  .add-machine-suggestions button:focus-visible {
    background: var(--surface2);
  }
  .add-machine-suggestion-source {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .add-machine-row {
    display: grid;
    gap: var(--space-3);
    grid-template-columns: 2fr 1fr;
  }
  .add-machine-note {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .add-machine-problem {
    color: var(--red);
    margin: 0;
  }
  .add-machine-failure h4 {
    color: var(--red);
  }
  /* A link to Help, as the page's links look */
  .add-machine-help {
    background: none;
    border: none;
    padding: 0;
    color: var(--accent);
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }
  .add-machine-fingerprint {
    font-family: var(--font-mono, monospace);
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .add-machine-name {
    display: flex;
    flex-direction: column;
    font-size: var(--text-sm);
    gap: var(--space-2);
  }
  progress {
    width: 100%;
  }
  .add-machine-actions {
    display: flex;
    gap: var(--space-3);
    justify-content: flex-end;
  }
</style>
