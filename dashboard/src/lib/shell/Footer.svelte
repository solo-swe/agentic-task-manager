<script lang="ts">
  import { inApp } from '../api/http';
  import { archiveNotice } from '../archive';
  import { problemCount } from '../load';
  import { copyright, pluginInfo } from '../plugin-info';
  import { dashboard } from '../state.svelte';
  import { syncLineOf } from '../sync-line';
  import { fullTextWhenCut } from '../ui/cut-title';
  import Logo from '../ui/Logo.svelte';
  import { placeOf } from '../address';
  import { footerCountsAt } from './footer-counts';
  import TaskCounts from './TaskCounts.svelte';

  const notice = $derived(archiveNotice(dashboard.archiveHint));
  const problems = $derived(problemCount(dashboard.fileProblems, dashboard.tally));
  const sync = $derived(dashboard.onProject && dashboard.sync ? syncLineOf(dashboard.sync, dashboard.loadedAt) : null);

  const working = $derived(
    dashboard.onProject
      ? dashboard.claims.size
      : dashboard.projects.reduce((n, p) => n + (p.summary?.agents_working ?? 0), 0),
  );
  const counted = $derived(dashboard.zoomShell ? footerCountsAt(placeOf(dashboard.address)) : null);
  const present = $derived(dashboard.projects.filter((p) => !p.missing).length);
  function showAgents() {
    if (dashboard.onProject) dashboard.selectTab('agents');
    else dashboard.selectOverviewTab('agents');
  }
</script>

