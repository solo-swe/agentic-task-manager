<script lang="ts">
  // The title bar every page shares: title, project selector and version chip, the subtitle under them, and the
  // reload button and the ⋯ settings menu pinned at the right. The project page adds its charts (before the controls) and
  // its filters (a second row) through snippets.
  import type { Snippet } from 'svelte';
  import { inApp } from '../api/http';
  import { setWindowTitle } from '../api/shell';
  import { dashboardVersion } from '../release-notes';
  import { compactAt } from '../scroll';
  import { dashboard } from '../state.svelte';
  import Icon from '../ui/Icon.svelte';
  import ProjectLogo from '../ui/ProjectLogo.svelte';
  import ProjectSelector from './ProjectSelector.svelte';
  import RefreshMenu from './RefreshMenu.svelte';
  import SettingsMenu from './SettingsMenu.svelte';

  interface Props {
    title: string;
    /** Show the project selector (the landing page hides it while no project is registered) */
    selector?: boolean;
    subtitle: Snippet;
    /** Between the title block and the controls */
    charts?: Snippet;
    /** The second row, below everything else */
    below?: Snippet;
    /** In the atm app, inside the tab (T-513): only the subtitle line; the tab carries the title and the project
     * picker, the app's title bar the charts and the ⋯, View ▸ Reload the reload button, Help ▸ What's New the
     * version chip */
    inTab?: boolean;
    /** Inside the tab, before the subtitle, on its line (a project's search and Filters) */
    lead?: Snippet;
    /** Inside the tab, at the right end of the subtitle's line: its pills (a project's Progress and Activity, T-530;
     * All projects' activity, ATM-736) */
    trail?: Snippet;
    /** Inside the tab, at the start of its line: the tab's scope and its chooser, the chevron (the app's
     * project-focused layout, ATM-804, docs/tab-focused-layout-design.md §4); tab-focused, the sidebar has no such
     * thing in the tab */
    chooser?: boolean;
  }
  let {
    title,
    selector = true,
    subtitle,
    charts,
    below,
    inTab = false,
    lead,
    trail,
    chooser = false,
  }: Props = $props();

  const version = dashboardVersion();
  const onProject = $derived(dashboard.route.page === 'project');
  // The open project, as api/projects lists it: its logo goes next to the title
  const project = $derived.by(() => {
    const route = dashboard.route;
    return route.page === 'project' ? dashboard.projects.find((p) => p.id === route.id) : undefined;
  });

  $effect(() => {
    if (inTab) return; // the app's title bar sets them
    document.title = title;
    // In the app, the window's own title too: the window switcher's and the taskbar's (T-511)
    if (inApp) void setWindowTitle(title);
  });

  // The title bar stays pinned at the top; once the page scrolls it compacts and casts a shadow
  let scrolled = $state(false);
</script>

<svelte:window onscroll={() => (scrolled = compactAt(window.scrollY))} />

{#if inTab}
  <!-- In the app, inside the tab (T-513): only the subtitle line, on top of the tab's content; the tab label has the
       title, its logo and the project picker, the app's title bar the ⋯ (AppTitleBar); the pills are the tab's (trail) -->
  <header class="topbar in-tab">
    <div class="in-tab-row">
      {#if chooser}
        <!-- The tab's scope: another project chosen changes this tab, as the webapp's chooser does -->
        <div class="in-tab-scope" id="in-tab-scope">
          {#if project}<ProjectLogo {project} size={18} />{:else if !onProject}<Icon
              name="layout-grid"
              size={16}
            />{/if}
          <!-- A project's page is titled by its name -->
          <span class="in-tab-scope-name" id="in-tab-scope-name">{onProject ? title : 'All projects'}</span>
          <ProjectSelector badge={false} floating />
        </div>
      {/if}
      {@render lead?.()}
      <p class="subtitle" id="subtitle">{@render subtitle()}</p>
      {#if trail}<div class="in-tab-trail" id="in-tab-trail">{@render trail()}</div>{/if}
    </div>
    {@render below?.()}
  </header>
{:else}
  <header class="topbar" class:scrolled>
    <div class="title-block">
      <div class="title-row">
        {#if project}<ProjectLogo {project} size={26} />{/if}
        <h1 id="dashboard-title">{title}</h1>
        <!-- Its last item, Configure Workspaces…, is where the web app chooses another workspace (ATM-907,
             docs/ui-simplification-design.md §4) -->
        {#if selector}<ProjectSelector />{/if}
        {#if version}
          <button
            class="version-chip"
            class:unseen={dashboard.releaseNotesUnseen}
            id="version-chip"
            title="What's new"
            onclick={() => dashboard.openWhatsNew()}
            >v{version}{#if dashboard.releaseNotesUnseen}<span class="version-new">new</span>{/if}</button
          >
        {/if}
      </div>
      <p class="subtitle" id="subtitle">{@render subtitle()}</p>
    </div>
    {@render charts?.()}
    <div class="topbar-controls">
      <RefreshMenu />
      <SettingsMenu />
    </div>
    {@render below?.()}
  </header>
{/if}
