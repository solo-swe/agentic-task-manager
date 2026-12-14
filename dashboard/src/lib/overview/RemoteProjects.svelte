<script lang="ts">
  // The workspace's remote projects (ATM-1043, docs/remote-projects-design.md §8): projects on another machine, which
  // only the atm app reaches. Here a row each, on its machine, to open in the app: no pages, as this server connects
  // to no other machine.
  import { remoteLabel, type RemoteProject } from '../load';
  import Icon from '../ui/Icon.svelte';

  let { remote }: { remote: RemoteProject[] } = $props();
</script>

{#if remote.length}
  <section class="remote-projects" id="remote-projects" aria-labelledby="remote-projects-title">
    <h2 class="remote-projects-title" id="remote-projects-title">On other machines</h2>
    <ul>
      {#each remote as entry (`${entry.machine} ${entry.workspace} ${entry.all ? '*' : (entry.id ?? entry.name)}`)}
        <li class="remote-project" data-machine={entry.machine}>
          <Icon name="monitor" />
          <span class="remote-project-name">{remoteLabel(entry)}</span>
          <span class="remote-project-where">on {entry.machineName}: open it in the app</span>
        </li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  .remote-projects {
    margin-top: var(--space-6);
  }
  .remote-projects-title {
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--text-muted);
    margin: 0 0 var(--space-2);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
  .remote-project {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    color: var(--text-muted);
  }
  .remote-project-name {
    color: var(--text);
    font-weight: 500;
  }
</style>
