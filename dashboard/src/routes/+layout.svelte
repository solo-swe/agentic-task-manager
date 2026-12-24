<script lang="ts">
  // The dashboard's one layout (T-428), around every page (T-429): the app is here, so it stays as it is when the
  // address moves from one page to another, and the pages under it (the route files beside this one) are its
  // addresses, with nothing of their own to show. lib/address.ts reads and writes them; the router's history entries
  // are the dashboard's own (lib/navigation.ts).
  import '../tokens.css';
  import '../app.css';
  import '../themes/default.css';
  import '../themes/nord.css';
  import '../themes/solarized.css';
  import '../themes/catppuccin.css';
  import '../themes/tokyo-night.css';
  import '../themes/ayu.css';
  import '../themes/night-owl.css';
  import '../themes/gruvbox.css';
  import '../themes/noctis.css';
  import '../themes/sublime-material.css';
  import '../themes/high-contrast.css';
  import '../themes/sticky-notes.css';
  import '../themes/hand-drawn.css';
  import '../themes/doc-styles.css';
  import { onMount, untrack, type Snippet } from 'svelte';
  import { afterNavigate, beforeNavigate, goto, replaceState } from '$app/navigation';
  import { page } from '$app/state';
  import App from '../App.svelte';
  import { addressOf, legacyParams } from '../lib/address';
  import { watchChanges } from '../lib/api/changes';
  import { machineLinks } from '../lib/machines/links.svelte';
  import { inApp } from '../lib/api/http';
  import { listenForLinks } from '../lib/api/links';
  import { listenForMenu, reportMenuState } from '../lib/api/menu';
  import {
    listenForPins,
    openUrl,
    reportNeedsYou,
    restoredTabs,
    saveTabs,
    sharedPins,
    sharePins,
  } from '../lib/api/shell';
  import { appTabs } from '../lib/app-tabs.svelte';
  import { sendExternalLink } from '../lib/external-links';
  import { menuStateOf, runMenuAction } from '../lib/menu-actions';
  import {
    arrived,
    back as goBackInTab,
    currentAddress,
    forward as goForwardInTab,
    navigate,
    originOf,
    useElsewhere,
    useRouter,
    useTabHistory,
    type EntryState,
  } from '../lib/navigation';
  import { leavesFrozen, leavesRow } from '../lib/frozen';
  import { markRowsUpgraded, rowHomes, rowsUpgraded } from '../lib/tab-rows';
  import { newTabAddress } from '../lib/new-tab-clicks';
  import AppContextMenu from '../lib/ui/AppContextMenu.svelte';
  import { inBackground, rowNumberOf, tabActions, wantsNewTab } from '../lib/tab-actions';

  const tabs = tabActions();

  /** In the app, before the click reaches what would open it here: an external link opens in the user's browser
   * (T-551: the window opens none itself), any click on it; ⌘-click, Ctrl-click or a middle click on a task or a
   * document opens it in a new tab (T-515) */
  function openInNewTab(e: MouseEvent) {
    if (!inApp || sendExternalLink(e, openUrl) || !wantsNewTab(e)) return;
    const address = newTabAddress(e.target as Element | null, currentAddress());
    if (!address) return;
    e.preventDefault();
    e.stopPropagation();
    // In the background, right of this tab; ⇧⌘ brings it forward (ATM-698)
    tabs.open(address, inBackground(e));
  }
  import { dashboard } from '../lib/state.svelte';
  import { customization } from '../lib/customization.svelte';
  import { featureOn, shownProjectTabs } from '../lib/customization';
  import { rememberedTab } from '../lib/project-tabs';

  let { children }: { children: Snippet } = $props();

  useRouter({
    go: (address, { replace, state }) =>
      // The addresses are lib/address.ts's, paths of this app at the server's root
      // eslint-disable-next-line svelte/no-navigation-without-resolve
      void goto(address, { replace, state, reset: false }),
    state: () => page.state as EntryState,
    back: (steps) => history.go(-steps),
  });
  // In the app each title-bar tab has its own history (ATM-694): navigate, Back and Forward go through it
  if (inApp) useTabHistory(appTabs);
  // A frozen tab (ATM-890) stays as it is: a step out of it opens in a new tab, shown
  if (inApp)
    useElsewhere((address, from) => {
      // A Projects row (ATM-904) keeps its project's tabs: a step out of them opens a new tab. Its own rule, not a
      // frozen tab's: Frozen tabs off (ATM-1153) changes nothing here
      if (appTabs.current?.home !== undefined) {
        if (!leavesRow(from, address)) return false;
        tabs.open(address);
        return true;
      }
      // Only the page decides (lib/frozen.ts, CR-269); with Frozen tabs off (ATM-1153), every tab is live
      if (!featureOn(customization.value, 'frozen_tabs')) return false;
      if (!appTabs.current?.frozen || !leavesFrozen(from, address)) return false;
      tabs.open(address);
      return true;
    });

  /** In the app, ⌘1 to ⌘9 (Ctrl elsewhere) select the sidebar's Projects rows (ATM-961), wherever the focus is */
  function selectRow(e: KeyboardEvent) {
    const n = inApp ? rowNumberOf(e) : null;
    if (n === null) return;
    e.preventDefault();
    tabs.selectRow(n);
  }

  /** In the app, the mouse's back and forward buttons walk the active tab's history (the page's own is one entry) */
  function mouseBackForward(e: MouseEvent) {
    if (!inApp || (e.button !== 3 && e.button !== 4)) return;
    e.preventDefault();
    if (e.button === 3) goBackInTab();
    else goForwardInTab();
  }

  /** An old link (#project=…&view=…), or an address written another way, becomes the page's own address */
  function settle() {
    const shown = location.pathname + location.search;
    if (legacyParams(location.hash) || addressOf(location) !== shown) navigate(addressOf(location), { replace: true });
  }

  /** In the app, whether the address of the tab the window starts on is in: until then nothing is drawn or loaded, so
   * the window's own address (the app's root) is never shown before it (ATM-776) */
  let started = $state(!inApp);
  /** The address the app starts on, until the router is there: the page (`page.url`) names it only then */
  let startingAt: string | null = null;
  /** Never a blank window: drawn after this long even if the router's arrival was missed */
  const START_LATEST_MS = 1000;
  /** atm hasn't answered by now: the page is drawn anyway, as it is, rather than an empty window */
  let waitedLong = $state(false);
  const DRAWN_LATEST_MS = 5000;
  /** How long the search's text rests before atm is asked: a search a word, not one a key stroke */
  const SEARCH_PAUSE_MS = 150;
  if (inApp) setTimeout(() => (waitedLong = true), DRAWN_LATEST_MS);
  /** In the app, the page is drawn once it knows what to show (ATM-776): at the tab's address, with the projects listed
   * (kept from the last start, or atm's first answer), so no tab is named by a project's ID and no page is a guess;
   * or when the load failed, to say so */
  const drawn = $derived(
    started && (!inApp || dashboard.projectsLoaded || dashboard.loader.loadError !== null || waitedLong),
  );

  onMount(() => {
    settle();
    // The user's customization (ATM-903): atm's, over the page's copy it started with
    void customization.load();
    if (!inApp) void dashboard.loader.load();
    // In the atm app: the window's tabs, from the page shown (T-514); its atm:// links open their page, the one it was
    // started with here, later ones in a new tab (T-459); its menu's items do what their controls do (T-512)
    if (inApp) {
      // As the app starts, the window's tabs as they were when it last quit (T-518): the active one is shown, and a
      // link the app was started with opens in a new tab of them
      void Promise.all([restoredTabs(), sharedPins()]).then(([restored, pins]) => {
        appTabs.perWorkspace = true;
        const back = appTabs.start(addressOf(location), restored, pins);
        // Pinned tabs are the workspace's, shared by the app's windows (ATM-842): a change here is told to the app, one
        // made in another window comes here
        appTabs.onPins((workspace, addresses) => void sharePins(workspace, addresses));
        void listenForPins((workspace, addresses) => appTabs.syncPins(workspace, addresses)).catch((e) =>
          console.error('Pinned tabs:', e),
        );
        // Drawn once the router is at the active tab's address (afterNavigate), so the root's page never shows first
        if (back && back !== currentAddress()) {
          startingAt = back;
          setTimeout(() => (started = true), START_LATEST_MS);
        } else started = true;
        if (back) navigate(back, { replace: true });
        // The first load, at the active tab's address (navigate writes it at once): a page that needs its route
        // settled (a review) shows at once, not after a load of the root and a second one for it
        void dashboard.loader.load();
        void listenForLinks(
          // The link the app was started with is where its first tab starts (ATM-694: no Back to the app's root)
          (address) => (back ? tabs.open(address) : navigate(address, { replace: true })),
          (address) => tabs.open(address),
        ).catch((e) => console.error('Deep links:', e));
      });
      void listenForMenu((action) => runMenuAction(action, dashboard, undefined, tabs)).catch((e) =>
        console.error('The menu:', e),
      );
    }
  });

  // In the atm app, what the menu shows checked follows the page (T-512), its Workspaces menu the feature (ATM-964)
  $effect(() => {
    if (inApp) void reportMenuState(menuStateOf(dashboard, featureOn(customization.value, 'workspaces')));
  });

  // In the atm app, the window's tabs are kept for the next start as they change (T-518): the open ones close when the
  // app quits, the pinned ones come back (ATM-808)
  $effect(() => {
    if (inApp && appTabs.tabs.length > 0) void saveTabs({ ...appTabs.kept, open_close_on_quit: true });
  });

  // The sidebar's Projects rows (ATM-904): the workspace's projects, in its order, as its list says once it is in (not
  // the last workspace's, between a switch and the new list). The first time in a workspace, its tabs from an earlier
  // version become its rows (ATM-961, docs/ui-simplification-design.md §7)
  $effect(() => {
    if (!inApp || !started) return;
    const workspace = dashboard.listedIn;
    if (workspace === null) return;
    const homes = rowHomes(dashboard.projects);
    const to = untrack(() => {
      const upgrade = !rowsUpgraded(workspace);
      const shown = shownProjectTabs(customization.value);
      const answer = appTabs.syncRows(workspace, homes, upgrade, (home) => rememberedTab(home, shown));
      if (upgrade) markRowsUpgraded(workspace);
      return answer;
    });
    if (to) navigate(to, { replace: true });
  });

  // In the atm app, what needs the user: the workspace's count on the app's icon and a notification when it goes up,
  // each unless Settings turns it off (T-518, T-520), of the kinds and scope Settings chose (ATM-1094). Told again
  // whenever the workspace's projects or that choice change; the app reads the counts itself
  $effect(() => {
    if (!inApp || !dashboard.projectsLoaded) return;
    void dashboard.projects;
    void reportNeedsYou(
      dashboard.workspace,
      { ...dashboard.needsYouChoice },
      dashboard.needsYouBadge,
      dashboard.needsYouNotify,
    );
  });

  // The page reacts to changes (T-506, in the browser ATM-1213): atm says when the workspace's list or the open
  // project's data changed, and the page reloads them (a workspace switch or another project ends these subscriptions
  // and makes new ones). In the app, a change its watcher missed shows when the window regains focus; the browser's
  // long poll asks again at least every 25 seconds, which catches one there.
  $effect(() => {
    if (!dashboard.live) return;
    // A remote project's on its machine's connection: Retry now's new one subscribes again (ATM-1039)
    void machineLinks.generation;
    return watchChanges(dashboard.workspace, dashboard.projectId, () => void dashboard.loader.reload());
  });

  // The search (ATM-1214): asked of atm a moment after its text stops changing, and again as the project's data is
  // loaded again, so what it found follows the tasks
  $effect(() => {
    const text = dashboard.view.query;
    const project = dashboard.projectId;
    void dashboard.loadedAt;
    if (!project) return;
    // The archive's too where one is kept: the views that read the archive find its tasks
    const scope = { project, collection: dashboard.collection, archive: dashboard.archiveMode === 'kept' };
    const timer = setTimeout(() => void dashboard.search.ask(scope, text), SEARCH_PAUSE_MS);
    return () => clearTimeout(timer);
  });

  // In the atm app, the connections of the machines the workspace's remote projects are on (ATM-1039), watched while
  // the workspace lists them, for the pages to show their state
  const machines = $derived([...new Set(dashboard.remote.map((r) => r.machine))].sort().join(' '));
  $effect(() => {
    if (!inApp || !machines) return;
    void machineLinks.generation;
    return machineLinks.watch(machines.split(' '));
  });

  // A link the router followed itself (an anchor's plain click) pushed an entry: it remembers the address it was
  // reached from, as navigate's entries do (ATM-686)
  let leaving: { address: string; state: EntryState } | null = null;
  beforeNavigate(({ type, to, cancel }) => {
    // In the app, a link the router would follow itself is a step in the tab's history instead (ATM-694): the page's
    // own history stays one entry deep
    if (inApp && type === 'link' && to?.url && to.url.origin === location.origin) {
      cancel();
      navigate(addressOf(to.url));
      return;
    }
    leaving = type === 'link' ? { address: currentAddress(), state: page.state as EntryState } : null;
  });

  afterNavigate(({ type }) => {
    arrived();
    if (startingAt !== null && currentAddress() === startingAt) {
      startingAt = null;
      started = true;
    }
    if (type === 'link' && leaving && leaving.address !== currentAddress() && !(page.state as EntryState).atmFrom)
      replaceState('', { ...page.state, ...originOf(currentAddress(), leaving.address, leaving.state) });
    leaving = null;
    // The active tab shows where the page is now (T-514)
    if (inApp) appTabs.follow(currentAddress());
    // The first page is the app's start, which loads it
    if (type !== 'enter') dashboard.onNavigate();
  });
</script>

<!-- An old link typed over the page's address: its page, in place -->
<svelte:window
  onhashchange={() => legacyParams(location.hash) && settle()}
  onfocus={() => inApp && void dashboard.loader.reload()}
  onclickcapture={openInNewTab}
  onauxclickcapture={openInNewTab}
  onmouseup={mouseBackForward}
  onkeydown={selectRow}
/>

{#if drawn}
  <App />
  <!-- atm's right-click menus, the app only (ATM-699): the browser keeps its own -->
  {#if inApp}<AppContextMenu />{/if}
{/if}
{@render children()}
