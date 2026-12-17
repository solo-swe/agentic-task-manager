<script lang="ts">
  // Settings ▸ Sidebar (ATM-1091): what the app's sidebar shows. Its tabs' color stripe, how it names a project (its
  // key, its name or both), and whether its tabs (Pinned and Open alike) each say their project or are grouped under a
  // header per project. Remote projects are always under their machine's header (ATM-1092): nothing to set. Beside
  // the choices, a sidebar of two sample projects, named and laid out by the same rules as the sidebar
  // (lib/sidebar-look.ts), changing as they do
  import { scopeName, type ProjectNaming } from '../places';
  import { projectColor } from '../project-colors';
  import {
    groupedOrder,
    groupedTitle,
    PROJECT_NAMES,
    rowLabel,
    TAB_LAYOUTS,
    tabNaming,
    type ProjectNameShown,
    type TabLayout,
  } from '../sidebar-look';
  import { dashboard } from '../state.svelte';
  import Icon, { type IconName } from '../ui/Icon.svelte';
  import ProjectLogo from '../ui/ProjectLogo.svelte';

  const NAME_LABELS: Record<ProjectNameShown, string> = { key: 'Key', name: 'Name', both: 'Both' };
  const LAYOUT_LABELS: Record<TabLayout, string> = {
    titled: 'Project in each title',
    grouped: 'Grouped by project',
  };

  /** The sample's projects, each with its color's place in the palette */
  const PROJECTS: Record<string, ProjectNaming & { color: number }> = {
    atm: { key: 'ATM', name: 'Agentic Task Manager', color: 0 },
    web: { key: 'WEB', name: 'Website', color: 3 },
  };
  /** The sample's tabs: their project (none for All Projects'), what they show, their icon */
  interface SampleTab {
    project: string | null;
    page: string;
    icon: IconName;
  }
  const PINNED: SampleTab[] = [
    { project: 'atm', page: 'Tasks', icon: 'list-todo' },
    { project: 'web', page: 'Documents', icon: 'file-text' },
    { project: 'atm', page: 'Code Reviews', icon: 'file-diff' },
  ];
  const OPEN: SampleTab[] = [
    { project: 'web', page: 'CR-12', icon: 'file-diff' },
    { project: null, page: 'Overview', icon: 'layout-grid' },
    { project: 'atm', page: 'sidebar-design.md', icon: 'file-text' },
  ];

  const shown = $derived(dashboard.sidebarProjectName);
  const grouped = $derived(dashboard.sidebarTabLayout === 'grouped');
  const projectOf = (tab: SampleTab) => tab.project;
  const scopeOf = (id: string | null) => scopeName(id, id === null ? undefined : tabNaming(PROJECTS[id], shown));
  /** A tab's title, as the sidebar gives it: grouped, without its project; All Projects' keeps its whole title */
  function titleOf(tab: SampleTab): string {
    const title = `${scopeOf(tab.project)} - ${tab.page}`;
    return grouped && tab.project !== null ? groupedTitle(title, scopeOf(tab.project)) : title;
  }
  const headerOf = (id: string | null) =>
    id === null ? 'Other' : rowLabel(PROJECTS[id].key, PROJECTS[id].name, shown);
  const colorOf = (id: string | null) =>
    dashboard.sidebarStripe && id !== null ? projectColor(PROJECTS[id].color) : undefined;
  const order = (tabs: SampleTab[]) => (grouped ? groupedOrder(tabs, projectOf) : tabs);
</script>

