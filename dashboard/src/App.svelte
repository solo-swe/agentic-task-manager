<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import InTitleBar from './lib/shell/InTitleBar.svelte';
  import { applyAppearance } from './lib/appearance';
  import { dashboard } from './lib/state.svelte';
  import Header from './lib/shell/Header.svelte';
  import ViewPanel from './lib/shell/ViewPanel.svelte';
  import LoadError from './lib/shell/LoadError.svelte';
  import DetailPanel from './lib/details/DetailPanel.svelte';
  import DocumentViewer from './lib/documents/DocumentViewer.svelte';
  import WhatsNew from './lib/dialogs/WhatsNew.svelte';
  import Footer from './lib/shell/Footer.svelte';
  import AgentsDialog from './lib/dialogs/AgentsDialog.svelte';
  import AddMachineDialog from './lib/machines/AddMachineDialog.svelte';
  import QuickAdd from './lib/inbox/QuickAdd.svelte';
  import RemoteStatus from './lib/machines/RemoteStatus.svelte';
  import HelpPage from './lib/help/HelpPage.svelte';
  import SettingsPage from './lib/settings/SettingsPage.svelte';
  import LandingPage from './lib/shell/LandingPage.svelte';
  import UpdateNotice from './lib/shell/UpdateNotice.svelte';
  import Sidebar from './lib/shell/Sidebar.svelte';
  import TryMinimal from './lib/customize/TryMinimal.svelte';
  import { inApp } from './lib/api/http';
  import { projectDocuments } from './lib/project-documents';
  import { page } from '$app/state';
  import { addressOf, placeOf, reviewOf, taskPageOf, workspacesOf } from './lib/address';
  import ProjectLevel from './lib/shell/zoom/ProjectLevel.svelte';
  import ProjectSwitcher from './lib/shell/zoom/ProjectSwitcher.svelte';
  import WorkspaceLevel from './lib/shell/zoom/WorkspaceLevel.svelte';
  import WorkspacesLevel from './lib/shell/zoom/WorkspacesLevel.svelte';
  import TaskPage from './lib/details/TaskPage.svelte';
  import { documentPageAddress, documentPageOf, type DocumentRef } from './lib/documents';
  import { currentAddress, goBack, navigate } from './lib/navigation';
  import { tabActions, wantsNewTab } from './lib/tab-actions';
  import AppTitleBar from './lib/shell/AppTitleBar.svelte';
  import ReviewsTab from './lib/shell/ReviewsTab.svelte';
  import { appTabs, rowAddress } from './lib/app-tabs.svelte';
  import { newTabRow } from './lib/tab-rows';
  import WorkspacesPage from './lib/workspaces/WorkspacesPage.svelte';
  import { reviewWindow } from './lib/reviews/window.svelte';
  import SettingsMenu from './lib/shell/SettingsMenu.svelte';
  import TitleBar from './lib/shell/TitleBar.svelte';

  const sidebar = $derived(dashboard.withSidebar && !dashboard.zoomShell);
  const level = $derived.by(() => {
    const place = placeOf(addressOf(page.url));
    if (!dashboard.zoomShell) return null;
    if (place.level === 'project') return place;
    const routed = dashboard.route.page;
    return place.level === 'workspace' && (routed === 'overview' || routed === 'none') ? place : null;
  });
  const workspacesLevel = $derived.by(() => {
    if (!dashboard.zoomShell) return null;
    const at = workspacesOf(addressOf(page.url));
    return at.machine || at.adding || at.deleting || at.removing ? null : { draft: at.draft };
  });
  const sidePageTitle = $derived(dashboard.route.page === 'settings' ? 'Settings' : 'Help');
  const reviewing = $derived(dashboard.route.page === 'project' && !!reviewOf(addressOf(page.url)).review);
  const taskPage = $derived(taskPageOf(addressOf(page.url)));
  const docPage = $derived(documentPageOf(addressOf(page.url)));
  const docPageHref = $derived(
    dashboard.route.page === 'project' && dashboard.docRef && dashboard.projectId
      ? documentPageAddress(addressOf(page.url), dashboard.projectId, dashboard.docRef)
      : null,
  );
  const tabs = tabActions();
  function followPage(e: MouseEvent, href: string) {
    if (wantsNewTab(e)) {
      if (!inApp) return;
      e.preventDefault();
      tabs.open(href);
      return;
    }
    e.preventDefault();
    navigate(href);
  }
  function openDocumentPage(ref: DocumentRef) {
    if (dashboard.projectId) navigate(documentPageAddress(currentAddress(), dashboard.projectId, ref));
  }

  const documentProject = $derived(
    dashboard.route.page === 'project' || dashboard.peeking ? dashboard.projectId : null,
  );
  const documents = $derived(documentProject ? projectDocuments(documentProject, () => dashboard.meta) : null);
  const documentRefresh = $derived({
    every: dashboard.polls || dashboard.remoteDown ? dashboard.autoRefreshSeconds : null,
    reloadedAt: dashboard.loader.reloadedAt,
  });

  onMount(() => {
    const query = matchMedia('(prefers-color-scheme: light)');
    const onChange = () => (dashboard.systemPrefersLight = query.matches);
    query.addEventListener('change', onChange);
    return () => query.removeEventListener('change', onChange);
  });

  $effect(() =>
    applyAppearance(
      document.documentElement,
      dashboard.theme,
      dashboard.mode,
      dashboard.docSize,
      dashboard.layout,
      dashboard.boardStyle,
      dashboard.themeColors,
    ),
  );

  $effect(() => {
    if (dashboard.route.page !== 'new' || !dashboard.projectsLoaded) return;
    const home = newTabRow(dashboard.projects);
    const row = inApp ? appTabs.row(home) : undefined;
    if (!row) {
      navigate(rowAddress(dashboard.workspace, home), { replace: true });
      return;
    }
    const was = appTabs.active;
    tabs.select(row.id);
    if (was !== row.id) tabs.close(was);
  });

  $effect(() => dashboard.view.save());
  $effect(() => dashboard.syncFilterParams());
