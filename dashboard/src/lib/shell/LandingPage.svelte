<script lang="ts">
  // The pages without a project: the overview of all projects, how to add a project when none is registered, and a
  // project the address names but the server doesn't list (lib/routes.ts; here or on another machine,
  // UnknownProjectNote). Their title bar is Header's. With no projects it has no chevron, so the note leads to
  // Configure Workspaces itself, where a project atm knows is added and, in the web app, another workspace opened
  // (ATM-907)
  import { dashboard } from '../state.svelte';
  import ProjectsOverview from '../overview/ProjectsOverview.svelte';
  import UnknownProjectNote from './UnknownProjectNote.svelte';

  const present = $derived(dashboard.projects.filter((p) => !p.missing));
</script>

<div class="landing" id="landing" data-page={dashboard.route.page}>
  {#if dashboard.route.page === 'unknown'}
    {#key dashboard.route.id}<UnknownProjectNote id={dashboard.route.id} />{/key}
  {:else if dashboard.route.page === 'none' || (dashboard.projectsLoaded && present.length === 0)}
    <section class="landing-note" id="no-projects">
      <h2>No projects yet</h2>
      <p>The dashboard shows every project atm works in. To add one:</p>
      <ul>
        <li>run <code>/atm-create-tasks</code> in a project, or</li>
        <li>run <code>atm workspace add-project</code> in a project that already has tasks.</li>
      </ul>
      <p>
        <button class="link-button" id="no-projects-configure" onclick={() => dashboard.openWorkspaces()}
          >Configure Workspaces…</button
        > adds a project atm already knows to this workspace, or opens another workspace.
      </p>
    </section>
  {:else}
    <ProjectsOverview />
  {/if}
</div>