<section class="settings-section sidebar-look" id="settings-sidebar" aria-labelledby="settings-sidebar-title">
  <h1 class="settings-title" id="settings-sidebar-title">Sidebar</h1>
  <p class="settings-note">What the atm app’s sidebar shows. A remote project is always under its machine’s name.</p>
  <div class="sidebar-look-layout">
    <div class="sidebar-look-choices">
      <h2 class="settings-label" id="sidebar-stripe-title">Color stripe</h2>
      <label class="auto-refresh-toggle" title="Each tab’s project color at its left edge"
        ><input
          type="checkbox"
          id="sidebar-stripe-check"
          checked={dashboard.sidebarStripe}
          onchange={(e) => dashboard.setSidebarStripe(e.currentTarget.checked)}
        /><span class="toggle-track"></span> The project’s color at each tab’s edge</label
      >

      <h2 class="settings-label" id="sidebar-names-title">Project names</h2>
      <div class="mode-switch" role="radiogroup" aria-labelledby="sidebar-names-title" id="sidebar-names">
        {#each PROJECT_NAMES as name (name)}
          <button
            class="mode-btn"
            class:active={shown === name}
            id="sidebar-names-{name}"
            role="radio"
            aria-checked={shown === name}
            onclick={() => dashboard.setSidebarProjectName(name)}>{NAME_LABELS[name]}</button
          >
        {/each}
      </div>
      <p class="settings-note">A tab has little room: with both, it gives the key.</p>

      <h2 class="settings-label" id="sidebar-tabs-title">Tabs</h2>
      <div class="mode-switch" role="radiogroup" aria-labelledby="sidebar-tabs-title" id="sidebar-tabs">
        {#each TAB_LAYOUTS as layout (layout)}
          <button
            class="mode-btn"
            class:active={dashboard.sidebarTabLayout === layout}
            id="sidebar-tabs-{layout}"
            role="radio"
            aria-checked={dashboard.sidebarTabLayout === layout}
            onclick={() => dashboard.setSidebarTabLayout(layout)}>{LAYOUT_LABELS[layout]}</button
          >
        {/each}
      </div>
    </div>

    <figure class="sidebar-look-preview" aria-labelledby="sidebar-preview-title">
      <figcaption class="settings-label" id="sidebar-preview-title">Preview</figcaption>
      <div class="sample" id="sidebar-sample" inert>
        <div class="sample-heading">Projects</div>
        {#each Object.entries(PROJECTS) as [id, project] (id)}
          <div class="sample-row" data-sample-row={id}>
            <ProjectLogo project={{ id, name: project.name }} size={16} color={projectColor(project.color)} />
            <span class="sample-name">{rowLabel(project.key, project.name, shown)}</span>
          </div>
        {/each}
        {#each [{ label: 'Pinned', tabs: PINNED }, { label: 'Open', tabs: OPEN }] as part (part.label)}
          {@const list = order(part.tabs)}
          <div class="sample-heading">{part.label}</div>
          {#each list as tab, index (`${part.label}${index}`)}
            {#if grouped && (index === 0 || list[index - 1].project !== tab.project)}
              <div class="sample-group" data-sample-group={tab.project ?? ''}>{headerOf(tab.project)}</div>
            {/if}
            <div class="sample-tab" data-sample-tab style:--project-color={colorOf(tab.project)}>
              {#if colorOf(tab.project)}<span class="sample-mark"></span>{/if}
              <Icon name={tab.icon} size={14} />
              <span class="sample-name">{titleOf(tab)}</span>
            </div>
          {/each}
        {/each}
      </div>
    </figure>
  </div>
</section>

<style>
  .sidebar-look-layout {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
  }
  .sidebar-look-choices {
    display: flex;
    flex: 1 1 280px;
    flex-direction: column;
    gap: var(--space-3);
  }
  .sidebar-look-choices .mode-switch {
    align-self: flex-start;
  }
  /* Each choice on one line */
  .sidebar-look-choices :global(.mode-btn) {
    white-space: nowrap;
  }
  .sidebar-look-preview {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    display: flex;
    flex: 0 0 auto;
    flex-direction: column;
    gap: var(--space-5);
    margin: 0;
    padding: var(--space-6);
  }
  .sidebar-look-preview figcaption {
    margin: 0;
  }
  /* The sample: the sidebar's rows, at its narrowest width (Sidebar.svelte's MIN) */
  .sample {
    background: var(--surface);
    border-radius: var(--radius-md);
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    padding: var(--space-4) var(--space-3);
    width: 240px;
  }
  .sample-heading {
    color: var(--text-muted);
    font-size: var(--text-xs);
    font-weight: 600;
    padding: var(--space-4) var(--space-4) var(--space-2);
  }
  .sample-row,
  .sample-tab {
    align-items: center;
    border-radius: var(--radius-md);
    color: var(--text);
    display: flex;
    font-size: var(--text-sm);
    gap: var(--space-4);
    padding: var(--space-3) var(--space-4);
    position: relative;
  }
  .sample-tab :global(.icon) {
    color: var(--text-muted);
    flex: none;
  }
  .sample-row :global(.project-logo) {
    flex: none;
  }
  .sample-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* A project's header, subtle as the sidebar's */
  .sample-group {
    color: var(--text-muted);
    font-size: var(--text-xs);
    overflow: hidden;
    padding: var(--space-3) var(--space-4) 0;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sample-mark {
    background: var(--project-color);
    border-radius: var(--radius-pill);
    bottom: var(--space-2);
    left: 0;
    position: absolute;
    top: var(--space-2);
    width: 3px;
  }
</style>
