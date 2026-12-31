<script lang="ts">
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
  import { keepKeysWithPopups } from '../lib/modal-keys';
  import { afterNavigate, beforeNavigate, goto, replaceState } from '$app/navigation';
  import { page } from '$app/state';
  import App from '../App.svelte';
  import { addressOf, legacyParams, reviewOf } from '../lib/address';
  import { isKeysKey, levelUpTarget, switcherTarget } from '../lib/app-keys';
  import { pageSwitcher } from '../lib/shell/zoom/switcher.svelte';
  import { zoomTo } from '../lib/shell/zoom/zoom';
  import KeysDialog from '../lib/dialogs/KeysDialog.svelte';
  import { pageKeys } from '../lib/reviews/keys';
  import { reviewWindow } from '../lib/reviews/window.svelte';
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
  import { appTabs, tabProject } from '../lib/app-tabs.svelte';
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
  import { markRowsUpgraded, numberedEntry, rowHomes, rowsUpgraded, shownSections } from '../lib/tab-rows';
  import { newTabAddress } from '../lib/new-tab-clicks';
  import AppContextMenu from '../lib/ui/AppContextMenu.svelte';
  import { inBackground, tabActions, wantsNewTab } from '../lib/tab-actions';
  import { hintOf, onMac, watchHeldKeys, type HintTarget } from '../lib/held-keys';
  import { heldHints } from '../lib/held-hints.svelte';
  import { keymap } from '../lib/keymap.svelte';
  import { numberPressed } from '../lib/shortcuts';

  const tabs = tabActions();

  function openInNewTab(e: MouseEvent) {
    if (!inApp || sendExternalLink(e, openUrl) || !wantsNewTab(e)) return;
    const address = newTabAddress(e.target as Element | null, currentAddress());
    if (!address) return;
    e.preventDefault();
    e.stopPropagation();
    tabs.open(address, inBackground(e));
  }
  import { dashboard } from '../lib/state.svelte';
  import { customization } from '../lib/customization.svelte';
  import { featureOn, keysOn, shownProjectTabs } from '../lib/customization';
  import { rememberedTab } from '../lib/project-tabs';

  let { children }: { children: Snippet } = $props();

  useRouter({
    go: (address, { replace, state }) =>
      // eslint-disable-next-line svelte/no-navigation-without-resolve
      void goto(address, { replace, state, reset: false }),
    state: () => page.state as EntryState,
    back: (steps) => history.go(-steps),
  });
  if (inApp) useTabHistory(appTabs);
  if (inApp)
    useElsewhere((address, from) => {
      if (!appTabs.opensElsewhere(from, address, featureOn(customization.value, 'frozen_tabs'))) return false;
      tabs.open(address);
      return true;
    });
  $effect(() => {
    appTabs.strip = dashboard.zoomShell;
  });

  function selectNumberedTab(e: KeyboardEvent) {
    const n = numberPressed(e, keymap.value, 'project_tabs');
    const tab = n === null ? undefined : shownProjectTabs(customization.value)[n - 1];
    if (!tab || !dashboard.onProject) return;
    e.preventDefault();
    runMenuAction({ kind: 'view', id: tab }, dashboard, undefined, tabs);
  }

  let keysOpen = $state(false);
  const reviewing = $derived(dashboard.route.page === 'project' && !!reviewOf(addressOf(page.url)).review);

  function onkeydown(e: KeyboardEvent) {
    if (isKeysKey(e, keymap.value) && !e.defaultPrevented) {
      e.preventDefault();
      keysOpen = true;
      return;
    }
    const up =
      dashboard.zoomShell && !e.defaultPrevented
        ? levelUpTarget(e, keymap.value, currentAddress(), {
            workspaces: dashboard.workspaces,
            projects: dashboard.projects,
          })
        : null;
    const to =
      up ?? (dashboard.zoomShell && !e.defaultPrevented ? switcherTarget(e, keymap.value, pageSwitcher()) : null);
    if (to) {
      e.preventDefault();
      if (up) zoomTo(up, 'out');
      else navigate(to);
      return;
    }
    selectNumbered(e);
  }

  function selectNumbered(e: KeyboardEvent) {
    if (!inApp) return selectNumberedTab(e);
    if (dashboard.zoomShell) return;
    const n = numberPressed(e, keymap.value, 'sidebar_entries');
    if (n === null) return;
    e.preventDefault();
    const sections = shownSections(appTabs.shown, dashboard.sidebarTabLayouts, (t) => tabProject(t.address));
    const entry = numberedEntry(sections, n);
    if (entry) tabs.select(entry.id);
  }

  function mouseBackForward(e: MouseEvent) {
    if (!inApp || (e.button !== 3 && e.button !== 4)) return;
    e.preventDefault();
    if (e.button === 3) goBackInTab();
    else goForwardInTab();
  }

  function settle() {
    const shown = location.pathname + location.search;
    if (legacyParams(location.hash) || addressOf(location) !== shown) navigate(addressOf(location), { replace: true });
  }

  let started = $state(!inApp);
  let startingAt: string | null = null;
  const START_LATEST_MS = 1000;
  let waitedLong = $state(false);
  const DRAWN_LATEST_MS = 5000;
  const SEARCH_PAUSE_MS = 150;
  const TABS_MATCHING_SEARCH_HERE: ReadonlySet<string> = new Set(['graph', 'agents', 'progress']);
  if (inApp) setTimeout(() => (waitedLong = true), DRAWN_LATEST_MS);
  const drawn = $derived(
    started && (!inApp || dashboard.projectsLoaded || dashboard.loader.loadError !== null || waitedLong),
  );

  onMount(() => {
    heldHints.mac = onMac(navigator.userAgent);
    const hintTargets: HintTarget[] = inApp ? ['entries', 'tabs'] : ['tabs'];
    const stopWatchingKeys = watchHeldKeys(
      window,
      (key) => hintOf(key, keymap.value, hintTargets),
      (shown) => (heldHints.shown = shown),
      document,
    );
    settle();
    void customization.load();
    if (!inApp) void dashboard.loader.load();
    if (inApp) {
      void Promise.all([restoredTabs(), sharedPins()]).then(([restored, pins]) => {
        appTabs.perWorkspace = true;
        const back = appTabs.start(addressOf(location), restored, pins);
        appTabs.onPins((workspace, addresses) => void sharePins(workspace, addresses));
        void listenForPins((workspace, addresses) => appTabs.syncPins(workspace, addresses)).catch((e) =>
          console.error('Pinned tabs:', e),
        );
        if (back && back !== currentAddress()) {
          startingAt = back;
          setTimeout(() => (started = true), START_LATEST_MS);
        } else started = true;
        if (back) navigate(back, { replace: true });
        void dashboard.loader.load();
        void listenForLinks(
          (address) => (back ? tabs.open(address) : navigate(address, { replace: true })),
          (address) => tabs.open(address),
        ).catch((e) => console.error('Deep links:', e));
      });
      void listenForMenu((action) => runMenuAction(action, dashboard, undefined, tabs)).catch((e) =>
        console.error('The menu:', e),
      );
    }
    const stopKeepingKeys = keepKeysWithPopups(window);
    return () => {
      stopWatchingKeys();
      stopKeepingKeys();
    };
  });

  $effect(() => {
    if (inApp)
      void reportMenuState(
        menuStateOf(
          dashboard,
          featureOn(customization.value, 'workspaces'),
          shownProjectTabs(customization.value),
          keysOn(customization.value, heldHints.mac),
        ),
      );
  });

  $effect(() => {
    if (inApp && appTabs.tabs.length > 0) void saveTabs({ ...appTabs.kept, open_close_on_quit: !appTabs.strip });
  });

  $effect(() => {
    if (!inApp || !started) return;
    if (appTabs.strip) {
      untrack(() => appTabs.unrow());
      return;
    }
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

  $effect(() => {
    if (!dashboard.live || reviewWindow.following) return;
    void machineLinks.generation;
    return watchChanges(dashboard.workspace, dashboard.projectId, () => void dashboard.loader.reload());
  });

  $effect(() => {
    const text = dashboard.view.query;
    const project = dashboard.projectId;
    void dashboard.loadedAt;
    if (!project) return;
    const scope = { project, collection: dashboard.collection, archive: dashboard.archiveMode === 'kept' };
    const matched = TABS_MATCHING_SEARCH_HERE.has(dashboard.tab);
    const timer = setTimeout(() => void dashboard.search.ask(scope, text, matched), SEARCH_PAUSE_MS);
    return () => clearTimeout(timer);
  });

  const machines = $derived([...new Set(dashboard.remote.map((r) => r.machine))].sort().join(' '));
  $effect(() => {
    if (!inApp || !machines) return;
    void machineLinks.generation;
    return machineLinks.watch(machines.split(' '));
  });

  let leaving: { address: string; state: EntryState } | null = null;
  beforeNavigate(({ type, to, cancel }) => {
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
    if (inApp) appTabs.follow(currentAddress());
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
  {onkeydown}
/>

{#if drawn}
  <App />
  <!-- atm's right-click menus, the app only (ATM-699): the browser keeps its own -->
  {#if inApp}<AppContextMenu />{/if}
  <KeysDialog
    open={keysOpen}
    keymap={keymap.value}
    {inApp}
    pageRows={reviewing ? pageKeys(keymap.value) : []}
    pageName="On a code review"
    onclose={() => (keysOpen = false)}
  />
{/if}
{@render children()}
