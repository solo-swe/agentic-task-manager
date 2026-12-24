<script lang="ts">
  import { dashboard } from '../state.svelte';
  import { inApp } from '../api/http';
  import type { Machine } from '$generated/api';
  import { listMachines } from '../api/machines';
  import { openAddMachine } from '../machines/target.svelte';
  import { REMOTE_PROJECT } from '../address';
  import { unknownProject } from '../unknown-project';

  let { id }: { id: string } = $props();

  let machines = $state<Machine[] | null>(null);
  $effect(() => {
    if (inApp && REMOTE_PROJECT.test(id)) void listMachines().then((m) => (machines = m));
  });
  const unknown = $derived(unknownProject(id, machines, inApp));
</script>

{#if unknown.kind === 'no-machine'}
  <section class="landing-note" id="unknown-machine" role="alert">
    <h2>No machine “{unknown.machine}”</h2>
    <p>
      This link is to the project {unknown.project} on a machine this app doesn't list. Add the machine, then add the project
      to a workspace.
    </p>
    <p><button class="link-button" id="unknown-machine-add" onclick={() => openAddMachine()}>Add a machine…</button></p>
  </section>
{:else if unknown.kind === 'not-listed'}
  <section class="landing-note" id="unknown-project" role="alert">
    <h2>No project “{unknown.project}” on {unknown.machineName}</h2>
    <p>
      This workspace doesn't list it. <a href="/projects">See all projects</a>, or
      <button class="link-button" id="unknown-project-configure" onclick={() => dashboard.openWorkspaces()}
        >Configure Workspaces…</button
      > to add it.
    </p>
  </section>
{:else if unknown.kind === 'in-browser'}
  <section class="landing-note" id="unknown-project" role="alert">
    <h2>“{unknown.project}” is on {unknown.machine}</h2>
    <p>Projects on other machines open in the atm app. <a href="/projects">See all projects</a>.</p>
  </section>
{:else}
  <section class="landing-note" id="unknown-project" role="alert">
    <h2>No project “{unknown.id}”</h2>
    <p>
      The atm server doesn't list it, or its folder or tasks.json is gone. <a href="/projects">See all projects</a>.
    </p>
  </section>
{/if}
