<script lang="ts">
  // Choosing a machine's projects for a workspace here (docs/remote-projects-design.md §3.4, ATM-1038), in the Add
  // machine dialog: atm on the machine's workspaces, each with its projects, read through its connection; each
  // workspace whole (now and later) or some of its projects; those the workspace lists already checked and disabled.
  // It always ends with how to get a project that isn't listed (Hakan, CR-382), with why; a machine with no projects
  // says the same in place of the list. Adding writes entries in the workspace here only.
  import type { MachineWorkspace } from '$generated/api';
  import { addRemoteProjects, machineCatalog } from '../api/machines';
  import {
    NO_PICKS,
    addLabel,
    additionsOf,
    pickAll,
    pickProject,
    serverWorkspaceName,
    unlistedWhy,
  } from '../machine-projects';
  import InfoTip from '../ui/InfoTip.svelte';

  let {
    machine,
    workspace,
    workspaceName,
    oncancel,
    onadded,
  }: {
    machine: { id: string; name: string };
    /** The workspace here, its ID */
    workspace: string;
    workspaceName: string;
    oncancel: () => void;
    /** Added: how many projects the workspace didn't list before */
    onadded: (added: number) => void;
  } = $props();

  /** Between a project's key and its name: in an expression, as markup would lose its spaces at the {#if}'s end */
  const BETWEEN = ' · ';

  let catalog = $state.raw<MachineWorkspace[] | null>(null);
  let failure = $state<string | null>(null);
  let picks = $state.raw(NO_PICKS);
  let problem = $state<string | null>(null);
  let busy = $state(false);

  async function load() {
    catalog = null;
    failure = null;
    const read = await machineCatalog(machine.id, workspace);
    if (read.ok) catalog = read.answer.workspaces;
    else failure = read.message;
  }

  $effect(() => {
    void load();
  });

  const additions = $derived(catalog ? additionsOf(catalog, picks) : []);
  const empty = $derived(!!catalog && catalog.every((w) => w.projects.length === 0));
  const single = $derived(catalog?.length === 1);

  async function add() {
    if (!additions.length || busy) return;
    busy = true;
    problem = null;
    let added = 0;
    for (const addition of additions) {
      const result = await addRemoteProjects(workspace, machine.id, addition.serverWorkspace, addition.projects);
      if (!result.ok) {
        problem = result.message;
        busy = false;
        return;
      }
      added += result.added;
    }
    busy = false;
    onadded(added);
  }
</script>