</script>

<!-- A review's tab, at the title bar's right end: the ⋯ settings, as every tab has (ATM-691) -->
{#snippet reviewEnd()}<SettingsMenu />{/snippet}
<!-- A page's title and actions, up in the app's title bar in the tab title's place, tab-focused (ATM-830) -->
{#snippet inTitleBar(row: Snippet)}<InTitleBar replacesTitle>{@render row()}</InTitleBar>{/snippet}
<UpdateNotice />
{#if reviewing && inApp}
  <!-- A review's page in the app (ATM-574): a tab of its own, under the window's sidebar and title bar as every tab -->
  {#if sidebar}<Sidebar />{/if}
  <AppTitleBar title={reviewWindow.title || dashboard.projectName} end={reviewEnd} />
  <main class="review-tab-main" id="app-main"><ReviewsTab /></main>
  {#if dashboard.zoomShell}<ProjectSwitcher />{/if}
  <!-- As every page: the status bar under it (ATM-887) -->
  <Footer />
{:else if dashboard.route.page === 'new'}
  <!-- An old link to New Tab (ATM-961): nothing of its own while it goes to the first Projects row -->
  {#if sidebar}<Sidebar />{/if}
{:else if dashboard.route.page === 'workspaces'}
  <!-- The Workspaces screen (ATM-844): every workspace, the same in the app and the browser -->
  {#if sidebar}<Sidebar />{/if}
  <!-- Titled as every page, as Settings is: in the browser its project chooser, ⋯ and reload too (ATM-964) -->
  {#if inApp}<AppTitleBar title="Workspaces" end={reviewEnd} />{:else}<TitleBar title="Workspaces" flush />{/if}
  <main class="app-main" id="app-main">
    {#if workspacesLevel}<WorkspacesLevel draft={workspacesLevel.draft} />{:else}<WorkspacesPage
        address={addressOf(page.url)}
      />{/if}
  </main>
  <Footer />
{:else if dashboard.route.page === 'settings' || dashboard.route.page === 'help'}
  <!-- Settings and Help (ATM-964): pages of their own, a tab each in the app, as the Workspaces screen -->
  {#if sidebar}<Sidebar />{/if}
  <!-- Titled as every page: the app's title bar, or in the browser the one every page shares (its project chooser, to
       go to a project or All Projects from here, its ⋯ and reload) -->
  {#if inApp}<AppTitleBar title={sidePageTitle} end={reviewEnd} />{:else}<TitleBar title={sidePageTitle} flush />{/if}
  <main class="app-main" id="app-main">
    {#if dashboard.route.page === 'settings'}<SettingsPage address={addressOf(page.url)} />{:else}<HelpPage
        address={addressOf(page.url)}
      />{/if}
  </main>
  <Footer />
{:else if reviewing}
  <!-- A review's page in the browser (ATM-574): the whole window -->
  <div class="review-window" id="review-window">
    <main class="review-window-main" id="app-main"><ReviewsTab /></main>
    {#if dashboard.zoomShell}<ProjectSwitcher />{/if}
    <!-- As every page: the footer under it (ATM-887) -->
    <Footer />
  </div>
{:else}
  <!-- The atm app's sidebar (T-515): the workspace's projects, left of the page -->
  {#if sidebar}<Sidebar />{/if}
  <!-- One layout for every page: the title bar, a main area that takes the rest of the window, the status bar -->
  <Header ownPage={dashboard.route.page === 'project' && (!!taskPage || !!docPage)} />
  <!-- A remote project's page whose machine is away: its last answer, dimmed under what happened (ATM-1039) -->
  <main class="app-main" id="app-main" class:remote-down={dashboard.route.page === 'project' && dashboard.remoteDown}>
    {#if inApp && dashboard.route.page === 'project'}<RemoteStatus />{/if}
    {#if level?.level === 'workspace'}
      <!-- A workspace's level in the zoom shell (ATM-1394): its projects as cards -->
      <WorkspaceLevel workspace={level.workspace} />
    {:else if level}
      <!-- A project's or All projects' level in the zoom shell (ATM-1393): its views as tiles -->
      <ProjectLevel workspace={level.workspace} scope={level.scope} />
    {:else if !dashboard.loaded && dashboard.loader.loadError !== null}
      <!-- Its project not loaded at all: why, in the page's place, between the bars (ATM-1411) -->
      <LoadError />
    {:else if dashboard.route.page === 'project' && taskPage}
      <!-- A task's own page (/projects/<id>/tasks/<key>, ATM-805) -->
      <TaskPage reference={taskPage} />
    {:else if dashboard.route.page === 'project' && docPage}
      <!-- A document's own page (/projects/<id>/documents/<path>, ATM-806): the viewer's parts at the page's width -->
      <div class="document-page" id="document-page">
        <DocumentViewer
          page
          source={documents}
          ref={docPage}
          refresh={documentRefresh}
          docStyle={dashboard.docStyle}
          onback={goBack}
          onclose={goBack}
          onopen={openDocumentPage}
          titleHost={dashboard.zoomShell ? undefined : inTitleBar}
        />
      </div>
    {:else if dashboard.route.page === 'project'}
      <ViewPanel />
    {:else}
      <LandingPage />
    {/if}
  </main>
  {#if dashboard.zoomShell}<ProjectSwitcher />{/if}
  <Footer />
{/if}
<DetailPanel />
<DocumentViewer
  source={documents}
  ref={dashboard.docRef}
  refresh={documentRefresh}
  docStyle={dashboard.docStyle}
  pageHref={docPageHref}
  onback={() => dashboard.documentBack()}
  onclose={() => dashboard.closeDocument()}
  onopen={(ref) => dashboard.openDocument(ref)}
  onopenpage={(e) => docPageHref && followPage(e, docPageHref)}
/>
<WhatsNew />
<AgentsDialog />
{#if inApp}<AddMachineDialog />{/if}
<!-- The quick add (ATM-1173): q on any page -->
<QuickAdd />
<!-- Once, after the update, to someone whose earlier preferences got Show everything (ATM-961) -->
<TryMinimal />

<style>
  .review-window {
    position: fixed;
    inset: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg);
  }
  /* Under the app's title bar, out of the page's side padding (body in app.css): the rest of the window but the status
     bar (24px), which follows it right under, without its top margin, and takes the page's bottom padding (ATM-887) */
  .review-tab-main {
    height: calc(100vh - var(--titlebar-height) - 24px);
    margin: 0 calc(-1 * var(--space-9));
    min-height: 0;
  }
  /* Under the zoom shell the review's head is in its page (ATM-1450), a band right under the crumbs with room of its own
     (Hakan, CR-644) */
  :global(body:has(#crumb-bar)) .review-tab-main {
    height: calc(100vh - var(--titlebar-height) - var(--crumb-bar-height) - 24px);
    padding-top: 0;
  }
  .review-tab-main + :global(.status-bar) {
    margin-top: 0;
  }
  .review-window-main {
    flex: 1;
    min-height: 0;
  }
  /* The browser's footer at the review window's bottom, in it: none of the page's margins */
  .review-window > :global(.site-footer) {
    margin: 0;
  }
  /* A remote project's page whose machine is away (ATM-1039): what it last answered, dimmed; its status as it is */
  .app-main.remote-down > :global(:not(#remote-status)) {
    opacity: 0.55;
  }
  /* A document's own page (ATM-806): the viewer down to the status bar (basis 0, as the boards, T-265), scrolling
     inside it, up to a reading width */
  .document-page {
    flex: 1 1 0;
    display: flex;
    justify-content: center;
    min-height: 320px;
  }
</style>
