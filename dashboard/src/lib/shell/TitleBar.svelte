<script lang="ts">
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
    selector?: boolean;
    subtitle?: Snippet;
    charts?: Snippet;
    below?: Snippet;
    inTab?: boolean;
    lead?: Snippet;
    trail?: Snippet;
    chooser?: boolean;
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
  const project = $derived.by(() => {
    const route = dashboard.route;
    return route.page === 'project' ? dashboard.projects.find((p) => p.id === route.id) : undefined;
  });

  const waiting = $derived(dashboard.needsYouTitle ? chosenTotal(dashboard.projects, dashboard.needsYouChoice) : 0);

  $effect(() => {
    if (inTab) return;
    const counted = countedTitle(title, waiting);
    document.title = counted;
    if (inApp) void setWindowTitle(counted);
  });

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