<section class="machine-projects" id="machine-projects" aria-label="{machine.name}’s projects">
  {#if failure}
    <p class="machine-projects-problem" id="machine-projects-failure" role="alert">{failure}</p>
    <div class="machine-projects-actions">
      <button type="button" class="workspace-button" onclick={oncancel}>Cancel</button>
      <button type="button" class="workspace-button primary" id="machine-projects-retry" onclick={() => void load()}
        >Try again</button
      >
    </div>
  {:else if !catalog}
    <p class="machine-projects-note" id="machine-projects-loading">Reading {machine.name}’s projects…</p>
  {:else}
    {#if !empty}
      <!-- Only the list scrolls: the hint's tooltip, below it, isn't clipped -->
      <div class="machine-projects-scroll">
        {#each catalog as server (server.id)}
          <fieldset class="machine-projects-workspace" data-workspace={server.id}>
            {#if !single}<legend>{serverWorkspaceName(server)}</legend>{/if}
            <label class="machine-projects-all">
              <input
                type="checkbox"
                data-all={server.id}
                checked={server.all_listed || picks.all.has(server.id)}
                disabled={server.all_listed || busy}
                onchange={(e) => (picks = pickAll(picks, server.id, e.currentTarget.checked))}
              />
              <span>
                {single
                  ? `All projects on ${machine.name}`
                  : `All of ${serverWorkspaceName(server)} on ${machine.name}`}, now and later{#if server.all_listed}<span
                    class="machine-projects-listed">{` · already in ${workspaceName}`}</span
                  >{/if}
              </span>
            </label>
            {#if server.projects.length}
              <ul class="machine-projects-list">
                {#each server.projects as project (project.id)}
                  {@const whole = server.all_listed || picks.all.has(server.id)}
                  <li>
                    <label class:missing={project.missing}>
                      <input
                        type="checkbox"
                        data-project={project.id}
                        checked={whole || project.listed || !!picks.projects.get(server.id)?.has(project.id)}
                        disabled={whole || project.listed || busy}
                        onchange={(e) => (picks = pickProject(picks, server.id, project.id, e.currentTarget.checked))}
                      />
                      <span class="machine-project-text">
                        <span class="machine-project-name"
                          >{#if project.key}<span class="machine-project-key">{project.key}</span
                            >{BETWEEN}{/if}{project.name}</span
                        >
                        <span class="machine-project-path" title={project.path}>{project.path}</span>
                        {#if project.listed}<span class="machine-projects-listed">already in {workspaceName}</span
                          >{:else if project.missing}<span class="machine-projects-listed"
                            >its folder is gone there</span
                          >{/if}
                      </span>
                    </label>
                  </li>
                {/each}
              </ul>
            {:else}
              <p class="machine-projects-note">No projects in it yet.</p>
            {/if}
          </fieldset>
        {/each}
      </div>
    {/if}
    <p class="machine-projects-hint" class:alone={empty} id="machine-projects-hint" title={unlistedWhy(machine.name)}>
      <!-- unlistedHint's words, the command as code -->
      <span>Don’t see your project? Run <code>atm db migrate</code> once in its folder on {machine.name}.</span>
      {#if !empty}
        <InfoTip label="projects that aren’t listed" id="machine-projects-why">{unlistedWhy(machine.name)}</InfoTip>
      {/if}
    </p>
    <!-- With nothing listed, why is what there is to say: in full, as no tooltip fits the short dialog -->
    {#if empty}<p class="machine-projects-note" id="machine-projects-why-text">{unlistedWhy(machine.name)}</p>{/if}
    {#if problem}<p class="machine-projects-problem" role="alert">{problem}</p>{/if}
    <div class="machine-projects-actions">
      <button type="button" class="workspace-button" onclick={oncancel}>Cancel</button>
      <button
        type="button"
        class="workspace-button primary"
        id="machine-projects-add"
        disabled={!additions.length || busy}
        onclick={() => void add()}>{addLabel(additions)}</button
      >
    </div>
  {/if}
</section>

<style>
  .machine-projects {
    display: flex;
    flex-direction: column;
    font-size: var(--text-sm);
    gap: var(--space-4);
    min-width: min(520px, 80vw);
  }
  .machine-projects-scroll {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    max-height: 50vh;
    overflow-y: auto;
  }
  .machine-projects-workspace {
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    margin: 0;
    padding: var(--space-4);
  }
  .machine-projects-workspace legend {
    color: var(--text-muted);
    font-size: var(--text-xs);
    letter-spacing: 0.04em;
    padding: 0 var(--space-2);
    text-transform: uppercase;
  }
  label {
    align-items: flex-start;
    cursor: pointer;
    display: flex;
    gap: var(--space-3);
  }
  label:has(input:disabled) {
    cursor: default;
  }
  input[type='checkbox'] {
    accent-color: var(--accent);
    margin-top: var(--space-1);
  }
  .machine-projects-all {
    font-weight: 600;
  }
  .machine-projects-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    list-style: none;
    margin: 0;
    padding: 0 0 0 var(--space-5);
  }
  .machine-project-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .machine-project-key {
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }
  .machine-project-path {
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .missing .machine-project-name {
    color: var(--text-muted);
  }
  .machine-projects-listed {
    color: var(--text-muted);
    font-size: var(--text-xs);
    font-weight: normal;
  }
  .machine-projects-hint {
    align-items: center;
    color: var(--text-muted);
    display: flex;
    font-size: var(--text-sm);
    gap: var(--space-2);
    margin: 0;
  }
  /* At the dialog's foot, the why opens upward, over the list, where the dialog doesn't clip it */
  .machine-projects-hint :global(.infotip-popover) {
    bottom: calc(100% + var(--space-3));
    top: auto;
  }
  .machine-projects-hint.alone {
    color: var(--text);
  }
  .machine-projects-note {
    color: var(--text-muted);
    font-size: var(--text-sm);
    margin: 0;
  }
  .machine-projects-problem {
    color: var(--red);
    margin: 0;
  }
  .machine-projects-hint code {
    font-family: var(--font-mono);
    font-size: var(--text-xs);
  }
  .machine-projects-actions {
    display: flex;
    gap: var(--space-3);
    justify-content: flex-end;
  }
</style>