<!-- The footer is one line, always (ATM-1093): a part without room is cut short with …, its whole text its title -->
{#snippet notices()}
  <!-- The sync line: synced, offline (its dot red, why in its title) and whether changes wait to go out -->
  {#if sync}<span class="sync-line footer-cut" class:offline={sync.offline} id="sync-line" title={sync.title}
      ><span class="sync-dot" aria-hidden="true"></span>{sync.text}</span
    >{/if}
  {#if notice}<span class="archive-notice footer-cut" id="archive-notice" {@attach fullTextWhenCut}>{notice}</span>{/if}
  <!-- A workspace change refused (from a project's right-click, ATM-845, or a reorder of the sidebar's projects,
       ATM-1093): why, until the next change -->
  {#if dashboard.workspaceNotice}<span
      class="archive-notice footer-cut"
      id="workspace-notice"
      role="alert"
      {@attach fullTextWhenCut}>{dashboard.workspaceNotice}</span
    >{/if}
  <!-- Its own title lists the file's problems -->
  {#if problems}<span
      class="archive-notice footer-cut"
      id="problems-notice"
      title={[...dashboard.fileProblems, 'Run `atm check` for the list.'].join('\n')}
      >atm check finds {problems} problem{problems === 1 ? '' : 's'} in the task data</span
    >{/if}
{/snippet}

<!-- The version (What's new), GitHub, Help and About: the browser's footer and the app's status bar both have them -->
{#snippet links()}
  <nav class="footer-links" aria-label="About this dashboard">
    <button class="footer-link" id="footer-version" title="What's new" onclick={() => dashboard.openWhatsNew()}
      >v{pluginInfo.version}{#if dashboard.updates.checkout}<span id="footer-checkout"
          >{` · ${dashboard.updates.checkout}`}</span
        >{/if}</button
    >
    <a class="footer-link" id="footer-github" href={pluginInfo.repository} target="_blank" rel="noopener noreferrer"
      >GitHub</a
    >
    <button class="footer-link" id="footer-help" onclick={() => dashboard.openHelp()}>Help</button>
    <button class="footer-link" id="footer-about" onclick={() => dashboard.openSettings('about')}>About</button>
  </nav>
{/snippet}

{#if inApp}
  <!-- In the atm app (T-516), a status bar in place of the footer: whether the page is up to date and the agents at
       work at the left; the notices, the copyright, the version and the links (Hakan: easier to find than the menus')
       at the right. Connect your agents is in the menu -->

  <footer class="status-bar" id="status-bar">
    <span class="status-live" class:off={dashboard.loader.loadError !== null} id="status-live"
      ><span class="status-dot" aria-hidden="true"></span>{dashboard.loader.loadError === null
        ? 'Up to date'
        : 'Can’t read the project'}</span
    >
    {#if working}
      <button class="status-item" id="status-agents" onclick={showAgents}
        >{working} agent{working === 1 ? '' : 's'} working</button
      >
    {/if}
    <!-- Under the zoom shell, what the screen shown counts (ATM-1443): a project's tasks on its task views, the
         projects on All projects' Board and List -->
    {#if counted === 'tasks' && dashboard.loaded}
      <span class="status-counts" id="status-counts"><TaskCounts /></span>
    {:else if counted === 'projects' && dashboard.projectsLoaded}
      <span class="status-counts" id="status-counts">{present} project{present === 1 ? '' : 's'}</span>
    {/if}
    <span class="status-end">
      {@render notices()}
      <span class="footer-copyright footer-cut" {@attach fullTextWhenCut}>{copyright(pluginInfo)}</span>
      {@render links()}
    </span>
  </footer>
{:else}
  <footer class="site-footer" id="site-footer">
    <span class="footer-start">
      <span class="footer-brand" id="footer-brand"
        ><Logo size={16} id="footer-logo" /><span class="footer-cut" {@attach fullTextWhenCut}
          >{pluginInfo.fullName} ({pluginInfo.name})</span
        ></span
      >
      <span class="footer-copyright footer-cut" {@attach fullTextWhenCut}>{copyright(pluginInfo)}</span>
    </span>
    {@render notices()}
    {@render links()}
  </footer>
{/if}

<style>
  /* Footer: copyright on the left, links on the right. One line, always (ATM-1093): without room, the brand and the
     copyright are cut short first, then the notices, never the links. Pinned at the bottom of the window like the top
     bar at the top: edge to edge (canceling the body padding), over the page background. ATM-1144: from app.css */
  .site-footer {
    display: flex;
    flex-wrap: nowrap;
    white-space: nowrap;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-4) var(--space-7);
    position: sticky;
    bottom: 0;
    z-index: 40;
    margin: var(--space-7) calc(-1 * var(--space-9)) calc(-1 * var(--space-9));
    padding: var(--space-5) var(--space-9) var(--space-6);
    background: var(--bg);
    border-top: 1px solid var(--border);
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
  /* A footer part cut short with … when the line has no room for it; its whole text is its title then (ui/cut-title).
     Never narrower than a few letters and the …, so a cut part still shows it is there */
  .footer-cut {
    min-width: 3em;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .site-footer > .archive-notice,
  .site-footer > .sync-line {
    flex: 0 1 auto;
  }
  /* The sync line (ATM-1215): a dot, green while synced, red offline, then its words */
  .sync-line {
    align-items: center;
    display: inline-flex;
    gap: var(--space-2);
  }
  .sync-dot {
    background: var(--green);
    border-radius: var(--radius-round);
    flex: none;
    height: 7px;
    width: 7px;
  }
  .sync-line.offline .sync-dot {
    background: var(--red);
  }
  .sync-line.offline {
    color: var(--red);
  }
  /* The ATM logo and name, then the copyright: one group, the first cut short */
  .footer-start {
    display: inline-flex;
    flex: 0 100 auto;
    align-items: center;
    gap: var(--space-6);
    min-width: 0;
  }
  .footer-start > .footer-copyright {
    flex: 0 1 auto;
  }
  .footer-brand {
    display: inline-flex;
    flex: 0 1 auto;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
    color: var(--text);
    font-weight: 600;
  }
  /* The logo is Logo's own element */
  .footer-brand > :global(:not(.footer-cut)) {
    flex: none;
  }
  .footer-links {
    display: flex;
    flex: none;
    gap: var(--space-7);
  }
  .footer-link {
    font: inherit;
    color: var(--text-muted);
    background: none;
    border: none;
    padding: 0;
    cursor: pointer;
    text-decoration: none;
    font-variant-numeric: tabular-nums;
  }
  .footer-link:hover,
  .footer-link:focus-visible {
    color: var(--accent);
    text-decoration: underline;
  }
  /* The app's status bar: one line at the window's bottom, edge to edge (out of the page's padding, body in app.css) */
  .status-bar {
    align-items: center;
    background: var(--surface2);
    border-top: 1px solid var(--border);
    bottom: 0;
    color: var(--text-muted);
    display: flex;
    font-size: var(--text-xs);
    gap: var(--space-4);
    height: 24px;
    margin: var(--space-6) calc(-1 * var(--space-9)) calc(-1 * var(--space-9));
    margin-left: calc(-1 * (var(--space-9) + var(--sidebar-offset, 0px)));
    padding: 0 var(--space-4);
    padding-left: calc(var(--space-4) + var(--sidebar-offset, 0px));
    position: sticky;
    z-index: 20;
  }
  .status-live {
    align-items: center;
    display: inline-flex;
    gap: var(--space-2);
  }
  .status-dot {
    background: var(--green);
    border-radius: var(--radius-round);
    height: 7px;
    width: 7px;
  }
  .status-live.off .status-dot {
    background: var(--red);
  }
  .status-item {
    background: none;
    border: none;
    border-radius: var(--radius-sm);
    color: inherit;
    font-size: inherit;
    padding: 0 var(--space-2);
  }
  .status-item:hover {
    background: var(--surface);
    color: var(--text);
  }
  .status-counts {
    padding: 0 var(--space-2);
  }
  /* One line, always (ATM-1093): the left's items keep their width; at the right, without room, the copyright is cut
     short first, then the notices, never the links */
  .status-bar > * {
    flex: none;
    white-space: nowrap;
  }
  .status-end {
    align-items: center;
    display: flex;
    gap: var(--space-4);
    margin-left: auto;
  }
  .status-bar > .status-end {
    flex: 0 1 auto;
    min-width: 0;
  }
  .status-end :global(:is(.archive-notice, .sync-line)) {
    flex: 0 1 auto;
  }
  .status-end :global(.footer-copyright) {
    flex: 0 100 auto;
  }
  /* The footer's notices, copyright and links, at the status bar's size */
  .status-end :global(:is(.archive-notice, .footer-copyright, .footer-links, .footer-link)) {
    font-size: inherit;
    margin: 0;
  }
  .status-end :global(.footer-links) {
    display: flex;
    flex: none;
    gap: var(--space-1);
  }
  .status-end :global(.footer-link) {
    border-radius: var(--radius-sm);
    color: inherit;
    padding: 0 var(--space-2);
  }
  .status-end :global(.footer-link:hover) {
    background: var(--surface);
    color: var(--text);
  }
</style>
