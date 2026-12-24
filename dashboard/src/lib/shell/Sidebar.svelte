<script lang="ts">
  // The atm app's sidebar in the tab-focused layout (ATM-807, docs/tab-focused-layout-design.md §5.1): the window's
  // tabs, after Arc's. From the top: the window's controls (Back and Forward, the sidebar button), the Projects rows
  // (ATM-904, docs/ui-simplification-design.md §3.1: the workspace's projects in its order, then All Projects, each a
  // tab that is always there; dragged, or ⌥↑ ⌥↓, to reorder), New Tab, the Pinned tabs, a line, the Open ones. A row is a tab: its page's icon and title, its project's color at its left edge, the
  // page's badge, × on hover; a click shows it, a drag moves it within its section or into the other, a right-click has
  // its menu (Pin or Unpin among it; ui/AppContextMenu). Pinned takes at most half the height, then scrolls itself; Open
  // scrolls in the rest. At its bottom, with the Workspaces feature on (ATM-964), the workspaces' switcher (ATM-843);
  // a two-finger swipe sideways on it switches
  // too. Hidden, it leaves a rail of the tabs' icons (ATM-771), the workspace's mark at its bottom: pointing at it shows
  // the sidebar over the page. Its edge resizes it, kept in the preferences, as is whether it is shown.
  import { onMount } from 'svelte';
  import { appShell, onBarMouseDown, type AppShell } from '../api/shell';
  import { ALL_PROJECTS_ROW, appTabs, tabProject, type AppTab } from '../app-tabs.svelte';
  import { moveProject, moveRemoteProject } from '../api/workspace-changes';
  import {
    dropsInGroup,
    groupStep,
    machineHeader,
    moveGroupOf,
    rowDrop,
    wholeSources,
    withoutMachine,
  } from '../row-groups';
  import type { ProjectEntry } from '../load';
  import ProjectLogo from '../ui/ProjectLogo.svelte';
  import { scopeName, tabTitle, type ProjectNaming } from '../places';
  import { groupedDrop, groupedOrder, groupedTitle, rowLabel, tabNaming } from '../sidebar-look';
  import { remoteHome } from '../api/remote';
  import { getPref, setPref } from '../prefs';
  import { projectColor, projectColors } from '../project-colors';
  import { monogram } from '../projects';
  import { dashboard } from '../state.svelte';
  import { tabActions } from '../tab-actions';
  import { rowBadge, tabBadge, tabSections } from '../tab-rows';
  import { tabCard, type CardSources, type TabCard } from '../tab-cards';
  import { taskCards } from '../task-cards.svelte';
  import { knownDocumentTitle } from '../known-documents.svelte';
  import { knownReview } from '../reviews/known.svelte';
  import { featureOn, firstProjectTab } from '../customization';
  import { customization } from '../customization.svelte';
  import { TAB_ID_PREFIX } from '../context-menus';
  import Icon from '../ui/Icon.svelte';
  import WorkspaceMark, { workspaceName } from '../ui/WorkspaceMark.svelte';
  import { neighbor, Swipe } from '../workspaces/switcher';
  import WorkspaceSwitcher from '../workspaces/WorkspaceSwitcher.svelte';
  import HistoryArrows from './HistoryArrows.svelte';
  import SidebarToggle from './SidebarToggle.svelte';

  const MIN = 180;
  const MAX = 420;
  /** The rail's width, while the sidebar is hidden (ATM-771) */
  const RAIL = 44;
  const tabs = tabActions();

  let width = $state(Math.min(MAX, Math.max(MIN, getPref('sidebarWidth', 240))));

  // Hidden, the sidebar is a rail of icons (ATM-771): the pointer over it, or the keyboard's focus in it, shows the
  // whole sidebar over the page until both have left it; nothing is kept
  let hovering = $state(false);
  let focused = $state(false);
  // The pointer shows it once it rests on the rail a moment, so a quick click on a rail icon shows that tab rather than
  // landing on the sidebar shown over it
  const HOVER_DELAY = 250;
  let hoverTimer: ReturnType<typeof setTimeout> | undefined;
  function onzoneenter() {
    if (dashboard.sidebarOpen || hovering) return;
    clearTimeout(hoverTimer);
    hoverTimer = setTimeout(() => (hovering = true), HOVER_DELAY);
  }
  function onzoneleave() {
    clearTimeout(hoverTimer);
    hovering = false;
  }
  onMount(() => () => clearTimeout(hoverTimer));
  function onzonepointerdown() {
    byPointer = true;
    if (!hovering) clearTimeout(hoverTimer);
  }
  const peeking = $derived(!dashboard.sidebarOpen && (hovering || focused));
  // One scroll position (ATM-893): the sidebar shown over the rail opens scrolled as the rail is, and leaves the rail
  // scrolled as it was
  let railEl = $state<HTMLElement>();
  let sidebarEl = $state<HTMLElement>();
  const scrolled = (nav: HTMLElement) => [
    nav.querySelector<HTMLElement>('.app-sidebar-section.projects'),
    nav.querySelector<HTMLElement>('.app-sidebar-section.pinned'),
    nav.querySelector<HTMLElement>('.app-sidebar-section:not(.pinned, .projects)'),
  ];
  function copyScroll(from: HTMLElement, to: HTMLElement) {
    const [a, b] = [scrolled(from), scrolled(to)];
    a.forEach((section, at) => {
      if (section && b[at]) b[at].scrollTop = section.scrollTop;
    });
  }
  $effect(() => {
    if (!peeking || !railEl || !sidebarEl) return;
    const [rail, sidebar] = [railEl, sidebarEl];
    copyScroll(rail, sidebar);
    // Back, while the sidebar is still there to read (a removed one reads as at its top)
    return () => {
      if (sidebar.isConnected) copyScroll(sidebar, rail);
    };
  });
  // A focus a click gives isn't the keyboard's: it would hold the sidebar shown after the pointer left
  let byPointer = false;
  function onfocusin() {
    if (!byPointer) focused = true;
    byPointer = false;
  }
  function onfocusout(e: FocusEvent) {
    const to = e.relatedTarget as Node | null;
    if (!to || !(e.currentTarget as HTMLElement).contains(to)) focused = false;
  }
  function onzonekeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && peeking) {
      focused = false;
      hovering = false;
      (document.activeElement as HTMLElement | null)?.blur();
    }
  }

  // The workspace's tabs, as the window shows them (ATM-842)
  const sections = $derived(tabSections(appTabs.shown));
  /** Whether the rows' badges count the inbox's questions: with the Inbox on (ATM-964) */
  const inboxOn = $derived(featureOn(customization.value, 'inbox'));
  // What the project rows count as waiting for you, as Settings chose; none while it leaves the count off them
  // (ATM-1094)
  const rowChoice = $derived(dashboard.needsYouTab ? dashboard.needsYouChoice : null);
  /** Whether the workspaces show at its foot, and a swipe switches them: with the Workspaces feature on (ATM-964) */
  const workspacesOn = $derived(featureOn(customization.value, 'workspaces'));
  // Settings ▸ Features ▸ Frozen tabs (ATM-1153): off, no snowflake, and a tab frozen before shows as live
  const frozenOn = $derived(featureOn(customization.value, 'frozen_tabs'));
  const currentWorkspace = $derived(
    dashboard.workspaces.find((w) => w.id === dashboard.workspace) ?? { id: dashboard.workspace, projects: 0 },
  );

  // A two-finger swipe sideways on the sidebar switches to the next workspace or the one before (ATM-843), once per
  // swipe, not past either end
  const swipe = new Swipe();
  function onwheel(e: WheelEvent) {
    if (!workspacesOn) return;
    const step = swipe.push(e.deltaX, e.deltaY, e.timeStamp);
    if (!step) return;
    const to = neighbor(
      dashboard.workspaces.map((w) => w.id),
      dashboard.workspace,
      step,
    );
    if (to) dashboard.openWorkspace(to);
  }
  // Each project's color, as All projects' board gives it (ATM-795): the mark at a row's left edge
  const colors = $derived(
    projectColors(
      dashboard.projects.map((p) => p.id),
      dashboard.projectColorPicks,
    ),
  );

  /** How a row names a project: its key, else its name as its page titles it (as the strip's tabs, T-525) */
  function naming(id: string): ProjectNaming | undefined {
    const listed = dashboard.projects.find((p) => p.id === id);
    const machine = remoteHome(id)?.machineName;
    return listed ? { key: listed.summary?.key, name: dashboard.nameOf(id) ?? listed.name, machine } : undefined;
  }
  /** How a tab names its project, as Settings ▸ Sidebar asks (ATM-1091) */
  const tabNamingOf = (id: string) => tabNaming(naming(id), dashboard.sidebarProjectName);
  const shownOf = (tab: AppTab) => tabTitle(tab.address, tabNamingOf, firstProjectTab(customization.value));

  // Settings ▸ Sidebar's tab layouts, one for Pinned and one for Open (ATM-1091, ATM-1151): grouped, a section's tabs
  // are under a header per project, in the order of their project's first tab, each titled without its project
  const pinnedGrouped = $derived(dashboard.sidebarTabLayouts.pinned === 'grouped');
  const openGrouped = $derived(dashboard.sidebarTabLayouts.open === 'grouped');
  const groupedIn = (pinned: boolean) => (pinned ? pinnedGrouped : openGrouped);
  const projectOfTab = (tab: AppTab) => tabProject(tab.address);
  const pinnedShown = $derived(pinnedGrouped ? groupedOrder(sections.pinned, projectOfTab) : sections.pinned);
  const openShown = $derived(openGrouped ? groupedOrder(sections.open, projectOfTab) : sections.open);
  /** A group's header: its project's name as the rows give it, `Other` over the tabs of none (All Projects', Settings) */
  function groupName(id: string | null): string {
    if (id === null) return 'Other';
    const listed = dashboard.projects.find((p) => p.id === id);
    return listed
      ? rowLabel(listed.summary?.key, dashboard.nameOf(id) ?? listed.name, dashboard.sidebarProjectName)
      : id;
  }
  /** The header over the tab at `index` of Pinned's (`pinned`) or Open's `list`, when grouped: at its group's first
   * tab; none otherwise */
  function groupHeaderAt(
    list: AppTab[],
    index: number,
    pinned: boolean,
  ): { project: string | null; name: string } | null {
    const project = projectOfTab(list[index]);
    if (!groupedIn(pinned) || (index > 0 && projectOfTab(list[index - 1]) === project)) return null;
    return { project, name: groupName(project) };
  }
  /** A tab's title where it is shown, in Pinned (`pinned`) or Open: grouped, under its project's header, without the
   * project it starts with; a tab of no project keeps its whole title (`All - Overview`) */
  function shownTitle(tab: AppTab, pinned: boolean): string {
    const title = shownOf(tab).title;
    const id = projectOfTab(tab);
    return groupedIn(pinned) && id !== null ? groupedTitle(title, scopeName(id, tabNamingOf(id))) : title;
  }
  // Settings ▸ Sidebar's tab size (ATM-1110): as cards, a tab says under its id line the title of what it shows and
  // its status, from what the page has of its project (lib/tab-cards.ts); one it has nothing of stays one line
  const cardSources: CardSources = {
    // atm's answer for the task (ATM-1239), labeled by its project's vocabulary; none for a project not loaded
    task: (project, ref) => {
      const vocab = dashboard.cardVocab(project);
      return vocab ? taskCards.of(project, ref, vocab, dashboard.loadedAt) : null;
    },
    review: knownReview,
    document: knownDocumentTitle,
  };
  const cardOf = (tab: AppTab): TabCard | null =>
    dashboard.sidebarTabSize === 'card' ? tabCard(tab.address, cardSources) : null;
  /** The project a tab shows when the workspace shown doesn't list it (a link followed from another workspace's
   * project, ATM-845): its row shows the project's own mark, and its right-click offers to add it */
  function foreignOf(tab: AppTab): string | null {
    const id = tabProject(tab.address);
    return id !== null && dashboard.projectsLoaded && !dashboard.projects.some((p) => p.id === id) ? id : null;
  }
  /** A tab's project color at its left edge, with Settings ▸ Sidebar's color stripe on (ATM-1091) */
  function colorOf(tab: AppTab): string | undefined {
    if (!dashboard.sidebarStripe) return undefined;
    const id = tabProject(tab.address);
    const index = id === null ? undefined : colors.get(id);
    return index === undefined ? undefined : projectColor(index);
  }

  /** The project a row is the row of; none for All Projects, or one no longer listed */
  const rowProject = (tab: AppTab): ProjectEntry | undefined => dashboard.projects.find((p) => p.id === tab.home);
  /** A row's name (docs/ui-simplification-design.md §3.1): `ATM · Agentic Task Manager`, the key first when it has one */
  function rowName(tab: AppTab): string {
    if (tab.home === ALL_PROJECTS_ROW) return 'All Projects';
    const project = rowProject(tab);
    if (!project) return tab.home ?? '';
    const listed = dashboard.nameOf(project.id) ?? project.name;
    // Under its machine's header (ATM-1092), a remote project's name doesn't repeat the machine
    const machine = remoteHome(project.id)?.machineName;
    const name = machine ? withoutMachine(listed, machine) : listed;
    return rowLabel(project.summary?.key, name, dashboard.sidebarProjectName);
  }
  /** The projects' rows, All Projects left out: those that move */
  const projectRows = $derived(sections.rows.filter((t) => t.home !== ALL_PROJECTS_ROW));
  /** Their projects, in the rows' order */
  const rowIds = $derived(projectRows.map((t) => t.home ?? ''));
  /** Which rows a row moves among (ATM-1092): the local ones, or its machine workspace's; none for All Projects and
   * the rows of all of a machine workspace's. Asked when needed, as the remote projects' homes are set with the list */
  const groupOf = () => moveGroupOf(remoteHome, wholeSources(dashboard.remote));
  /** What a move said, for a screen reader (the section's live region) */
  let announced = $state('');

  /** Row `tab`'s project before row `before`'s project (last of its group for none), in the workspace's own order:
   * atm keeps it, a remote project's within its machine's group, and the rows follow the list it gives (the layout's
   * sync) */
  async function moveRow(tab: AppTab, before: string | null) {
    if (tab.home === undefined || tab.home === ALL_PROJECTS_ROW) return;
    const home = remoteHome(tab.home);
    const result = home
      ? await moveRemoteProject(
          dashboard.workspace,
          home,
          before === null ? null : (remoteHome(before)?.project ?? before),
        )
      : await moveProject(dashboard.workspace, tab.home, before);
    if (!result.ok) {
      dashboard.workspaceNotice = result.message;
      return;
    }
    const next = before === null ? undefined : projectRows.find((t) => t.home === before);
    announced = next ? `${rowName(tab)} moved before ${rowName(next)}` : `${rowName(tab)} moved to the end`;
    await dashboard.loader.reload();
  }
  /** ⌥↑ and ⌥↓ on a row move it a place up or down */
  function onrowkeydown(e: KeyboardEvent, tab: AppTab) {
    if (!e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') || tab.home === undefined) return;
    e.preventDefault();
    const to = groupStep(rowIds, tab.home, e.key === 'ArrowUp' ? -1 : 1, groupOf());
    if (to) void moveRow(tab, to.before);
  }

  // Whether macOS's traffic lights sit over its top strip (they are at the window's left end)
  let shell = $state<AppShell | null>(null);
  onMount(() => {
    void appShell().then((s) => (shell = s));
  });

  // The page leaves room for it: the title bar and the page shift by its width (app.css, --sidebar-offset); hidden, the
  // page leaves the rail's (--sidebar-rail), which is under the title bar, so the bar keeps the window's width. Shown
  // over the page from the rail, it takes no more room
  $effect(() => {
    const style = document.documentElement.style;
    style.setProperty('--sidebar-offset', dashboard.sidebarOpen ? `${width}px` : '0px');
    style.setProperty('--sidebar-rail', dashboard.sidebarOpen ? '0px' : `${RAIL}px`);
    return () => {
      style.removeProperty('--sidebar-offset');
      style.removeProperty('--sidebar-rail');
    };
  });

  /** A middle click closes the tab, as in a browser's strip */
  function onrowauxclick(e: MouseEvent, tab: AppTab) {
    if (e.button !== 1) return;
    e.preventDefault();
    tabs.close(tab.id);
  }

  // Dragging a row (CR-214): within its section, or into the other (pinning or unpinning it), with the pointer, as the
  // strip's tabs are (T-532): WebKit, the app's webview, never starts HTML5 drag and drop from a button, and the
  // window's own drop handling shows a copy cursor over it. Over a row's upper half, it lands before that row; over its
  // lower half, after it; over a section's free space, at its end
  const THRESHOLD = 5;
  let press: { id: string; y: number; pointer: number } | null = null;
  let dragged = $state<string | null>(null);
  /** Where a dragged row would land: in Projects (`rows`, a project's row among the projects' only), Pinned or Open */
  type DropTarget = { section: 'rows' | 'pinned' | 'open'; at: number };
  let over = $state<DropTarget | null>(null);
  /** A drag just ended: the click the browser may send after it isn't a select */
  let justDragged = false;

  /** Where row `id` dropped at the point (`x`, `y`) would go, or none outside the sections it can go to: a project's
   * row among the projects' rows, a tab in Pinned or Open */
  function targetAt(id: string, x: number, y: number): DropTarget | null {
    const hit = document.elementFromPoint(x, y);
    const sectionEl = hit?.closest<HTMLElement>('.app-sidebar-section');
    if (!sectionEl) return null;
    const section =
      sectionEl.id === 'app-sidebar-projects' ? 'rows' : sectionEl.id === 'app-sidebar-pinned' ? 'pinned' : 'open';
    if ((section === 'rows') !== projectRows.some((t) => t.id === id)) return null;
    const list = section === 'rows' ? projectRows : section === 'pinned' ? pinnedShown : openShown;
    const rowEl = hit?.closest<HTMLElement>('.app-sidebar-tab');
    const index = rowEl ? list.findIndex((t) => t.id === rowEl.dataset.tab) : -1;
    const box = rowEl?.getBoundingClientRect();
    const at = !box || index < 0 ? list.length : index + (y > box.top + box.height / 2 ? 1 : 0);
    if (section !== 'rows')
      return !groupedIn(section === 'pinned') || groupedPlace(id, section === 'pinned', at) !== null
        ? { section, at }
        : null;
    // A project's row lands only within its group (ATM-1092)
    const home = projectRows.find((t) => t.id === id)?.home ?? '';
    return dropsInGroup(rowIds, home, at, groupOf()) ? { section, at } : null;
  }

  // A press follows the pointer on the window until it is let go: wherever the pointer goes, over a row, a section's
  // free space or out of the sidebar
  function onrowpointerdown(e: PointerEvent, tab: AppTab) {
    if (e.button !== 0) return;
    justDragged = false;
    press = { id: tab.id, y: e.clientY, pointer: e.pointerId };
    window.addEventListener('pointermove', onrowpointermove);
    window.addEventListener('pointerup', onrowpointerup);
    window.addEventListener('pointercancel', onrowpointerup);
  }
  onMount(() => () => stopFollowing());
  function stopFollowing() {
    window.removeEventListener('pointermove', onrowpointermove);
    window.removeEventListener('pointerup', onrowpointerup);
    window.removeEventListener('pointercancel', onrowpointerup);
  }
  function onrowpointermove(e: PointerEvent) {
    if (!press || e.pointerId !== press.pointer) return;
    if (dragged === null && Math.abs(e.clientY - press.y) < THRESHOLD) return;
    dragged = press.id;
    over = targetAt(press.id, e.clientX, e.clientY);
  }
  function onrowpointerup(e: PointerEvent) {
    if (!press || e.pointerId !== press.pointer) return;
    stopFollowing();
    const id = dragged;
    const target = over;
    press = null;
    dragged = null;
    over = null;
    if (id === null) return;
    justDragged = true;
    if (!target) return;
    if (target.section === 'rows') {
      // Before the row it lands above in its group, itself aside, or last of its group; nowhere new, no move
      const tab = projectRows.find((t) => t.id === id);
      const to = tab?.home === undefined ? null : rowDrop(rowIds, tab.home, target.at, groupOf());
      if (tab && to) void moveRow(tab, to.before);
      return;
    }
    const pinned = target.section === 'pinned';
    if (groupedIn(pinned)) {
      const to = groupedPlace(id, pinned, target.at);
      if (to !== null) tabs.place(id, pinned, to);
      return;
    }
    const list = pinned ? sections.pinned : sections.open;
    const from = list.findIndex((t) => t.id === id);
    // Within its own section, a row moved down leaves a gap above where it lands
    tabs.place(id, pinned, from >= 0 && from < target.at ? target.at - 1 : target.at);
  }
  /** Where tab `id` dropped at `at` in grouped Pinned or Open goes among that section's other tabs: within its
   * project's group there, between groups when it has none; none inside another project's group (ATM-1091) */
  function groupedPlace(id: string, pinned: boolean, at: number): number | null {
    const tab = [...sections.pinned, ...sections.open].find((t) => t.id === id);
    if (!tab) return null;
    return groupedDrop(
      pinned ? sections.pinned : sections.open,
      pinned ? pinnedShown : openShown,
      tab,
      at,
      projectOfTab,
    );
  }
  function onrowclick(tab: AppTab) {
    if (justDragged) {
      justDragged = false;
      return;
    }
    tabs.select(tab.id);
  }

  // The edge: dragged, or the arrows with it focused, resizes the sidebar
  function resize(to: number) {
    width = Math.min(MAX, Math.max(MIN, Math.round(to)));
    setPref('sidebarWidth', width);
  }
  function onpointerdown(e: PointerEvent) {
    const edge = e.currentTarget as HTMLElement;
    edge.setPointerCapture(e.pointerId);
    const move = (m: PointerEvent) => resize(m.clientX);
    const up = () => {
      edge.removeEventListener('pointermove', move);
      edge.removeEventListener('pointerup', up);
    };
    edge.addEventListener('pointermove', move);
    edge.addEventListener('pointerup', up);
  }
  function onkeydown(e: KeyboardEvent) {
    const step = e.key === 'ArrowLeft' ? -16 : e.key === 'ArrowRight' ? 16 : 0;
    if (step) {
      e.preventDefault();
      resize(width + step);
    }
  }
</script>

<!-- A section of rows: Pinned or Open, a tab list each -->
{#snippet section(list: AppTab[], pinned: boolean, label: string, id: string)}
  {@const which = pinned ? 'pinned' : 'open'}
  <div
    class="app-sidebar-section"
    class:pinned
    class:drop-end={over?.section === which && over.at === list.length}
    {id}
    role="tablist"
    aria-label={label}
    aria-orientation="vertical"
    tabindex="-1"
  >
    {#each list as tab, index (tab.id)}
      {@const shown = shownOf(tab)}
      {@const title = shownTitle(tab, pinned)}
      {@const badge = tabBadge(tab.address, dashboard.projects)}
      {@const color = colorOf(tab)}
      {@const foreign = foreignOf(tab)}
      {@const active = tab.id === appTabs.active}
      {@const header = groupHeaderAt(list, index, pinned)}
      {@const card = cardOf(tab)}
      {#if header}
        <!-- A project's tabs under its name (ATM-1091); a screen reader hears the project in each tab's name -->
        {@render groupHeader(header)}
      {/if}
      <div
        class="app-sidebar-tab"
        class:card={!!card}
        class:current={active}
        class:dragging={dragged === tab.id}
        class:drop-before={over?.section === which && over.at === index}
        data-tab={tab.id}
        data-address={tab.address}
        title={shown.title}
        role="presentation"
        style:--project-color={color}
      >
        <!-- The tab itself, over the whole row (Enter and Space show it, as a button's click), named by its title; the
             right-click menu finds it by its ID, as the strip's -->
        <button
          class="app-sidebar-tab-select"
          id="{TAB_ID_PREFIX}{tab.id}"
          role="tab"
          aria-selected={active}
          aria-labelledby="{TAB_ID_PREFIX}{tab.id}-label"
          aria-describedby={card ? `${TAB_ID_PREFIX}${tab.id}-card` : undefined}
          tabindex={active ? 0 : -1}
          onclick={() => onrowclick(tab)}
          onauxclick={(e) => onrowauxclick(e, tab)}
          onpointerdown={(e) => onrowpointerdown(e, tab)}
        ></button>
        {#if color}<span class="app-sidebar-tab-mark" aria-hidden="true"></span>{/if}
        {#if foreign}
          <span
            class="app-sidebar-foreign"
            title="{foreign} isn’t in {workspaceName(currentWorkspace)}: right-click to add it"
            >{monogram(foreign)}</span
          >
        {:else}
          <span class="app-sidebar-icon"><Icon name={shown.icon} size={16} /></span>
        {/if}
        <span class="app-sidebar-name" id="{TAB_ID_PREFIX}{tab.id}-label"
          >{title}{#if title !== shown.title}<span class="visually-hidden">, {groupName(projectOfTab(tab))}</span
            >{/if}</span
        >
        {#if badge}<span class="app-sidebar-badge" title="{badge} waiting for you">{badge}</span>{/if}
        {#if card}
          <!-- A card (ATM-1110): its status under the page's icon, the title of what it shows under its id -->
          {#if card.status}
            <span class="app-sidebar-card-status" style:color={card.status.color} title={card.status.label}
              ><Icon name={card.status.icon} size={14} /></span
            >
          {/if}
          <span class="app-sidebar-card-title" id="{TAB_ID_PREFIX}{tab.id}-card"
            >{card.title}{#if card.status}<span class="visually-hidden">, {card.status.label}</span>{/if}</span
          >
        {/if}
        <!-- Pin or unpin it (ATM-1152), as its menu's Pin and Unpin do. Shown on hover, as the snowflake -->
        <button
          class="app-sidebar-tab-pin"
          aria-label={tab.pinned ? `Unpin ${shown.title}` : `Pin ${shown.title}`}
          title={tab.pinned ? 'Unpin' : 'Pin'}
          tabindex="-1"
          onclick={(e) => {
            e.stopPropagation();
            tabs.place(tab.id, !tab.pinned);
          }}><Icon name={tab.pinned ? 'pin-off' : 'pin'} size={13} /></button
        >
        <!-- Frozen (ATM-890): its links open in new tabs. Shown on hover, and kept while frozen; with Frozen tabs on
             only (ATM-1153) -->
        {#if frozenOn}
          <button
            class="app-sidebar-tab-freeze"
            class:on={!!tab.frozen}
            aria-label={tab.frozen ? `Unfreeze ${shown.title}` : `Freeze ${shown.title}`}
            aria-pressed={!!tab.frozen}
            title={tab.frozen ? 'Frozen: links open in new tabs. Click to unfreeze' : 'Freeze: open links in new tabs'}
            tabindex="-1"
            onclick={(e) => {
              e.stopPropagation();
              tabs.freeze(tab.id, !tab.frozen);
            }}><Icon name="snowflake" size={13} /></button
          >
        {/if}
        <button
          class="app-sidebar-tab-close"
          aria-label="Close {shown.title}"
          title="Close"
          tabindex="-1"
          onclick={(e) => {
            e.stopPropagation();
            tabs.close(tab.id);
          }}><Icon name="x" size={14} /></button
        >
      </div>
    {/each}
    {#if pinned && list.length === 0}
      <p class="app-sidebar-empty" id="app-sidebar-pinned-empty">Drag a tab here, or right-click it ▸ Pin</p>
    {/if}
  </div>
{/snippet}

<!-- A project's header over its tabs in grouped Pinned and Open (ATM-1091), subtle as a machine's: its logo and its name
     (its tabs carry its color); on the rail, its logo alone, so each tab stays on its line -->
{#snippet groupHeader(header: { project: string | null; name: string }, rail = false)}
  {@const project = header.project === null ? undefined : dashboard.projects.find((p) => p.id === header.project)}
  <div
    class="app-sidebar-group"
    class:rail
    data-group={header.project ?? ''}
    title={rail ? header.name : undefined}
    aria-hidden="true"
  >
    {#if project}<ProjectLogo {project} size={12} />{:else}<Icon name="layout-grid" size={12} />{/if}
    {#if !rail}<span class="app-sidebar-machine-name">{header.name}</span>{/if}
  </div>
{/snippet}

<!-- A row's mark: the project's logo, or its monogram in its color (docs/ui-simplification-design.md §3.1); All
     Projects' grid -->
{#snippet rowMark(tab: AppTab)}
  {@const project = rowProject(tab)}
  <span class="app-sidebar-icon">
    {#if project}<ProjectLogo {project} size={16} />{:else}<Icon name="layout-grid" size={16} />{/if}
  </span>
{/snippet}

<!-- The Projects section (ATM-904): the workspace's projects, then All Projects, set apart. A row is a tab that is
     always there: no ×, no snowflake; a click shows it, a drag or ⌥↑ ⌥↓ reorders the projects' -->
{#snippet projectsSection()}
  <div
    class="app-sidebar-section projects"
    id="app-sidebar-projects"
    class:drop-end={over?.section === 'rows' && over.at === projectRows.length}
    role="tablist"
    aria-label="Projects"
    aria-orientation="vertical"
    tabindex="-1"
  >
    {#each sections.rows as tab (tab.id)}
      {@const name = rowName(tab)}
      {@const badge = rowBadge(tab.home ?? '', dashboard.projects, inboxOn, rowChoice)}
      {@const active = tab.id === appTabs.active}
      {@const all = tab.home === ALL_PROJECTS_ROW}
      {@const header = all ? null : machineHeader(rowIds, rowIds.indexOf(tab.home ?? ''), remoteHome)}
      {@const machine = all ? undefined : remoteHome(tab.home ?? '')?.machineName}
      {@const moves = !all && groupOf()(tab.home ?? '') !== null}
      {#if header}
        <!-- A machine's projects under its name (ATM-1092); a screen reader hears the machine in each row's name -->
        <div class="app-sidebar-machine" data-machine={header.id} data-machine-icon={header.icon} aria-hidden="true">
          <Icon name={header.icon} size={12} /><span class="app-sidebar-machine-name">{header.name}</span>
        </div>
      {/if}
      <div
        class="app-sidebar-tab app-sidebar-row"
        class:all
        class:current={active}
        class:dragging={dragged === tab.id}
        class:drop-before={!all && over?.section === 'rows' && over.at === projectRows.indexOf(tab)}
        data-tab={tab.id}
        data-row={tab.home}
        data-address={tab.address}
        title={name}
        role="presentation"
      >
        <button
          class="app-sidebar-tab-select"
          id="{TAB_ID_PREFIX}{tab.id}"
          role="tab"
          aria-selected={active}
          aria-labelledby="{TAB_ID_PREFIX}{tab.id}-label"
          aria-keyshortcuts={moves ? 'Alt+ArrowUp Alt+ArrowDown' : undefined}
          tabindex={active ? 0 : -1}
          onclick={() => onrowclick(tab)}
          onkeydown={(e) => onrowkeydown(e, tab)}
          onpointerdown={(e) => moves && onrowpointerdown(e, tab)}
        ></button>
        {@render rowMark(tab)}
        <span class="app-sidebar-name" id="{TAB_ID_PREFIX}{tab.id}-label"
          >{name}{#if machine}<span class="visually-hidden">, on {machine}</span>{/if}</span
        >
        {#if badge}<span class="app-sidebar-badge" title="{badge} waiting for you">{badge}</span>{/if}
      </div>
    {/each}
  </div>
  <p class="visually-hidden" id="app-sidebar-projects-moved" aria-live="polite">{announced}</p>
{/snippet}

<!-- The Projects section on the rail (ATM-893's rule: the same rows, on the same lines): each row's mark -->
{#snippet railProjects()}
  <div class="app-sidebar-section projects" data-rail-section="projects">
    {#each sections.rows as tab (tab.id)}
      {@const home = tab.home ?? ''}
      {@const machine = home === ALL_PROJECTS_ROW ? undefined : remoteHome(home)?.machineName}
      {@const name = machine ? `${rowName(tab)}, on ${machine}` : rowName(tab)}
      {@const badge = rowBadge(home, dashboard.projects, inboxOn, rowChoice)}
      {@const header = home === ALL_PROJECTS_ROW ? null : machineHeader(rowIds, rowIds.indexOf(home), remoteHome)}
      {#if header}
        <!-- The machine's header's line, its icon alone, so each row stays on its line (ATM-1092) -->
        <div
          class="app-sidebar-machine rail"
          data-machine={header.id}
          data-machine-icon={header.icon}
          title={header.name}
          aria-hidden="true"
        >
          <Icon name={header.icon} size={12} />
        </div>
      {/if}
      <button
        class="app-sidebar-tab app-sidebar-row app-sidebar-rail-item"
        class:all={tab.home === ALL_PROJECTS_ROW}
        class:current={tab.id === appTabs.active}
        aria-current={tab.id === appTabs.active ? 'page' : undefined}
        aria-label={badge ? `${name} (${badge} waiting for you)` : name}
        title={name}
        data-tab={tab.id}
        data-row={tab.home}
        onclick={() => tabs.select(tab.id)}
      >
        {@render rowMark(tab)}
        <span class="app-sidebar-name" aria-hidden="true">{name}</span>
        {#if badge}<span class="app-sidebar-badge" aria-hidden="true">{badge}</span>{/if}
      </button>
    {/each}
  </div>
{/snippet}

<!-- A section of the hidden sidebar (ATM-893): the same rows as `section`'s, in the same boxes, each its icon only (its
     project's mark, a dot for its badge); a click shows the tab -->
{#snippet railSection(list: AppTab[], pinned: boolean)}
  <div class="app-sidebar-section" class:pinned data-rail-section={pinned ? 'pinned' : 'open'}>
    {#each list as tab, index (tab.id)}
      {@const shown = shownOf(tab)}
      {@const badge = tabBadge(tab.address, dashboard.projects)}
      {@const color = colorOf(tab)}
      {@const header = groupHeaderAt(list, index, pinned)}
      {#if header}{@render groupHeader(header, true)}{/if}
      <button
        class="app-sidebar-tab app-sidebar-rail-item"
        class:current={tab.id === appTabs.active}
        aria-current={tab.id === appTabs.active ? 'page' : undefined}
        aria-label={badge ? `${shown.title} (${badge} waiting for you)` : shown.title}
        title={shown.title}
        data-tab={tab.id}
        style:--project-color={color}
        onclick={() => tabs.select(tab.id)}
      >
        {#if color}<span class="app-sidebar-tab-mark" aria-hidden="true"></span>{/if}
        <span class="app-sidebar-icon"><Icon name={shown.icon} size={16} /></span>
        <span class="app-sidebar-name" aria-hidden="true">{shownTitle(tab, pinned)}</span>
        {#if badge}<span class="app-sidebar-badge" aria-hidden="true">{badge}</span>{/if}
        <!-- The row's own buttons, unseen and without width: they give it the sidebar row's height -->
        <span class="app-sidebar-tab-freeze" aria-hidden="true"><Icon name="snowflake" size={13} /></span>
        <span class="app-sidebar-tab-close" aria-hidden="true"><Icon name="x" size={14} /></span>
      </button>
    {/each}
    {#if pinned && list.length === 0}
      <!-- Its line kept, as the sidebar's hint takes it -->
      <p class="app-sidebar-empty" aria-hidden="true">Drag a tab here, or right-click it ▸ Pin</p>
    {/if}
  </div>
{/snippet}

<!-- The rail and the sidebar it shows: the pointer leaving both, or the focus, hides it again (ATM-771) -->
<div
  class="app-sidebar-zone"
  role="presentation"
  onmouseenter={onzoneenter}
  onmouseleave={onzoneleave}
  onpointerdown={onzonepointerdown}
  {onfocusin}
  {onfocusout}
  onkeydown={onzonekeydown}
>
  {#if !dashboard.sidebarOpen}
    <!-- Hidden: the sidebar itself, its labels hidden, row for row (ATM-893): Pinned as P, Open as O,
         each tab's icon on its row's line, so showing the sidebar (the toggle, or a hover) moves no row up or down.
         From the window's top, as the sidebar: its top strip under the title bar, which keeps the window's width -->
    <nav
      class="app-sidebar collapsed"
      id="app-sidebar-rail"
      aria-label="Sidebar, hidden: point at it to show it"
      bind:this={railEl}
    >
      <div class="app-sidebar-top" aria-hidden="true"></div>
      {#if sections.rows.length}
        <div class="app-sidebar-heading" aria-hidden="true">
          <span class="app-sidebar-heading-hidden">Projects</span>
        </div>
        {@render railProjects()}
      {/if}
      <h2 class="app-sidebar-heading" title="Pinned" aria-label="Pinned"><span aria-hidden="true">P</span></h2>
      {@render railSection(pinnedShown, true)}
      <h2 class="app-sidebar-heading open" title="Open" aria-label="Open"><span aria-hidden="true">O</span></h2>
      {@render railSection(openShown, false)}
      <!-- The workspace shown, at its bottom (ATM-843), with the Workspaces feature on (ATM-964) -->
      {#if workspacesOn}
        <span class="app-sidebar-rail-workspace" id="app-sidebar-rail-workspace" title={workspaceName(currentWorkspace)}
          ><WorkspaceMark workspace={currentWorkspace} size={22} /></span
        >
      {/if}
    </nav>
  {/if}
  {#if dashboard.sidebarOpen || peeking}
    <nav
      class="app-sidebar"
      class:peeking
      id="app-sidebar"
      aria-label="Tabs"
      style:width="{width}px"
      {onwheel}
      bind:this={sidebarEl}
    >
      <!-- Its top strip, the title bar's height (T-535): room for macOS's traffic lights, then the sidebar button,
           Back and Forward (Hakan, ATM-833); its free space drags the window, as the title bar's does -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="app-sidebar-top"
        class:system-buttons={shell?.system_window_buttons}
        id="app-sidebar-top"
        onmousedown={shell?.system_title_bar ? undefined : onBarMouseDown}
      >
        <SidebarToggle />
        <HistoryArrows />
      </div>
      {#if sections.rows.length}
        <h2 class="app-sidebar-heading" id="app-sidebar-projects-heading">Projects</h2>
        {@render projectsSection()}
      {/if}
      <h2 class="app-sidebar-heading" id="app-sidebar-pinned-heading">Pinned</h2>
      {@render section(pinnedShown, true, 'Pinned tabs', 'app-sidebar-pinned')}
      <h2 class="app-sidebar-heading open" id="app-sidebar-open-heading">Open</h2>
      {@render section(openShown, false, 'Open tabs', 'app-sidebar-open')}
      <!-- The workspaces, at its bottom (ATM-843): its padding and the row's own leave the rest for the marks; with the
           Workspaces feature on (ATM-964) -->
      {#if workspacesOn}<WorkspaceSwitcher width={width - 24} />{/if}
      <!-- The edge: drag it, or focus it and use the arrows, to resize -->
      <button
        class="app-sidebar-edge"
        id="app-sidebar-edge"
        aria-label="Resize the sidebar ({width} pixels; the arrow keys change it)"
        title="Drag to resize"
        {onpointerdown}
        {onkeydown}
      ></button>
    </nav>
  {/if}
</div>

<style>
  /* A column of the window's full height, as Notion's (T-535): the title bar is only over the area right of it. Its
     sections share the height: Pinned up to half of it, Open the rest, each scrolling itself */
  .app-sidebar {
    background: var(--surface2);
    border-right: 1px solid var(--border);
    bottom: 0;
    display: flex;
    flex-direction: column;
    left: 0;
    padding: 0 var(--space-2) var(--space-3);
    position: fixed;
    top: 0;
    z-index: 30;
  }
  /* The rail and the sidebar shown from it take no place of their own in the page: both are fixed */
  .app-sidebar-zone {
    display: contents;
  }
  /* Shown from the rail (ATM-771): over the page, which keeps its place, with a shadow to tell it apart */
  .app-sidebar.peeking {
    box-shadow: 0 8px 24px color-mix(in srgb, var(--overlay) 60%, transparent);
    /* Over the title bar too (its z-index is 50), as the sidebar is a column of the window's full height */
    z-index: 60;
  }
  /* Hidden (ATM-771, ATM-893): the sidebar itself, 44 px wide, its labels hidden. Every row keeps the box it has in
     the sidebar (the same paddings, the same line, the label still in it, unseen), so each sits at the same height:
     showing the sidebar moves nothing up or down. Its top strip is under the title bar, which keeps the window's width */
  .app-sidebar.collapsed {
    overflow: hidden;
    padding-left: var(--space-1);
    padding-right: var(--space-1);
    width: 44px;
  }
  .app-sidebar.collapsed .app-sidebar-tab {
    gap: 0;
    grid-template-columns: auto 0;
    justify-content: center;
    padding-left: var(--space-2);
    padding-right: var(--space-2);
  }
  /* The icon in the first cell; the label and the row's buttons in the second, together: unseen, without width, still
     giving the row its line and its height */
  .app-sidebar.collapsed .app-sidebar-icon {
    grid-column: 1;
    grid-row: 1;
  }
  .app-sidebar.collapsed :is(.app-sidebar-name, .app-sidebar-tab-freeze, .app-sidebar-tab-pin, .app-sidebar-tab-close) {
    grid-column: 2;
    grid-row: 1;
    overflow: hidden;
    padding-left: 0;
    padding-right: 0;
    visibility: hidden;
    width: 0;
  }
  /* The headings' P and O: the same line as Pinned and Open, centered */
  .app-sidebar.collapsed .app-sidebar-heading {
    margin-left: 0;
    margin-right: 0;
    text-align: center;
  }
  /* The empty Pinned's hint: its one line kept, unseen */
  .app-sidebar.collapsed .app-sidebar-empty {
    overflow: hidden;
    visibility: hidden;
    white-space: nowrap;
  }
  .app-sidebar.collapsed .app-sidebar-section {
    scrollbar-width: none;
  }
  .app-sidebar-rail-item {
    /* A button: the sidebar row's line, as its label's (a Projects row has no buttons of its own to give it) */
    line-height: inherit;
    width: 100%;
  }
  .app-sidebar-rail-item.current {
    background: var(--surface);
  }
  /* Its badge: a dot on the icon's corner */
  .app-sidebar.collapsed .app-sidebar-badge {
    font-size: 0;
    grid-column: auto;
    height: 8px;
    padding: 0;
    position: absolute;
    right: var(--space-1);
    top: var(--space-1);
    width: 8px;
  }
  /* The workspace shown, at its bottom (ATM-843) */
  .app-sidebar-rail-workspace {
    align-self: center;
    border-top: 1px solid var(--border);
    display: inline-flex;
    margin-top: auto;
    padding-top: var(--space-3);
  }
  /* Its top strip: the title bar's height and color, the buttons on its middle line */
  .app-sidebar-top {
    align-items: center;
    background: var(--surface2);
    display: flex;
    flex: none;
    height: 40px;
    margin: 0 calc(-1 * var(--space-2)) var(--space-3);
    padding: 0 var(--space-3);
    user-select: none;
  }
  /* macOS's traffic lights sit over the strip's left end (trafficLightPosition in tauri.conf.json) */
  .app-sidebar-top.system-buttons {
    padding-left: 88px;
  }
  .app-sidebar-heading {
    color: var(--text-muted);
    flex: none;
    font-size: var(--text-2xs);
    font-weight: 600;
    letter-spacing: 0.04em;
    margin: var(--space-4) var(--space-3) var(--space-1);
    text-transform: uppercase;
  }
  /* The line between Pinned and Open */
  .app-sidebar-heading.open {
    border-top: 1px solid var(--border);
    margin-top: var(--space-3);
    padding-top: var(--space-4);
  }
  .app-sidebar-section {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-height: 0;
    outline: none;
    overflow-y: auto;
  }
  /* Its rows and headers keep their height, the section scrolls instead (ATM-1148): a child with overflow hidden
     (a project's header, a tab) would otherwise shrink to nothing once the section is full */
  .app-sidebar-section > * {
    flex-shrink: 0;
  }
  /* Pinned never pushes Open out of reach: half the height at most, then it scrolls */
  .app-sidebar-section.pinned {
    flex: 0 1 auto;
    max-height: 50%;
  }
  .app-sidebar-section:not(.pinned) {
    flex: 1 1 0;
  }
  /* The Projects rows: as many as the workspace has, never squeezed by the tabs under them; past a third of the
     height they scroll */
  .app-sidebar-section.projects {
    flex: 0 0 auto;
    max-height: 33%;
  }
  /* All Projects, set apart (CR-279): outlined, a little room above it */
  .app-sidebar-row.all {
    margin-top: var(--space-1);
    outline: 1px solid var(--border);
    outline-offset: -1px;
  }
  .app-sidebar:not(.collapsed) .app-sidebar-row {
    /* Its mark, its name, its badge */
    grid-template-columns: auto 1fr auto;
  }
  /* A machine's header over its projects (ATM-1092), as herdr's: there, not in the way. Its system's icon and its
     name, small and muted, a little space above, no rule. On the rail, the icon alone at the same height, so the
     rows stay on their lines */
  .app-sidebar-machine,
  .app-sidebar-group {
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    height: var(--space-9);
    padding: var(--space-3) var(--space-4) 0;
    overflow: hidden;
    color: var(--text-muted);
    font-size: var(--text-xs);
    white-space: nowrap;
  }
  .app-sidebar-machine :global(.icon),
  .app-sidebar-group > :global(*) {
    flex: none;
  }
  /* A project's header (ATM-1091): its name takes the room its logo leaves */
  .app-sidebar-group .app-sidebar-machine-name {
    flex: 1 1 auto;
  }
  .app-sidebar-machine-name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .app-sidebar-machine.rail,
  .app-sidebar-group.rail {
    justify-content: center;
    padding: var(--space-3) 0 0;
  }
  /* What a move said, for a screen reader only */
  .visually-hidden {
    clip-path: inset(50%);
    height: 1px;
    margin: 0;
    overflow: hidden;
    position: absolute;
    white-space: nowrap;
    width: 1px;
  }
  /* The rail's heading keeps its line, unseen */
  .app-sidebar-heading-hidden {
    visibility: hidden;
  }
  .app-sidebar-section.drop-end {
    box-shadow: inset 0 -2px 0 var(--accent);
  }
  .app-sidebar-empty {
    color: var(--text-muted);
    font-size: var(--text-xs);
    margin: 0;
    overflow: hidden;
    padding: var(--space-2) var(--space-3);
    /* One line, whatever the width, as the hidden sidebar keeps it (ATM-893) */
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .app-sidebar-tab {
    align-items: center;
    background: none;
    border: none;
    border-radius: var(--radius-md);
    color: var(--text);
    display: grid;
    font-size: var(--text-sm);
    gap: var(--space-2);
    grid-template-columns: auto 1fr auto auto;
    padding: var(--space-2) var(--space-3);
    position: relative;
    text-align: left;
    width: 100%;
  }
  .app-sidebar-tab {
    cursor: default;
    user-select: none;
    /* The icon, the name, the badge, the pin (ATM-1152), the snowflake (ATM-890), × */
    grid-template-columns: auto 1fr auto auto auto auto;
  }
  /* The tab's button covers the row; what is drawn over it lets clicks through to it, but ×, which is its own */
  .app-sidebar-tab-select {
    background: none;
    border: none;
    border-radius: inherit;
    inset: 0;
    padding: 0;
    position: absolute;
  }
  .app-sidebar-tab-select:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .app-sidebar-tab
    > :not(.app-sidebar-tab-select, .app-sidebar-tab-close, .app-sidebar-tab-freeze, .app-sidebar-tab-pin) {
    pointer-events: none;
  }
  .app-sidebar-tab-close,
  .app-sidebar-tab-freeze,
  .app-sidebar-tab-pin {
    position: relative;
  }
  .app-sidebar-tab:hover {
    background: var(--surface);
  }
  .app-sidebar-tab.current {
    background: var(--surface);
    font-weight: 600;
  }
  .app-sidebar-tab.dragging {
    opacity: 0.5;
  }
  .app-sidebar-tab.dragging .app-sidebar-tab-select {
    cursor: grabbing;
  }
  /* Where a dragged row would land: a line above the row it goes before */
  .app-sidebar-tab.drop-before {
    box-shadow: inset 0 2px 0 var(--accent);
  }
  /* The project's color, a mark at the row's left edge (ATM-795) */
  .app-sidebar-tab-mark {
    background: var(--project-color);
    border-radius: var(--radius-pill);
    bottom: var(--space-2);
    left: 0;
    position: absolute;
    top: var(--space-2);
    width: 3px;
  }
  .app-sidebar-icon {
    color: var(--text-muted);
    display: inline-flex;
  }
  .app-sidebar-tab.current .app-sidebar-icon {
    color: var(--accent);
  }
  /* A project the workspace doesn't list: its own mark, dashed, in the icon's place (ATM-845) */
  .app-sidebar-foreign {
    align-items: center;
    border: 1px dashed var(--text-muted);
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    display: inline-flex;
    flex: none;
    font-size: var(--text-2xs);
    font-weight: 600;
    height: 16px;
    justify-content: center;
    width: 16px;
  }
  .app-sidebar-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* A card tab (ATM-1110): its id line, then the title of what it shows on up to two lines, its status under the
     page's icon */
  .app-sidebar-tab.card {
    align-items: start;
    row-gap: var(--space-1);
    padding-block: var(--space-3);
  }
  .app-sidebar-card-status {
    display: inline-flex;
    grid-column: 1;
    grid-row: 2;
  }
  .app-sidebar-card-title {
    -webkit-box-orient: vertical;
    color: var(--text-muted);
    display: -webkit-box;
    font-size: var(--text-xs);
    font-weight: 400;
    grid-column: 2 / -1;
    grid-row: 2;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    line-height: 1.35;
    min-width: 0;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .app-sidebar-tab.current .app-sidebar-card-title {
    color: var(--text);
  }
  .app-sidebar-badge {
    background: var(--accent);
    border-radius: var(--radius-pill);
    color: var(--on-accent);
    font-size: var(--text-2xs);
    font-weight: 600;
    grid-column: 3;
    padding: 0 var(--space-2);
  }
  /* × on hover (and on the row shown, which is where the keyboard is) */
  .app-sidebar-tab-close,
  .app-sidebar-tab-freeze,
  .app-sidebar-tab-pin {
    align-items: center;
    background: none;
    border: none;
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    display: inline-flex;
    grid-column: 6;
    padding: var(--space-1);
    visibility: hidden;
  }
  .app-sidebar-tab-pin {
    grid-column: 4;
  }
  .app-sidebar-tab-freeze {
    grid-column: 5;
  }
  .app-sidebar-tab:hover :is(.app-sidebar-tab-close, .app-sidebar-tab-freeze, .app-sidebar-tab-pin),
  .app-sidebar-tab:focus-within :is(.app-sidebar-tab-close, .app-sidebar-tab-freeze, .app-sidebar-tab-pin),
  .app-sidebar-tab-freeze.on {
    visibility: visible;
  }
  .app-sidebar-tab-freeze.on {
    color: var(--accent);
  }
  .app-sidebar-tab-close:hover,
  .app-sidebar-tab-freeze:hover,
  .app-sidebar-tab-pin:hover {
    background: var(--surface2);
    color: var(--text);
  }
  .app-sidebar-edge {
    background: none;
    border: none;
    bottom: 0;
    padding: 0;
    cursor: col-resize;
    position: absolute;
    right: 0;
    top: 0;
    width: 6px;
  }
  .app-sidebar-edge:hover,
  .app-sidebar-edge:focus-visible {
    background: var(--accent);
    outline: none;
  }
</style>
