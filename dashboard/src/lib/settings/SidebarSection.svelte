<script lang="ts">
  // Settings ▸ Sidebar (ATM-1091): what the app's sidebar shows. Its tabs' color stripe, how it names a project (its
  // key, its name or both), whether Pinned's tabs and, apart, Open's (ATM-1151) each say their project or are grouped
  // under a header per project, and whether they are one line or cards with the title and status of what they show (ATM-1110). Remote projects are always under their machine's header (ATM-1092): nothing to set. Beside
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
    TAB_SECTIONS,
    TAB_SIZES,
    tabNaming,
    type ProjectNameShown,
    type TabLayout,
    type TabSection,
    type TabSize,
  } from '../sidebar-look';
  import { REVIEW_STATUS, taskStatus, type TabCard } from '../tab-cards';
  import { dashboard } from '../state.svelte';
  import Icon, { type IconName } from '../ui/Icon.svelte';
  import ProjectLogo from '../ui/ProjectLogo.svelte';

  const NAME_LABELS: Record<ProjectNameShown, string> = { key: 'Key', name: 'Name', both: 'Both' };
  const LAYOUT_LABELS: Record<TabLayout, string> = {
    titled: 'Project in each title',
    grouped: 'Grouped by project',
  };
  const SIZE_LABELS: Record<TabSize, string> = { minimal: 'Minimal', card: 'Card' };
  const SECTION_LABELS: Record<TabSection, string> = { pinned: 'Pinned tabs', open: 'Open tabs' };

  /** The sample's projects, each with its color's place in the palette */
  const PROJECTS: Record<string, ProjectNaming & { color: number }> = {
    atm: { key: 'ATM', name: 'Agentic Task Manager', color: 0 },
    web: { key: 'WEB', name: 'Website', color: 3 },
  };
  /** The sample's tabs: their project (none for All Projects'), what they show, their icon; `own`: a task's own page,
   * titled by its key alone; `card`: what it shows as a card (ATM-1110), for a page with a title of its own */
  interface SampleTab {
    project: string | null;
    page: string;
    icon: IconName;
    own?: boolean;
    card?: TabCard;
  }
  const PINNED: SampleTab[] = [
    { project: 'atm', page: 'Tasks', icon: 'list-todo' },
    { project: 'web', page: 'Documents', icon: 'file-text' },
    { project: 'atm', page: 'Code Reviews', icon: 'file-diff' },
  ];
  const OPEN: SampleTab[] = [
    {
      project: 'web',
      page: 'CR-12',
      icon: 'file-diff',
      card: { title: 'The pricing page’s new copy', status: REVIEW_STATUS.approved },
    },
    {
      project: 'atm',
      page: 'ATM-1110',
      icon: 'list-todo',
      own: true,
      card: { title: 'Settings ▸ Sidebar: minimal or card tabs', status: taskStatus('active', 'In Progress') },
    },
    { project: null, page: 'Overview', icon: 'layout-grid' },
    { project: 'atm', page: 'sidebar-design.md', icon: 'file-text', card: { title: 'Sidebar design', status: null } },
  ];

  const shown = $derived(dashboard.sidebarProjectName);
  const groupedIn = (section: TabSection) => dashboard.sidebarTabLayouts[section] === 'grouped';
  const cards = $derived(dashboard.sidebarTabSize === 'card');
  const projectOf = (tab: SampleTab) => tab.project;
  const scopeOf = (id: string | null) => scopeName(id, id === null ? undefined : tabNaming(PROJECTS[id], shown));
  /** A tab's title in `section`, as the sidebar gives it: grouped, without its project; All Projects' keeps its whole
   * title; a task's page, its key */
  function titleOf(tab: SampleTab, section: TabSection): string {
    if (tab.own) return tab.page;
    const title = `${scopeOf(tab.project)} - ${tab.page}`;
    return groupedIn(section) && tab.project !== null ? groupedTitle(title, scopeOf(tab.project)) : title;
  }
  const headerOf = (id: string | null) =>
    id === null ? 'Other' : rowLabel(PROJECTS[id].key, PROJECTS[id].name, shown);
  const colorOf = (id: string | null) =>
    dashboard.sidebarStripe && id !== null ? projectColor(PROJECTS[id].color) : undefined;
  const order = (tabs: SampleTab[], section: TabSection) => (groupedIn(section) ? groupedOrder(tabs, projectOf) : tabs);
  const SAMPLE: Record<TabSection, SampleTab[]> = { pinned: PINNED, open: OPEN };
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

      {#each TAB_SECTIONS as section (section)}
        <h2 class="settings-label" id="sidebar-tabs-{section}-title">{SECTION_LABELS[section]}</h2>
        <div
          class="mode-switch"
          role="radiogroup"
          aria-labelledby="sidebar-tabs-{section}-title"
          id="sidebar-tabs-{section}"
        >
          {#each TAB_LAYOUTS as layout (layout)}
            <button
              class="mode-btn"
              class:active={dashboard.sidebarTabLayouts[section] === layout}
              id="sidebar-tabs-{section}-{layout}"
              role="radio"
              aria-checked={dashboard.sidebarTabLayouts[section] === layout}
              onclick={() => dashboard.setSidebarTabLayout(section, layout)}>{LAYOUT_LABELS[layout]}</button
            >
          {/each}
        </div>
      {/each}

      <h2 class="settings-label" id="sidebar-size-title">Tab size</h2>
      <div class="mode-switch" role="radiogroup" aria-labelledby="sidebar-size-title" id="sidebar-size">
        {#each TAB_SIZES as size (size)}
          <button
            class="mode-btn"
            class:active={dashboard.sidebarTabSize === size}
            id="sidebar-size-{size}"
            role="radio"
            aria-checked={dashboard.sidebarTabSize === size}
            onclick={() => dashboard.setSidebarTabSize(size)}>{SIZE_LABELS[size]}</button
          >
        {/each}
      </div>
      <p class="settings-note">
        As cards, a task’s, a code review’s or a document’s tab also shows its title, and a task’s or a review’s its
        status.
      </p>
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
        {#each TAB_SECTIONS as section (section)}
          {@const list = order(SAMPLE[section], section)}
          <div class="sample-heading">{section === 'pinned' ? 'Pinned' : 'Open'}</div>
          {#each list as tab, index (`${section}${index}`)}
            {#if groupedIn(section) && (index === 0 || list[index - 1].project !== tab.project)}
              <div class="sample-group" data-sample-group={tab.project ?? ''}>{headerOf(tab.project)}</div>
            {/if}
            {@const card = cards ? tab.card : undefined}
            <div class="sample-tab" class:card={!!card} data-sample-tab style:--project-color={colorOf(tab.project)}>
              {#if colorOf(tab.project)}<span class="sample-mark"></span>{/if}
              <Icon name={tab.icon} size={14} />
              <span class="sample-name">{titleOf(tab, section)}</span>
              {#if card}
                {#if card.status}
                  <span class="sample-status" style:color={card.status.color}
                    ><Icon name={card.status.icon} size={14} /></span
                  >
                {/if}
                <span class="sample-card-title" data-sample-card>{card.title}</span>
              {/if}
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
  /* A card (ATM-1110), as the sidebar's: the status under the icon, the title under the id */
  .sample-tab.card {
    align-items: start;
    display: grid;
    grid-template-columns: auto 1fr;
    row-gap: var(--space-1);
  }
  .sample-status {
    display: inline-flex;
    grid-column: 1;
    grid-row: 2;
  }
  .sample-tab .sample-status :global(.icon) {
    color: inherit;
  }
  .sample-card-title {
    -webkit-box-orient: vertical;
    color: var(--text-muted);
    display: -webkit-box;
    font-size: var(--text-xs);
    grid-column: 2;
    grid-row: 2;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    line-height: 1.35;
    overflow: hidden;
  }
  .sample-row :global(.project-logo) {
    flex: none;
  }
  .sample-name {
    min-width: 0;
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
