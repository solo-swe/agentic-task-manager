<script lang="ts">
  // The atm app's title bar (T-513, docs/app-desktop-ui-design.md §2): one row, drawn by the page, the same on every
  // desktop, as a browser's tab strip. Room for macOS's window buttons, or the page's menus and its own buttons on
  // Windows and Linux, and the tabs: for now the one tab, the page shown, labeled with its project's logo and name
  // (T-514 adds the others), and a +. Everything else is inside the tab: the page's own header (TitleBar, `inTab`)
  // with its subtitle, search and Filters, Progress and Activity, and the ⋯ settings. Dragging the bar moves the
  // window, a double click maximizes it. The browser keeps its own title bar.
  import { onMount, type Snippet } from 'svelte';
  import { reviewOf, workspaceOf } from '../address';
  import { reviewWindow } from '../reviews/window.svelte';
  import Icon from '../ui/Icon.svelte';
  import {
    appShell,
    closeWindow,
    minimizeWindow,
    onBarMouseDown,
    setWindowTitle,
    toggleMaximizeWindow,
    type AppShell,
  } from '../api/shell';
  import { dashboard } from '../state.svelte';
  import { appTabs, tabProject, type AppTab } from '../app-tabs.svelte';
  import { tabTitle, type ProjectNaming } from '../places';
  import { tabActions } from '../tab-actions';
  import TitleBarTabs from '../ui/TitleBarTabs.svelte';
  import AppMenus from './AppMenus.svelte';
  import HistoryArrows from './HistoryArrows.svelte';
  import SidebarToggle from './SidebarToggle.svelte';
  import { titleBar } from './title-bar.svelte';

  interface Props {
    title: string;
    end?: Snippet;
    /** Tab-focused (ATM-830): the tab's bar, here rather than a row of its own under the bar: its search and Filters… */
    lead?: Snippet;
    /** …its summary (a project's counts and what needs you)… */
    summary?: Snippet;
    /** …and its pills (Progress and Activity) */
    trail?: Snippet;
  }
  let { title, end, lead, summary, trail }: Props = $props();

  const tabs = tabActions();
  // The sidebar beside the bar, open: tab-focused only (ATM-804); project-focused has none, nor its toggle
  const sidebarOpen = $derived(dashboard.withSidebar && dashboard.sidebarOpen);

  // Until the app says, neither the platform's buttons nor the page's: nothing drawn twice
  let shell = $state<AppShell | null>(null);
  onMount(() => {
    void appShell().then((s) => (shell = s));
  });

  $effect(() => {
    document.title = title;
    void setWindowTitle(title);
  });

  /** How a tab of workspace `workspace` names a project: its key, else its name as its page titles it (kept once shown,
   * T-525); a tab of another workspace (project-focused, the strip has them all) by that workspace's list */
  function naming(workspace: string, id: string): ProjectNaming | undefined {
    const listed = dashboard.projectIn(workspace, id);
    if (!listed) return undefined;
    const shown = workspace === dashboard.workspace ? dashboard.nameOf(id) : undefined;
    return { key: listed.summary?.key, name: shown ?? listed.name };
  }

  /** A tab's title and icon, by its own address (ATM-754, docs/sidebar-overhaul-design.md §3: `ATM - Tasks`, `All -
   * Code Reviews`, `ATM - CR-134`): its label's, and its entry's in the strip's More menu (ATM-685). Every tab, chosen
   * or not, by its own address, so a label doesn't change when its tab is chosen */
  const titleOf = (tab: AppTab) => tabTitle(tab.address, (id) => naming(workspaceOf(tab.address), id));
  /** A review's tab says the review's title on hover (its label names it by its reference) */
  function hoverOf(tab: AppTab): string | undefined {
    const review = reviewOf(tab.address).review;
    return review ? reviewWindow.names[`${tabProject(tab.address)}:${review}`] : undefined;
  }
</script>

<!-- A mouse-down on the bar's free space drags the window (a pointer gesture, as the system's title bar's) -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<header
  class="app-titlebar"
  class:system-buttons={shell?.system_window_buttons && !sidebarOpen}
  class:flush={sidebarOpen && shell?.system_menu_bar !== false}
  id="app-titlebar"
  onmousedown={onBarMouseDown}
