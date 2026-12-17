<script lang="ts">
  // The title bar every page shares: title and project selector, the subtitle under them, and the reload button and
  // the ⋯ settings menu pinned at the right (atm's version is the status bar's, What's new the ⋯ menu's: ATM-964). The project page adds its charts (before the controls) and
  // its filters (a second row) through snippets.
  import type { Snippet } from 'svelte';
  import { inApp } from '../api/http';
  import { setWindowTitle } from '../api/shell';
  import { chosenTotal, countedTitle } from '../needs-you-choice';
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
    /** The line under the title; none on a page whose content starts right under its line (Settings, Help) */
    subtitle?: Snippet;
    /** Between the title block and the controls */
    charts?: Snippet;
    /** The second row, below everything else */
    below?: Snippet;
    /** In the atm app, inside the tab (T-513): only the subtitle line; the tab carries the title and the project
     * picker, the app's title bar the charts and the ⋯, View ▸ Reload the reload button */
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
    /** Its line along its bottom edge, from one side of the window to the other, for a page that starts right under
     * it (Settings' and Help's sidebar) */
    flush?: boolean;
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
    flush = false,
  }: Props = $props();

  const onProject = $derived(dashboard.route.page === 'project');
  // The open project, as api/projects lists it: its logo goes next to the title
  const project = $derived.by(() => {
    const route = dashboard.route;
    return route.page === 'project' ? dashboard.projects.find((p) => p.id === route.id) : undefined;
  });

  // What needs you in the workspace, of what Settings counts, in front of the page's title while Settings shows the
  // count on the title bar (ATM-1094): the browser's tab shows it
  const waiting = $derived(dashboard.needsYouTitle ? chosenTotal(dashboard.projects, dashboard.needsYouChoice) : 0);

  $effect(() => {
    if (inTab) return; // the app's title bar sets them
    const counted = countedTitle(title, waiting);
    document.title = counted;
    // In the app, the window's own title too: the window switcher's and the taskbar's (T-511)
    if (inApp) void setWindowTitle(counted);
  });

  // The title bar stays pinned at the top; once the page scrolls it compacts and casts a shadow
  let scrolled = $state(false);
</script>

<svelte:window onscroll={() => (scrolled = compactAt(window.scrollY, scrolled))} />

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
      {#if subtitle}<p class="subtitle" id="subtitle">{@render subtitle()}</p>{/if}
      {#if trail}<div class="in-tab-trail" id="in-tab-trail">{@render trail()}</div>{/if}
    </div>
    {@render below?.()}
  </header>
{:else}
  <header class="topbar" class:scrolled class:flush>
    <div class="title-block">
      <div class="title-row">
        {#if project}<ProjectLogo {project} size={26} />{/if}
        <h1 id="dashboard-title">{title}</h1>
        <!-- This workspace's projects; another workspace is chosen in the ⋯ menu's Workspaces… (ATM-907, ATM-964) -->
        {#if selector}<ProjectSelector />{/if}
      </div>
      {#if subtitle}<p class="subtitle" id="subtitle">{@render subtitle()}</p>{/if}
    </div>
    {@render charts?.()}
    <div class="topbar-controls">
      <RefreshMenu />
      <SettingsMenu />
    </div>
    {@render below?.()}
  </header>
{/if}