>
  {#if shell && !shell.system_menu_bar}<AppMenus />{/if}
  <!-- Show the sidebar (T-515; View ▸ Show Sidebar): here while it is closed; open, its own top strip has the button
       (T-535); first, then Back and Forward (ATM-695; Hakan, ATM-833) -->
  {#if dashboard.withSidebar && !sidebarOpen}<SidebarToggle />{/if}
  {#if !sidebarOpen}<HistoryArrows />{/if}
  {#if dashboard.withSidebar}
    <!-- Tab-focused (ATM-807, docs/tab-focused-layout-design.md §5.2): the tabs are the sidebar's; the bar over the
         page shows the tab's title, and drags the window -->
    {@const shown = appTabs.current ? titleOf(appTabs.current) : null}
    {#if !titleBar.titleReplaced}
      <div class="app-titlebar-title" id="app-titlebar-title">
        {#if shown}
          <span class="app-tab-icon"><Icon name={shown.icon} size={15} /></span>
          <h1 id="dashboard-title" title={appTabs.current ? hoverOf(appTabs.current) : undefined}>{shown.title}</h1>
        {/if}
      </div>
    {/if}
    <!-- The tab's own bar (ATM-830): what its page hands over (its sub-tabs, a review's or a document's title and
         actions), then its search, summary and pills; the free space between them still drags the window -->
    <div class="app-titlebar-page" id="app-titlebar-page">
      <!-- The page's parts, moved here, still its own (title-bar.svelte.ts) -->
      <div class="app-titlebar-parts" {@attach titleBar.host}></div>
      {#if lead}<div class="app-titlebar-lead">{@render lead()}</div>{/if}
      {#if summary}<p class="subtitle app-titlebar-summary" id="subtitle">{@render summary()}</p>{/if}
      {#if trail}<div class="app-titlebar-trail" id="in-tab-trail">{@render trail()}</div>{/if}
    </div>
  {:else}
    <!-- The window's tabs (T-514), each an address (lib/app-tabs.svelte.ts), in the reusable strip (ui/TitleBarTabs) -->
    <TitleBarTabs
      tabs={appTabs.shown}
      active={appTabs.active}
      idPrefix="app-tab-"
      onselect={tabs.select}
      onclose={(id) => tabs.close(id)}
      onnew={() => tabs.open()}
      onmove={(id, to) => appTabs.moveShown(id, to)}
      name={(tab) => titleOf(tab).title}
      compact={(tab) => !!tab.pinned}
      frozen={(tab) => !!tab.frozen}
      onfreeze={(id, on) => tabs.freeze(id, on)}
    >
      {#snippet label(tab)}
        {@const shown = titleOf(tab)}
        <!-- A pinned tab (ATM-808, docs/tab-focused-layout-design.md §7): its icon only, its title on hover and for
             screen readers -->
        <span class="app-tab-icon" title={tab.pinned ? shown.title : hoverOf(tab)}
          ><Icon name={shown.icon} size={15} /></span
        >
        {#if tab.id === appTabs.active}
          <!-- The tab shown: its title is the page's heading. No project chooser in the label: project-focused, it is
             on the tab's line (ATM-804) -->
          <h1 id="dashboard-title" class:pinned-title={tab.pinned} title={hoverOf(tab)}>{shown.title}</h1>
        {:else}
          <span class="app-tab-name" class:pinned-title={tab.pinned} title={hoverOf(tab)}>{shown.title}</span>
        {/if}
      {/snippet}
    </TitleBarTabs>
  {/if}
  <!-- At the bar's right end, on the tab's line: the workspace picker, the charts, the ⋯ -->
  <div class="app-titlebar-end" id="app-titlebar-end" data-no-drag>{@render end?.()}</div>
  {#if shell && !shell.system_window_buttons}
    <div class="window-buttons" id="window-buttons">
      <button class="window-button" id="window-minimize" title="Minimize" onclick={() => void minimizeWindow()}
        >─</button
      >
      <button class="window-button" id="window-maximize" title="Maximize" onclick={() => void toggleMaximizeWindow()}
        >□</button
      >
      <button class="window-button close" id="window-close" title="Close" onclick={() => void closeWindow()}>✕</button>
    </div>
  {/if}
</header>

<style>
  /* The window's own title bar, from its very top, edge to edge of the area right of the sidebar (out of the page's
     padding, body in app.css): the sidebar is a column of the window's full height, as Notion's, so the tabs move
     with this area and need no animation of their own (T-535). Everything on its middle line, macOS's traffic lights
     too (trafficLightPosition's y, 22, centers them at 20 px, as measured on macOS 26) */
  .app-titlebar {
    align-items: center;
    background: var(--surface2);
    border-bottom: 1px solid var(--border);
    display: flex;
    gap: var(--space-3);
    height: 40px;
    /* Over the hidden sidebar's rail too (ATM-771): the rail is under it, so the bar keeps the window's width */
    margin: calc(-1 * var(--space-9)) calc(-1 * var(--space-9)) 0 calc(-1 * (var(--space-9) + var(--sidebar-rail, 0px)));
    padding: 0 var(--space-2) 0 var(--space-3);
    position: sticky;
    top: 0;
    user-select: none;
    /* Over the page's header pinned under it */
    z-index: 50;
  }
  /* Tab-focused: the tab's title, where the strip is project-focused; the rest of the bar still drags the window */
  .app-titlebar-title {
    align-items: center;
    display: flex;
    flex: 0 1 auto;
    gap: var(--space-2);
    max-width: 30%;
    min-width: 0;
    padding-left: var(--space-3);
  }
  /* The tab's own bar (ATM-830): on the bar's line, taking the room left; the summary gives way first (cut short with
     …), then the pills go on a narrow window */
  .app-titlebar-page {
    align-items: center;
    align-self: stretch;
    container-type: inline-size;
    display: flex;
    flex: 1 1 auto;
    gap: var(--space-5);
    min-width: 0;
    /* What doesn't fit is cut at its end, never pushes the bar wider than the window (which a sideways swipe would
       then scroll, the bar's start under macOS's window buttons) */
    overflow-x: clip;
  }
  /* The parts and their elements lay out as the bar's own items */
  .app-titlebar-parts,
  .app-titlebar-parts :global(.title-bar-part) {
    display: contents;
  }
  .app-titlebar-lead,
  .app-titlebar-trail {
    align-items: center;
    display: flex;
    flex: none;
    gap: var(--space-4);
  }
  .app-titlebar-summary {
    flex: 0 1 auto;
    font-size: var(--text-sm);
    margin: 0;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .app-titlebar-trail {
    margin-left: auto;
  }
  @container (max-width: 760px) {
    .app-titlebar-trail {
      display: none;
    }
  }
  @container (max-width: 520px) {
    .app-titlebar-summary {
      display: none;
    }
  }
  .app-titlebar-end {
    align-items: center;
    display: flex;
    /* It and the window buttons keep their room: only the tabs' strip gives way, and scrolls (ATM-605) */
    flex: 0 0 auto;
    gap: var(--space-3);
    margin-left: auto;
  }
  /* With the sidebar open (and no menus of the page's before the tabs), the first tab starts at the sidebar's edge:
     the sidebar's border is its left line, not a second one beside it */
  .app-titlebar.flush {
    padding-left: 0;
  }
  .app-titlebar.flush :global(.title-bar-tab:first-child) {
    border-left: none;
  }
  /* macOS's traffic lights sit over the window's left end (trafficLightPosition in tauri.conf.json): over this bar
     while the sidebar is closed, over the sidebar's top strip while it is open */
  .app-titlebar.system-buttons {
    --traffic-lights: 88px;
    padding-left: var(--traffic-lights);
  }
  /* atm's tab label: the name takes the room left (cut short with …), the chooser sits at its right end */
  h1,
  .app-tab-name {
    flex: 1;
    font-size: var(--text-sm);
    font-weight: 600;
    margin: 0;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* A pinned tab's title: for screen readers only (ATM-808) */
  .pinned-title {
    clip-path: inset(50%);
    flex: 0 0 1px;
    height: 1px;
    overflow: hidden;
    position: absolute;
    white-space: nowrap;
    width: 1px;
  }
  .window-buttons {
    align-self: stretch;
    align-items: center;
    display: flex;
    flex: 0 0 auto;
  }
  .window-button {
    background: none;
    border: none;
    color: var(--text);
    font-size: var(--text-sm);
    height: 32px;
    width: 44px;
  }
  .window-button:hover {
    background: var(--surface);
  }
  .window-button.close:hover {
    background: var(--red);
    color: var(--on-accent);
  }
</style>
