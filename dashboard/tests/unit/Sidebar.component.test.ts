import { fireEvent, render } from '@testing-library/svelte';
import { flushSync } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { setRemoteHomes, type RemoteHome } from '../../src/lib/api/remote';
import { appTabs } from '../../src/lib/app-tabs.svelte';
import { defaultCustomization, withFeature } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import type { ProjectEntry, ProjectSummary } from '../../src/lib/load';
import Sidebar from '../../src/lib/shell/Sidebar.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import { learnDocuments } from '../../src/lib/known-documents.svelte';
import { learnReviews } from '../../src/lib/reviews/known.svelte';
import type { TasksFile } from '../../src/lib/types';
import { loadIntoDashboard } from './components.helpers';
import { summary as fullSummary } from './summary.helpers';
import { shown } from './task-detail.fakes';

// The app's sidebar (ATM-807, docs/tab-focused-layout-design.md §5.1; ATM-961: no New Tab): the Projects rows, the
// Pinned tabs, the Open ones
vi.mock('../../src/lib/api/http', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/http')>()),
  inApp: true,
}));
dashboard.layout = 'tab';
// A card tab's task is atm's (ATM-1239), from what the test loaded
vi.mock('../../src/lib/task-detail', async (actual) => ({
  ...(await actual()),
  loadTaskDetail: (await import('./task-detail.fakes')).fromLoaded,
}));
// A move of a project in the workspace's order is atm's (api/workspace-changes.ts): a stand-in answers it
const changes = vi.hoisted(() => ({
  moves: [] as [string, string, string | null][],
  remoteMoves: [] as [string, string, string | null][],
  answer: { ok: true, body: {} } as { ok: true; body: Record<string, unknown> } | { ok: false; message: string },
}));
vi.mock('../../src/lib/api/workspace-changes', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/workspace-changes')>()),
  moveProject: async (id: string, project: string, before: string | null) => {
    changes.moves.push([id, project, before]);
    return changes.answer;
  },
  moveRemoteProject: async (
    id: string,
    home: { machine: string; workspace: string; project: string },
    before: string | null,
  ) => {
    changes.remoteMoves.push([id, `${home.machine} ${home.workspace} ${home.project}`, before]);
    return changes.answer;
  },
}));

const summary = (codeReviews = 0, inbox = 0): ProjectSummary => ({
  ...fullSummary({
    total: 10,
    done: 4,
    percent: 40,
    needs_you: { review: 0, blocked_on_user: 0, together: 0, code_reviews: codeReviews },
  }),
  key: 'ALP',
  inbox: { open: inbox, questions: 0 },
});
const project = (id: string, name: string, s: ProjectSummary | null): ProjectEntry => ({
  id,
  name,
  path: `/work/${id}`,
  missing: false,
  summary: s,
});

/** Each section's rows, by title */
const rows = (container: HTMLElement, section: 'pinned' | 'open') =>
  [...container.querySelectorAll<HTMLElement>(`#app-sidebar-${section} .app-sidebar-tab`)].map(
    (row) => row.querySelector('.app-sidebar-name')?.textContent,
  );
const row = (container: HTMLElement, address: string) =>
  container.querySelector<HTMLElement>(`.app-sidebar-tab[data-address="${address}"]`)!;
/** A row's tab: the button over it */
const tabOf = (container: HTMLElement, address: string) =>
  row(container, address).querySelector<HTMLElement>('.app-sidebar-tab-select')!;

describe('the tab-focused sidebar (ATM-807)', () => {
  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    dashboard.projects = [project('a', 'Alpha', summary(2, 3)), project('b', 'Beta', null)];
    dashboard.projectsLoaded = true;
    dashboard.sidebarOpen = true;
    appTabs.start('/projects/a/kanban');
    appTabs.open('/projects/a/inbox');
    appTabs.open('/projects/a/reviews');
    appTabs.open('/projects/b/kanban');
    appTabs.select(appTabs.tabs[0].id);
  });
  afterEach(() => history.replaceState(null, '', '/'));

  it('Pinned (empty, saying how to pin) and Open, each row named by its page, the active one selected; no New Tab', () => {
    const { container } = render(Sidebar);
    expect(container.querySelector('#app-sidebar-new')).toBeNull();
    expect(rows(container, 'pinned')).toEqual([]);
    expect(container.querySelector('#app-sidebar-pinned-empty')).not.toBeNull();
    expect(rows(container, 'open')).toEqual(['ALP - Tasks', 'ALP - Inbox', 'ALP - Code Reviews', 'Beta - Tasks']);
    expect(row(container, '/projects/a/kanban')).toHaveClass('current');
    const active = tabOf(container, '/projects/a/kanban');
    expect(active).toHaveAttribute('role', 'tab');
    expect(active).toHaveAttribute('aria-selected', 'true');
    expect(active).toHaveAttribute('tabindex', '0');
    // Named by its title, and found by the right-click menu by its ID
    expect(active.id).toBe(`app-tab-${appTabs.tabs[0].id}`);
    expect(document.getElementById(active.getAttribute('aria-labelledby')!)).toHaveTextContent('ALP - Tasks');
    expect(tabOf(container, '/projects/b/kanban')).toHaveAttribute('aria-selected', 'false');
    expect(tabOf(container, '/projects/b/kanban')).toHaveAttribute('tabindex', '-1');
  });

  it('a row’s badge is its page’s: the inbox’s items, the reviews waiting on you; none elsewhere', () => {
    const { container } = render(Sidebar);
    const badge = (address: string) => row(container, address).querySelector('.app-sidebar-badge')?.textContent;
    expect(badge('/projects/a/inbox')).toBe('3');
    expect(badge('/projects/a/reviews')).toBe('2');
    expect(badge('/projects/a/kanban')).toBeUndefined();
  });

  it('each row carries its project’s color at its left edge; a page of no project, none', () => {
    appTabs.open('/projects');
    const { container } = render(Sidebar);
    expect(row(container, '/projects/a/kanban').style.getPropertyValue('--project-color')).not.toBe('');
    expect(row(container, '/projects/a/kanban').querySelector('.app-sidebar-tab-mark')).not.toBeNull();
    expect(row(container, '/projects').querySelector('.app-sidebar-tab-mark')).toBeNull();
  });

  it('a click shows the tab; × closes it; a middle click too', async () => {
    const { container } = render(Sidebar);
    await fireEvent.click(tabOf(container, '/projects/b/kanban'));
    expect(appTabs.current?.address).toBe('/projects/b/kanban');
    await fireEvent.click(row(container, '/projects/a/inbox').querySelector('.app-sidebar-tab-close')!);
    expect(appTabs.tabs.map((t) => t.address)).not.toContain('/projects/a/inbox');
    expect(appTabs.current?.address).toBe('/projects/b/kanban');
    await fireEvent(tabOf(container, '/projects/a/reviews'), new MouseEvent('auxclick', { button: 1, bubbles: true }));
    expect(appTabs.tabs.map((t) => t.address)).not.toContain('/projects/a/reviews');
  });

  it('a tab’s pin button pins it, and on a pinned tab unpins it, as its menu does; the tab shown stays (ATM-1152)', async () => {
    const { container } = render(Sidebar);
    const pin = (address: string) => row(container, address).querySelector<HTMLElement>('.app-sidebar-tab-pin')!;
    expect(pin('/projects/a/inbox')).toHaveAttribute('aria-label', 'Pin ALP - Inbox');
    expect(pin('/projects/a/inbox')).toHaveAttribute('title', 'Pin');
    await fireEvent.click(pin('/projects/a/inbox'));
    expect(rows(container, 'pinned')).toEqual(['ALP - Inbox']);
    expect(pin('/projects/a/inbox')).toHaveAttribute('aria-label', 'Unpin ALP - Inbox');
    expect(pin('/projects/a/inbox')).toHaveAttribute('title', 'Unpin');
    // The click is the button's, not the tab's: the tab shown stays
    expect(appTabs.current?.address).toBe('/projects/a/kanban');
    await fireEvent.click(pin('/projects/a/inbox'));
    expect(rows(container, 'pinned')).toEqual([]);
    expect(rows(container, 'open')).toContain('ALP - Inbox');
  });

  it('Frozen tabs off (a new user’s, ATM-1153): no snowflake, even on a tab frozen before; on, the snowflake freezes', async () => {
    appTabs.freeze(appTabs.tabs.find((t) => t.address === '/projects/a/inbox')!.id, true);
    customization.value = defaultCustomization();
    const { container } = render(Sidebar);
    expect(container.querySelector('.app-sidebar-tab-freeze')).toBeNull();
    customization.value = withFeature(defaultCustomization(), 'frozen_tabs', true);
    flushSync();
    // The tab frozen before is still frozen: turned back on, it shows so
    const snowflake = (address: string) =>
      row(container, address).querySelector<HTMLElement>('.app-sidebar-tab-freeze')!;
    expect(snowflake('/projects/a/inbox')).toHaveClass('on');
    await fireEvent.click(snowflake('/projects/b/kanban'));
    expect(appTabs.tabs.find((t) => t.address === '/projects/b/kanban')!.frozen).toBe(true);
    customization.value = defaultCustomization();
  });

  it('pinned tabs are a section of their own, first; dragged rows move within a section and between them', async () => {
    appTabs.place(appTabs.tabs[3].id, true);
    const { container } = render(Sidebar);
    expect(rows(container, 'pinned')).toEqual(['Beta - Tasks']);
    expect(container.querySelector('#app-sidebar-pinned-empty')).toBeNull();
    // With the pointer (CR-214): pressed on the row's tab, moved past the threshold over `to` (its upper half: no
    // layout here, so every box is at 0), let go; the click that follows is no select
    const drag = async (from: HTMLElement, to: HTMLElement) => {
      const button = from.querySelector<HTMLElement>('.app-sidebar-tab-select')!;
      const shown = appTabs.active;
      const pointAt = document.elementFromPoint;
      document.elementFromPoint = () =>
        to.classList.contains('app-sidebar-tab') ? to.querySelector('.app-sidebar-tab-select') : to;
      await fireEvent.pointerDown(button, { button: 0, pointerId: 1, clientY: 0 });
      await fireEvent.pointerMove(button, { pointerId: 1, clientY: -10 });
      expect(from).toHaveClass('dragging');
      await fireEvent.pointerUp(button, { pointerId: 1, clientY: -10 });
      await fireEvent.click(button);
      document.elementFromPoint = pointAt;
      expect(appTabs.active).toBe(shown);
    };
    // Open's last row dropped on its first: before it
    await drag(row(container, '/projects/a/reviews'), row(container, '/projects/a/kanban'));
    expect(rows(container, 'open')).toEqual(['ALP - Code Reviews', 'ALP - Tasks', 'ALP - Inbox']);
    // Its first dropped on its last: before it, past the gap it leaves
    await drag(row(container, '/projects/a/reviews'), row(container, '/projects/a/inbox'));
    expect(rows(container, 'open')).toEqual(['ALP - Tasks', 'ALP - Code Reviews', 'ALP - Inbox']);
    // Into Pinned, on its free space: pinned, at its end
    await drag(row(container, '/projects/a/inbox'), container.querySelector('#app-sidebar-pinned')!);
    expect(rows(container, 'pinned')).toEqual(['Beta - Tasks', 'ALP - Inbox']);
    expect(rows(container, 'open')).toEqual(['ALP - Tasks', 'ALP - Code Reviews']);
    // Back to Open, before its first row: unpinned
    await drag(row(container, '/projects/b/kanban'), row(container, '/projects/a/kanban'));
    expect(rows(container, 'pinned')).toEqual(['ALP - Inbox']);
    expect(rows(container, 'open')).toEqual(['Beta - Tasks', 'ALP - Tasks', 'ALP - Code Reviews']);
    expect(appTabs.tabs.map((t) => !!t.pinned)).toEqual([true, false, false, false]);
  });

  it('a press that moves less than the threshold is a click, not a drag; a drag let go outside the sections moves nothing', async () => {
    const { container } = render(Sidebar);
    const button = tabOf(container, '/projects/b/kanban');
    await fireEvent.pointerDown(button, { button: 0, pointerId: 1, clientY: 0 });
    await fireEvent.pointerMove(button, { pointerId: 1, clientY: 3 });
    expect(row(container, '/projects/b/kanban')).not.toHaveClass('dragging');
    await fireEvent.pointerUp(button, { pointerId: 1, clientY: 3 });
    await fireEvent.click(button);
    expect(appTabs.current?.address).toBe('/projects/b/kanban');
    const before = appTabs.tabs.map((t) => t.address);
    const pointAt = document.elementFromPoint;
    document.elementFromPoint = () => document.body;
    await fireEvent.pointerDown(button, { button: 0, pointerId: 1, clientY: 0 });
    await fireEvent.pointerMove(button, { pointerId: 1, clientY: 40 });
    await fireEvent.pointerUp(button, { pointerId: 1, clientY: 40 });
    document.elementFromPoint = pointAt;
    expect(appTabs.tabs.map((t) => t.address)).toEqual(before);
  });

  it('the workspaces’ switcher at its bottom; a sideways swipe on it switches, a scroll up or down doesn’t (ATM-843)', async () => {
    dashboard.workspaces = [
      { id: 'default', projects: 2 },
      { id: 'work', projects: 1 },
    ];
    dashboard.workspace = 'default';
    customization.value = withFeature(defaultCustomization(), 'workspaces', true);
    const open = vi.spyOn(dashboard, 'openWorkspace').mockImplementation(() => {});
    try {
      const { container } = render(Sidebar);
      const sidebar = container.querySelector<HTMLElement>('#app-sidebar')!;
      // After the tabs, before the edge
      expect(sidebar.querySelector('#app-sidebar-open ~ #sidebar-workspaces')).not.toBeNull();
      await fireEvent.wheel(sidebar, { deltaX: 0, deltaY: 400 });
      expect(open).not.toHaveBeenCalled();
      // On to the next (the ends and one switch per swipe: switcher.test.ts)
      await fireEvent.wheel(sidebar, { deltaX: 400, deltaY: 0 });
      expect(open).toHaveBeenCalledWith('work');
    } finally {
      open.mockRestore();
      dashboard.workspaces = [{ id: 'default', projects: 0 }];
      customization.value = defaultCustomization();
    }
  });

  it('with the Workspaces feature off, no switcher and a sideways swipe switches nothing (ATM-964)', async () => {
    dashboard.workspaces = [
      { id: 'default', projects: 2 },
      { id: 'work', projects: 1 },
    ];
    dashboard.workspace = 'default';
    customization.value = withFeature(defaultCustomization(), 'workspaces', false);
    const open = vi.spyOn(dashboard, 'openWorkspace').mockImplementation(() => {});
    try {
      const { container } = render(Sidebar);
      const sidebar = container.querySelector<HTMLElement>('#app-sidebar')!;
      expect(sidebar.querySelector('#sidebar-workspaces')).toBeNull();
      await fireEvent.wheel(sidebar, { deltaX: 400, deltaY: 0 });
      expect(open).not.toHaveBeenCalled();
    } finally {
      open.mockRestore();
      dashboard.workspaces = [{ id: 'default', projects: 0 }];
      customization.value = defaultCustomization();
    }
  });

  it('a tab of a project the workspace doesn’t list shows the project’s own mark, saying so (ATM-845)', () => {
    appTabs.open('/projects/lfb/kanban');
    const { container } = render(Sidebar);
    const foreign = row(container, '/projects/lfb/kanban').querySelector('.app-sidebar-foreign')!;
    expect(foreign).toHaveTextContent('LF');
    expect(foreign).toHaveAttribute('title', 'lfb isn’t in default: right-click to add it');
    expect(row(container, '/projects/lfb/kanban').querySelector('.app-sidebar-icon')).toBeNull();
    // The workspace's own: their page's icon
    expect(row(container, '/projects/a/kanban').querySelector('.app-sidebar-foreign')).toBeNull();
    expect(row(container, '/projects/a/kanban').querySelector('.app-sidebar-icon')).not.toBeNull();
  });

  it('the arrows on its edge resize it, kept within bounds', async () => {
    const { container } = render(Sidebar);
    const edge = container.querySelector<HTMLElement>('#app-sidebar-edge')!;
    await fireEvent.keyDown(edge, { key: 'ArrowRight' });
    expect(container.querySelector<HTMLElement>('#app-sidebar')!.style.width).toBe('256px');
    for (let i = 0; i < 20; i++) await fireEvent.keyDown(edge, { key: 'ArrowLeft' });
    expect(container.querySelector<HTMLElement>('#app-sidebar')!.style.width).toBe('180px');
    expect(document.documentElement.style.getPropertyValue('--sidebar-offset')).toBe('180px');
  });
});

describe('the hidden sidebar’s rail (ATM-771, ATM-807)', () => {
  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    dashboard.projects = [project('a', 'Alpha', summary(2))];
    dashboard.projectsLoaded = true;
    dashboard.sidebarOpen = false;
    appTabs.start('/projects/a/kanban');
    appTabs.open('/projects/a/reviews');
    // The reviews' tab pinned (now first) and shown
    appTabs.place(appTabs.tabs[1].id, true);
    appTabs.select(appTabs.tabs[0].id);
  });
  afterEach(() => {
    dashboard.sidebarOpen = true;
    history.replaceState(null, '', '/');
  });

  const rail = (container: HTMLElement) => container.querySelector<HTMLElement>('#app-sidebar-rail');
  const zone = (container: HTMLElement) => container.querySelector<HTMLElement>('.app-sidebar-zone')!;
  const railItems = (container: HTMLElement) =>
    [...container.querySelectorAll<HTMLElement>('.app-sidebar-rail-item')].map((b) => b.getAttribute('title'));

  it('hidden: the sidebar’s rows, its labels hidden (ATM-893): P, the pinned tabs, O, the open ones; the page leaves its room', () => {
    customization.value = withFeature(defaultCustomization(), 'workspaces', true);
    const { container } = render(Sidebar);
    expect(container.querySelector('#app-sidebar')).toBeNull();
    expect(railItems(container)).toEqual(['ALP - Code Reviews', 'ALP - Tasks']);
    // In the sidebar's order and boxes: the headings as P and O, each section's rows
    const parts = [...rail(container)!.querySelectorAll<HTMLElement>('.app-sidebar-heading, .app-sidebar-tab')].map(
      (el) => el.getAttribute('aria-label'),
    );
    expect(parts).toEqual(['Pinned', expect.stringMatching(/^ALP - /), 'Open', expect.stringMatching(/^ALP - /)]);
    expect([...rail(container)!.querySelectorAll('.app-sidebar-heading')].map((h) => h.textContent)).toEqual([
      'P',
      'O',
    ]);
    // The labels are there, for each row's line, but hidden
    for (const name of rail(container)!.querySelectorAll('.app-sidebar-name'))
      expect(name).toHaveAttribute('aria-hidden', 'true');
    // The workspace shown, at its bottom (ATM-843)
    const workspace = container.querySelector('#app-sidebar-rail-workspace')!;
    expect(workspace).toHaveAttribute('title', 'default');
    expect(workspace).toHaveTextContent('D');
    const reviews = container.querySelector('.app-sidebar-rail-item[title="ALP - Code Reviews"]')!;
    expect(reviews).toHaveAttribute('aria-label', 'ALP - Code Reviews (2 waiting for you)');
    expect(reviews).toHaveAttribute('aria-current', 'page');
    expect(document.documentElement.style.getPropertyValue('--sidebar-offset')).toBe('0px');
    expect(document.documentElement.style.getPropertyValue('--sidebar-rail')).toBe('44px');
    // With the Workspaces feature off, no workspace's mark (ATM-964)
    customization.value = withFeature(defaultCustomization(), 'workspaces', false);
    flushSync();
    expect(container.querySelector('#app-sidebar-rail-workspace')).toBeNull();
    customization.value = defaultCustomization();
  });

  it('the rail’s rows are the sidebar’s, in its order (ATM-893): the same tabs, pinned then open', () => {
    dashboard.sidebarOpen = true;
    const shown = render(Sidebar);
    const rows = [...shown.container.querySelectorAll<HTMLElement>('#app-sidebar .app-sidebar-tab')].map(
      (r) => r.dataset.tab,
    );
    shown.unmount();
    dashboard.sidebarOpen = false;
    const { container } = render(Sidebar);
    expect([...rail(container)!.querySelectorAll<HTMLElement>('.app-sidebar-tab')].map((r) => r.dataset.tab)).toEqual(
      rows,
    );
  });

  it('a click on an icon shows its tab', async () => {
    const { container } = render(Sidebar);
    await fireEvent.click(container.querySelector('.app-sidebar-rail-item[title="ALP - Tasks"]')!);
    expect(appTabs.current?.address).toBe('/projects/a/kanban');
  });

  it('the pointer resting on it shows the whole sidebar over the page, which keeps its room; leaving hides it, unsaved', async () => {
    vi.useFakeTimers();
    const { container } = render(Sidebar);
    await fireEvent.mouseEnter(zone(container));
    await vi.advanceTimersByTimeAsync(200);
    expect(container.querySelector('#app-sidebar')).toBeNull();
    await vi.advanceTimersByTimeAsync(100);
    vi.useRealTimers();
    expect(container.querySelector('#app-sidebar')).toHaveClass('peeking');
    expect(document.documentElement.style.getPropertyValue('--sidebar-offset')).toBe('0px');
    await fireEvent.mouseLeave(zone(container));
    expect(container.querySelector('#app-sidebar')).toBeNull();
    expect(dashboard.sidebarOpen).toBe(false);
  });

  it('the keyboard’s focus in it shows it; the focus leaving, or Escape, hides it; a click’s focus doesn’t', async () => {
    const { container } = render(Sidebar);
    const icon = container.querySelector<HTMLElement>('.app-sidebar-rail-item')!;
    await fireEvent.focusIn(icon);
    expect(container.querySelector('#app-sidebar')).not.toBeNull();
    await fireEvent.focusOut(icon, { relatedTarget: document.body });
    expect(container.querySelector('#app-sidebar')).toBeNull();
    await fireEvent.focusIn(icon);
    await fireEvent.keyDown(zone(container), { key: 'Escape' });
    expect(container.querySelector('#app-sidebar')).toBeNull();
    await fireEvent.pointerDown(icon);
    await fireEvent.focusIn(icon);
    expect(container.querySelector('#app-sidebar')).toBeNull();
  });

  it('shown again (Show Sidebar), no rail; the sidebar takes its room', () => {
    const { container } = render(Sidebar);
    dashboard.sidebarOpen = true;
    flushSync();
    expect(rail(container)).toBeNull();
    expect(container.querySelector('#app-sidebar')).not.toHaveClass('peeking');
    expect(document.documentElement.style.getPropertyValue('--sidebar-rail')).toBe('0px');
  });
});

// The sidebar's Projects section (ATM-904, docs/ui-simplification-design.md §3.1): the workspace's projects, then All
// Projects, each a tab that is always there
describe('the Projects section (ATM-904)', () => {
  const projectRows = (container: HTMLElement) =>
    [...container.querySelectorAll<HTMLElement>('#app-sidebar-projects .app-sidebar-row')].map((r) => ({
      name: r.querySelector('.app-sidebar-name')?.textContent,
      badge: r.querySelector('.app-sidebar-badge')?.textContent ?? null,
    }));
  const rowOf = (container: HTMLElement, home: string) =>
    container.querySelector<HTMLElement>(`#app-sidebar-projects [data-row="${home}"]`)!;
  const select = (container: HTMLElement, home: string) =>
    rowOf(container, home).querySelector<HTMLElement>('.app-sidebar-tab-select')!;
  let reload: ReturnType<typeof vi.spyOn>;

  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    changes.moves = [];
    changes.answer = { ok: true, body: {} };
    dashboard.workspaceNotice = null;
    dashboard.projects = [
      project('a', 'Alpha', summary(2, 3)),
      project('b', 'Beta', null),
      project('c', 'Gamma', null),
    ];
    dashboard.projectsLoaded = true;
    dashboard.sidebarOpen = true;
    appTabs.start('/projects/a/inbox');
    appTabs.syncRows('default', ['a', 'b', 'c', '*']);
    reload = vi.spyOn(dashboard.loader, 'reload').mockResolvedValue(undefined);
  });
  afterEach(() => {
    reload.mockRestore();
    dashboard.sidebarOpen = true;
    history.replaceState(null, '', '/');
  });

  it('above Pinned: each project, named with its key, its badge what waits on you there; All Projects last, set apart', () => {
    const { container } = render(Sidebar);
    expect(container.querySelector('#app-sidebar-projects-heading')).toHaveTextContent('Projects');
    expect(projectRows(container)).toEqual([
      { name: 'ALP · Alpha', badge: '2' },
      { name: 'Beta', badge: null },
      { name: 'Gamma', badge: null },
      { name: 'All Projects', badge: '2' },
    ]);
    // What Settings counts (ATM-1094): code reviews not counted, then no count on the rows at all
    dashboard.setNeedsYouChoice({ code_reviews: false });
    flushSync();
    expect(projectRows(container)[0].badge).toBeNull();
    dashboard.setNeedsYouChoice({ code_reviews: true });
    dashboard.setNeedsYouTab(false);
    flushSync();
    expect(projectRows(container).map((r) => r.badge)).toEqual([null, null, null, null]);
    dashboard.setNeedsYouTab(true);
    flushSync();
    const order = [...container.querySelectorAll('#app-sidebar-projects, #app-sidebar-pinned')];
    expect(order.map((el) => el.id)).toEqual(['app-sidebar-projects', 'app-sidebar-pinned']);
    expect(rowOf(container, '*')).toHaveClass('all');
    expect(rowOf(container, 'a')).not.toHaveClass('all');
    // A project's logo, or its monogram; All Projects' grid
    expect(rowOf(container, 'a').querySelector('.project-logo')).not.toBeNull();
    expect(rowOf(container, '*').querySelector('.project-logo')).toBeNull();
    // Always there: no ×, no snowflake; not among Pinned or Open
    expect(
      rowOf(container, 'a').querySelector('.app-sidebar-tab-close, .app-sidebar-tab-freeze, .app-sidebar-tab-pin'),
    ).toBeNull();
    expect(rows(container, 'open')).toEqual(['ALP - Inbox']);
  });

  it('a row is a tab: a click shows it, selected, named by its name, found by the right-click menu', async () => {
    const { container } = render(Sidebar);
    const tab = select(container, 'b');
    expect(tab).toHaveAttribute('role', 'tab');
    expect(tab).toHaveAttribute('aria-selected', 'false');
    expect(tab.id).toBe(`app-tab-${appTabs.row('b')!.id}`);
    expect(document.getElementById(tab.getAttribute('aria-labelledby')!)).toHaveTextContent('Beta');
    await fireEvent.click(tab);
    expect(appTabs.current?.home).toBe('b');
    expect(rowOf(container, 'b')).toHaveClass('current');
    expect(tab).toHaveAttribute('aria-selected', 'true');
    expect(tab).toHaveAttribute('tabindex', '0');
  });

  it('no section without rows (the workspace has no projects)', () => {
    appTabs.syncRows('default', []);
    const { container } = render(Sidebar);
    expect(container.querySelector('#app-sidebar-projects')).toBeNull();
    expect(container.querySelector('#app-sidebar-projects-heading')).toBeNull();
  });

  it('⌥↓ and ⌥↑ move a project a place in the workspace’s order, said aloud; never past the ends or All Projects', async () => {
    const { container } = render(Sidebar);
    await fireEvent.keyDown(select(container, 'a'), { key: 'ArrowDown', altKey: true });
    expect(changes.moves).toEqual([['default', 'a', 'c']]);
    await vi.waitFor(() => expect(reload).toHaveBeenCalled());
    expect(container.querySelector('#app-sidebar-projects-moved')).toHaveTextContent('ALP · Alpha moved before Gamma');
    await fireEvent.keyDown(select(container, 'b'), { key: 'ArrowDown', altKey: true });
    // One down from the middle: past the last, so last
    expect(changes.moves.at(-1)).toEqual(['default', 'b', null]);
    await fireEvent.keyDown(select(container, 'c'), { key: 'ArrowUp', altKey: true });
    expect(changes.moves.at(-1)).toEqual(['default', 'c', 'b']);
    await vi.waitFor(() =>
      expect(container.querySelector('#app-sidebar-projects-moved')).toHaveTextContent('Gamma moved before Beta'),
    );
    const made = changes.moves.length;
    // The first up, the last down, All Projects, an arrow without ⌥, another key with it: no move
    await fireEvent.keyDown(select(container, 'a'), { key: 'ArrowUp', altKey: true });
    await fireEvent.keyDown(select(container, 'c'), { key: 'ArrowDown', altKey: true });
    await fireEvent.keyDown(select(container, '*'), { key: 'ArrowUp', altKey: true });
    await fireEvent.keyDown(select(container, 'b'), { key: 'ArrowDown' });
    await fireEvent.keyDown(select(container, 'b'), { key: 'Enter', altKey: true });
    expect(changes.moves).toHaveLength(made);
  });

  it('a move to the last place says so; one atm refuses says why and reloads nothing', async () => {
    const { container } = render(Sidebar);
    await fireEvent.keyDown(select(container, 'b'), { key: 'ArrowDown', altKey: true });
    await vi.waitFor(() =>
      expect(container.querySelector('#app-sidebar-projects-moved')).toHaveTextContent('Beta moved to the end'),
    );
    reload.mockClear();
    changes.answer = { ok: false, message: 'no project b here' };
    await fireEvent.keyDown(select(container, 'b'), { key: 'ArrowUp', altKey: true });
    await vi.waitFor(() => expect(dashboard.workspaceNotice).toBe('no project b here'));
    expect(reload).not.toHaveBeenCalled();
  });

  it('dragged, a project’s row moves among the projects’ rows only; All Projects stays; nothing else goes there', async () => {
    appTabs.open('/projects/b/kanban');
    const { container } = render(Sidebar);
    const drag = async (from: HTMLElement, to: HTMLElement) => {
      const button = from.querySelector<HTMLElement>('.app-sidebar-tab-select')!;
      const pointAt = document.elementFromPoint;
      document.elementFromPoint = () =>
        to.classList.contains('app-sidebar-tab') ? to.querySelector('.app-sidebar-tab-select') : to;
      await fireEvent.pointerDown(button, { button: 0, pointerId: 1, clientY: 0 });
      await fireEvent.pointerMove(button, { pointerId: 1, clientY: -10 });
      await fireEvent.pointerUp(button, { pointerId: 1, clientY: -10 });
      document.elementFromPoint = pointAt;
    };
    // Gamma dropped on Alpha's upper half: before it
    await drag(rowOf(container, 'c'), rowOf(container, 'a'));
    expect(changes.moves).toEqual([['default', 'c', 'a']]);
    // Alpha on the section's free space: last
    await drag(rowOf(container, 'a'), container.querySelector('#app-sidebar-projects')!);
    expect(changes.moves.at(-1)).toEqual(['default', 'a', null]);
    // Alpha on All Projects: last too (All Projects isn't a place among the projects)
    await drag(rowOf(container, 'a'), rowOf(container, '*'));
    expect(changes.moves.at(-1)).toEqual(['default', 'a', null]);
    const made = changes.moves.length;
    // Alpha on Beta's upper half, the place it is in: no move
    await drag(rowOf(container, 'a'), rowOf(container, 'b'));
    // All Projects isn't dragged; a row dropped in Pinned or an open tab in Projects goes nowhere
    await drag(rowOf(container, '*'), rowOf(container, 'a'));
    await drag(rowOf(container, 'b'), container.querySelector('#app-sidebar-pinned')!);
    await drag(row(container, '/projects/b/kanban'), rowOf(container, 'a'));
    expect(changes.moves).toHaveLength(made);
    expect(appTabs.tabs.filter((t) => t.pinned)).toEqual([]);
    expect(appTabs.rowCount).toBe(4);
  });

  it('hidden, the rail shows each row’s mark on its line, its badge as a dot; a click shows it', async () => {
    dashboard.sidebarOpen = false;
    const { container } = render(Sidebar);
    const rail = container.querySelector<HTMLElement>('#app-sidebar-rail')!;
    const items = [...rail.querySelectorAll<HTMLElement>('[data-rail-section="projects"] .app-sidebar-row')];
    expect(items.map((i) => i.getAttribute('aria-label'))).toEqual([
      'ALP · Alpha (2 waiting for you)',
      'Beta',
      'Gamma',
      'All Projects (2 waiting for you)',
    ]);
    expect(items[0].querySelector('.project-logo')).not.toBeNull();
    // Its heading's line kept, as the sidebar's, unseen: first in the rail
    expect(rail.querySelector('.app-sidebar-heading, [data-rail-section="projects"]')).toHaveClass(
      'app-sidebar-heading',
    );
    await fireEvent.click(items[2]);
    expect(appTabs.current?.home).toBe('c');
  });
});

// ATM-1092: remote projects under a header per machine, as herdr's, each moving only within its group
describe('the Projects section’s machines (ATM-1092)', () => {
  const rowOf = (container: HTMLElement, home: string) =>
    container.querySelector<HTMLElement>(`#app-sidebar-projects [data-row="${home}"]`)!;
  const select = (container: HTMLElement, home: string) =>
    rowOf(container, home).querySelector<HTMLElement>('.app-sidebar-tab-select')!;
  // Build box said it runs Linux; Home hasn't said
  const remoteHome = (project: string, machine: string, workspace = 'default'): RemoteHome => ({
    machine,
    machineName: machine === 'box' ? 'Build box' : 'Home',
    ...(machine === 'box' ? { machineOs: 'linux' as const } : {}),
    workspace,
    project,
  });
  let reload: ReturnType<typeof vi.spyOn>;

  beforeEach(() => {
    changes.moves = [];
    changes.remoteMoves = [];
    changes.answer = { ok: true, body: {} };
    dashboard.workspaceNotice = null;
    dashboard.projects = [
      project('a', 'Alpha', null),
      project('b', 'Beta', null),
      project('x@box', 'Xray @ Build box', null),
      project('y@box', 'Yank @ Build box', null),
      project('w@home', 'Whole @ Home', null),
    ];
    setRemoteHomes([
      ['x@box', remoteHome('x', 'box')],
      ['y@box', remoteHome('y', 'box')],
      ['w@home', remoteHome('w', 'home', 'all')],
    ]);
    dashboard.remote = [
      { machine: 'box', machineName: 'Build box', workspace: 'default', all: false, id: 'x', name: 'Xray' },
      { machine: 'box', machineName: 'Build box', workspace: 'default', all: false, id: 'y', name: 'Yank' },
      { machine: 'home', machineName: 'Home', workspace: 'all', all: true, id: null, name: null },
    ];
    dashboard.projectsLoaded = true;
    dashboard.sidebarOpen = true;
    appTabs.start('/projects/a/kanban');
    appTabs.syncRows('default', ['a', 'b', 'x@box', 'y@box', 'w@home', '*']);
    reload = vi.spyOn(dashboard.loader, 'reload').mockResolvedValue(undefined);
  });
  afterEach(() => {
    reload.mockRestore();
    setRemoteHomes([]);
    dashboard.remote = [];
    history.replaceState(null, '', '/');
  });

  it('the local projects first, then each machine’s under its name; a row says its machine only to a screen reader', () => {
    const { container } = render(Sidebar);
    const lines = [...container.querySelectorAll<HTMLElement>('#app-sidebar-projects > *')].map((el) =>
      el.classList.contains('app-sidebar-machine')
        ? `[${el.textContent}]`
        : el.querySelector('.app-sidebar-name')!.textContent,
    );
    expect(lines).toEqual([
      'Alpha',
      'Beta',
      '[Build box]',
      'Xray, on Build box',
      'Yank, on Build box',
      '[Home]',
      'Whole, on Home',
      'All Projects',
    ]);
    expect(rowOf(container, 'x@box').querySelector('.app-sidebar-name .visually-hidden')).toHaveTextContent(
      ', on Build box',
    );
    expect(rowOf(container, 'x@box')).toHaveAttribute('title', 'Xray');
    expect(container.querySelector('.app-sidebar-machine')).toHaveAttribute('aria-hidden', 'true');
  });

  it('a machine’s header has its system’s icon, a server while it hasn’t said', () => {
    const { container } = render(Sidebar);
    const headers = [...container.querySelectorAll('#app-sidebar-projects .app-sidebar-machine')];
    expect(headers.map((el) => el.getAttribute('data-machine-icon'))).toEqual(['square-terminal', 'server']);
    expect(headers.map((el) => el.querySelector('svg')?.getAttribute('class'))).toEqual([
      'icon icon-square-terminal',
      'icon icon-server',
    ]);
  });

  it('⌥↑ ⌥↓ move a remote project within its machine’s, by its ID there; never out of its group', async () => {
    const { container } = render(Sidebar);
    await fireEvent.keyDown(select(container, 'y@box'), { key: 'ArrowUp', altKey: true });
    expect(changes.remoteMoves).toEqual([['default', 'box default y', 'x']]);
    await vi.waitFor(() => expect(reload).toHaveBeenCalled());
    await fireEvent.keyDown(select(container, 'x@box'), { key: 'ArrowDown', altKey: true });
    expect(changes.remoteMoves.at(-1)).toEqual(['default', 'box default x', null]);
    const made = changes.remoteMoves.length;
    // Its machine's first up, its last down, the last local one down: no move
    await fireEvent.keyDown(select(container, 'x@box'), { key: 'ArrowUp', altKey: true });
    await fireEvent.keyDown(select(container, 'y@box'), { key: 'ArrowDown', altKey: true });
    await fireEvent.keyDown(select(container, 'b'), { key: 'ArrowDown', altKey: true });
    expect(changes.remoteMoves).toHaveLength(made);
    expect(changes.moves).toEqual([]);
    // All of a machine workspace's follows the machine's order: no keys, no move
    expect(select(container, 'w@home')).not.toHaveAttribute('aria-keyshortcuts');
    await fireEvent.keyDown(select(container, 'w@home'), { key: 'ArrowUp', altKey: true });
    expect(changes.remoteMoves).toHaveLength(made);
  });

  it('dragged, a row lands only within its group: a remote one among its machine’s, a local one among the local', async () => {
    const { container } = render(Sidebar);
    const drag = async (from: HTMLElement, to: HTMLElement) => {
      const button = from.querySelector<HTMLElement>('.app-sidebar-tab-select')!;
      const pointAt = document.elementFromPoint;
      document.elementFromPoint = () => to.querySelector('.app-sidebar-tab-select');
      await fireEvent.pointerDown(button, { button: 0, pointerId: 1, clientY: 0 });
      await fireEvent.pointerMove(button, { pointerId: 1, clientY: -10 });
      await fireEvent.pointerUp(button, { pointerId: 1, clientY: -10 });
      document.elementFromPoint = pointAt;
    };
    await drag(rowOf(container, 'y@box'), rowOf(container, 'x@box'));
    expect(changes.remoteMoves).toEqual([['default', 'box default y', 'x']]);
    await drag(rowOf(container, 'b'), rowOf(container, 'a'));
    expect(changes.moves).toEqual([['default', 'b', 'a']]);
    // Across groups, or a row of all of a workspace's: nowhere
    await drag(rowOf(container, 'x@box'), rowOf(container, 'a'));
    await drag(rowOf(container, 'a'), rowOf(container, 'y@box'));
    await drag(rowOf(container, 'w@home'), rowOf(container, 'x@box'));
    expect(changes.remoteMoves).toHaveLength(1);
    expect(changes.moves).toHaveLength(1);
  });

  it('hidden, the rail keeps each header’s line and names each row with its machine', () => {
    dashboard.sidebarOpen = false;
    const { container } = render(Sidebar);
    const rail = container.querySelector<HTMLElement>('#app-sidebar-rail [data-rail-section="projects"]')!;
    expect([...rail.querySelectorAll('.app-sidebar-machine.rail')].map((el) => el.getAttribute('title'))).toEqual([
      'Build box',
      'Home',
    ]);
    expect([...rail.querySelectorAll('.app-sidebar-machine.rail .icon')].map((el) => el.getAttribute('class'))).toEqual(
      ['icon icon-square-terminal', 'icon icon-server'],
    );
    expect(rail.querySelector('[data-row="x@box"]')).toHaveAttribute('aria-label', 'Xray, on Build box');
  });
});

describe('what Settings ▸ Sidebar asks it to show (ATM-1091)', () => {
  /** A section's project headers, by name, and its tabs, by the title shown */
  const layout = (container: HTMLElement, section: 'pinned' | 'open') =>
    [
      ...container.querySelectorAll<HTMLElement>(
        `#app-sidebar-${section} > .app-sidebar-group, #app-sidebar-${section} > .app-sidebar-tab`,
      ),
    ].map((el) =>
      el.classList.contains('app-sidebar-group')
        ? `[${el.textContent?.trim()}]`
        : el.querySelector('.app-sidebar-name')!.firstChild!.textContent,
    );
  /** An Open tab's accessible name (All Projects' row shows `/projects` too) */
  const labelOf = (container: HTMLElement, address: string) =>
    document.getElementById(
      container
        .querySelector(`#app-sidebar-open [data-address="${address}"] .app-sidebar-tab-select`)!
        .getAttribute('aria-labelledby')!,
    )!.textContent;

  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    dashboard.projects = [project('a', 'Alpha', summary()), project('b', 'Beta', null)];
    dashboard.projectsLoaded = true;
    dashboard.sidebarOpen = true;
    appTabs.start('/projects/a/kanban');
    appTabs.syncRows('default', ['a', 'b', '*']);
    appTabs.open('/projects/b/kanban');
    appTabs.open('/projects');
    appTabs.open('/projects/a/inbox');
    appTabs.select(appTabs.tabs.find((t) => t.address === '/projects/a/kanban')!.id);
  });
  afterEach(() => {
    dashboard.setSidebarStripe(true);
    dashboard.setSidebarProjectName('both');
    layoutBoth('titled');
    dashboard.sidebarOpen = true;
    history.replaceState(null, '', '/');
  });

  it('kept, and read back as before for anything it doesn’t know', () => {
    dashboard.setSidebarStripe(false);
    dashboard.setSidebarProjectName('name');
    dashboard.setSidebarTabLayout('pinned', 'grouped');
    expect(JSON.parse(localStorage.getItem('atm-dashboard')!)).toMatchObject({
      sidebarStripe: false,
      sidebarProjectName: 'name',
      sidebarTabLayouts: { pinned: 'grouped', open: 'titled' },
    });
    dashboard.setSidebarProjectName('initials');
    dashboard.setSidebarTabLayout('pinned', 'stacked');
    expect([dashboard.sidebarProjectName, dashboard.sidebarTabLayouts.pinned]).toEqual(['both', 'titled']);
  });

  it('Pinned grouped and Open titled, each by its own setting (ATM-1151)', () => {
    appTabs.place(appTabs.tabs.find((t) => t.address === '/projects/a/inbox')!.id, true);
    dashboard.setSidebarTabLayout('pinned', 'grouped');
    const { container } = render(Sidebar);
    expect(layout(container, 'pinned')).toEqual(['[ALP · Alpha]', 'Inbox']);
    expect(layout(container, 'open')).not.toContain('[ALP · Alpha]');
    expect(layout(container, 'open')).toContain('ALP - Tasks');
    // And the other way around
    layoutBoth('titled');
    dashboard.setSidebarTabLayout('open', 'grouped');
    flushSync();
    expect(layout(container, 'pinned')).toEqual(['ALP - Inbox']);
    expect(layout(container, 'open')[0]).toBe('[ALP · Alpha]');
  });

  it('the color stripe off: no tab has its project’s color at its edge', () => {
    dashboard.setSidebarStripe(false);
    const { container } = render(Sidebar);
    expect(row(container, '/projects/a/inbox').querySelector('.app-sidebar-tab-mark')).toBeNull();
    expect(row(container, '/projects/a/inbox').style.getPropertyValue('--project-color')).toBe('');
  });

  it.each([
    ['both', 'ALP · Alpha', 'ALP - Inbox'],
    ['key', 'ALP', 'ALP - Inbox'],
    ['name', 'Alpha', 'Alpha - Inbox'],
  ] as const)('project names %s: its row %j, its tab %j; a project without a key, its name', (shown, rowName, tab) => {
    dashboard.setSidebarProjectName(shown);
    const { container } = render(Sidebar);
    const name = (home: string) =>
      container.querySelector(`#app-sidebar-projects [data-row="${home}"] .app-sidebar-name`)?.textContent;
    expect(name('a')).toBe(rowName);
    expect(name('b')).toBe('Beta');
    expect(rows(container, 'open')).toContain(tab);
  });

  it('grouped: each project’s tabs under its name, in the order of its first tab, titled without it; the rest under Other', () => {
    layoutBoth('grouped');
    const { container } = render(Sidebar);
    expect(layout(container, 'open')).toEqual([
      '[ALP · Alpha]',
      'Tasks',
      'Inbox',
      '[Beta]',
      'Tasks',
      '[Other]',
      'All - Overview',
    ]);
    // A screen reader hears the project with each tab; the headers are for the eye only
    expect(labelOf(container, '/projects/a/inbox')).toBe('Inbox, ALP · Alpha');
    expect(labelOf(container, '/projects')).toBe('All - Overview');
    expect(container.querySelector('#app-sidebar-open .app-sidebar-group')).toHaveAttribute('aria-hidden', 'true');
    // The header is its project's logo and name; its tabs carry the color, the header none
    expect(container.querySelector('[data-group="a"] .project-logo')).not.toBeNull();
    expect(container.querySelector('[data-group="a"] .app-sidebar-tab-mark')).toBeNull();
    expect(row(container, '/projects/a/inbox').querySelector('.app-sidebar-tab-mark')).not.toBeNull();
    // The names follow Project names
    dashboard.setSidebarProjectName('name');
    flushSync();
    expect(layout(container, 'open').slice(0, 2)).toEqual(['[Alpha]', 'Tasks']);
  });

  it('grouped, Pinned too; a tab dragged lands within its project’s group, never inside another’s', async () => {
    layoutBoth('grouped');
    const { container } = render(Sidebar);
    const drag = async (from: string, to: HTMLElement) => {
      const button = tabOf(container, from);
      const pointAt = document.elementFromPoint;
      document.elementFromPoint = () =>
        to.classList.contains('app-sidebar-tab') ? to.querySelector('.app-sidebar-tab-select') : to;
      await fireEvent.pointerDown(button, { button: 0, pointerId: 1, clientY: 0 });
      await fireEvent.pointerMove(button, { pointerId: 1, clientY: -10 });
      await fireEvent.pointerUp(button, { pointerId: 1, clientY: -10 });
      document.elementFromPoint = pointAt;
    };
    const addresses = () => appTabs.tabs.filter((t) => !t.home).map((t) => t.address);
    const before = addresses();
    // Beta's tab onto Alpha's Inbox (its upper half: inside Alpha's group): nowhere
    await drag('/projects/b/kanban', row(container, '/projects/a/inbox'));
    expect(addresses()).toEqual(before);
    // Alpha's Inbox onto its Tasks: before it
    await drag('/projects/a/inbox', row(container, '/projects/a/kanban'));
    expect(layout(container, 'open').slice(0, 3)).toEqual(['[ALP · Alpha]', 'Inbox', 'Tasks']);
    // Into Pinned, on its free space: pinned, under its own header there
    await drag('/projects/b/kanban', container.querySelector('#app-sidebar-pinned')!);
    expect(layout(container, 'pinned')).toEqual(['[Beta]', 'Tasks']);
    expect(layout(container, 'open')).not.toContain('[Beta]');
  });

  it('grouped and hidden, the rail keeps each header’s line, its logo alone, named by its title', () => {
    layoutBoth('grouped');
    dashboard.sidebarOpen = false;
    const { container } = render(Sidebar);
    const rail = container.querySelector<HTMLElement>('#app-sidebar-rail [data-rail-section="open"]')!;
    expect([...rail.querySelectorAll('.app-sidebar-group.rail')].map((el) => el.getAttribute('title'))).toEqual([
      'ALP · Alpha',
      'Beta',
      'Other',
    ]);
    expect(rail.querySelector('.app-sidebar-group.rail .app-sidebar-machine-name')).toBeNull();
    // The tabs in the sidebar's order: Alpha's two first
    expect([...rail.querySelectorAll<HTMLElement>('.app-sidebar-rail-item')].map((el) => el.title)).toEqual([
      'ALP - Tasks',
      'ALP - Inbox',
      'Beta - Tasks',
      'All - Overview',
    ]);
  });
});

/** Pinned and Open both laid out `layout` (ATM-1151) */
function layoutBoth(layout: string) {
  dashboard.setSidebarTabLayout('pinned', layout);
  dashboard.setSidebarTabLayout('open', layout);
}

describe('card tabs (Settings ▸ Sidebar ▸ Tab size, ATM-1110)', () => {
  /** The Open tabs shown as cards: each one's id line, the title under it, its status as a screen reader hears it */
  const cards = (container: HTMLElement) =>
    [...container.querySelectorAll<HTMLElement>('#app-sidebar-open .app-sidebar-tab.card')].map((el) => [
      el.querySelector('.app-sidebar-name')!.firstChild!.textContent,
      el.querySelector('.app-sidebar-card-title')!.firstChild!.textContent,
      el.querySelector('.app-sidebar-card-status')?.getAttribute('title') ?? null,
    ]);

  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    dashboard.projects = [project('a', 'Alpha', summary()), project('b', 'Beta', null)];
    dashboard.projectsLoaded = true;
    dashboard.sidebarOpen = true;
    // Alpha shown: its tasks loaded, one of its reviews listed and one of its documents read
    loadIntoDashboard({
      meta: { project: 'Alpha' },
      tasks: [{ id: 'ALP-3', name: 'Sign in with a passkey', type: 'feature', status: 'in_progress' }],
    } as TasksFile);
    dashboard.projectId = 'a';
    learnReviews('a', [{ reference: 'CR-7', status: 'approved', title: 'The new sign-in' }]);
    learnDocuments('a', [{ path: 'docs/sign-in.md', title: 'Signing in' }]);
    appTabs.start('/projects/a/kanban');
    appTabs.syncRows('default', ['a', 'b', '*']);
    for (const address of [
      '/projects/a/tasks/ALP-3',
      '/projects/a/reviews/CR-7',
      '/projects/a/documents/docs/sign-in.md',
      '/projects/a/reviews/CR-9',
      '/projects/b/tasks/BET-1',
    ])
      appTabs.open(address);
    appTabs.select(appTabs.tabs.find((t) => t.address === '/projects/a/kanban')!.id);
  });
  afterEach(() => {
    dashboard.setSidebarTabSize('minimal');
    layoutBoth('titled');
    dashboard.projectId = null;
    dashboard.sidebarOpen = true;
    history.replaceState(null, '', '/');
  });

  it('minimal, as before: every tab one line', () => {
    const { container } = render(Sidebar);
    expect(container.querySelector('.app-sidebar-tab.card')).toBeNull();
    expect(container.querySelector('.app-sidebar-card-title')).toBeNull();
  });

  it('cards: a task’s, a review’s and a document’s tab show its title, the first two their status; the rest stay one line', async () => {
    dashboard.setSidebarTabSize('card');
    const { container } = render(Sidebar);
    // A task's, once atm answers for it (ATM-1239)
    await shown();
    expect(cards(container)).toEqual([
      ['ALP-3', 'Sign in with a passkey', 'In Progress'],
      ['ALP - CR-7', 'The new sign-in', 'Approved'],
      ['ALP - sign-in.md', 'Signing in', null],
    ]);
    // A review not listed yet, a project not loaded, and a page with no title of its own: one line
    for (const address of ['/projects/a/reviews/CR-9', '/projects/b/tasks/BET-1', '/projects/a/kanban'])
      expect(row(container, address)).not.toHaveClass('card');
    // In its status's color, as the Kanban and the reviews list color it
    expect(
      row(container, '/projects/a/reviews/CR-7').querySelector<HTMLElement>('.app-sidebar-card-status')!.style.color,
    ).toBe('var(--green)');
    // A screen reader hears the title and the status as the tab's description
    const button = tabOf(container, '/projects/a/tasks/ALP-3');
    expect(document.getElementById(button.getAttribute('aria-describedby')!)!.textContent).toBe(
      'Sign in with a passkey, In Progress',
    );
    expect(tabOf(container, '/projects/a/reviews/CR-9')).not.toHaveAttribute('aria-describedby');
  });

  it('a tab whose item the page learns of becomes a card then, and follows what changes', async () => {
    // (A review of its own: what the page knows is the page's, for every test after this one)
    appTabs.open('/projects/a/reviews/CR-11');
    dashboard.setSidebarTabSize('card');
    const { container } = render(Sidebar);
    await shown();
    expect(row(container, '/projects/a/reviews/CR-11')).not.toHaveClass('card');
    learnReviews('a', [{ reference: 'CR-11', status: 'changes_requested', title: 'Passkeys' }]);
    learnReviews('a', [{ reference: 'CR-7', status: 'closed', title: 'The new sign-in' }]);
    flushSync();
    // (Opened beside the tab shown: the first)
    expect(cards(container)).toEqual([
      ['ALP - CR-11', 'Passkeys', 'Changes asked'],
      ['ALP-3', 'Sign in with a passkey', 'In Progress'],
      ['ALP - CR-7', 'The new sign-in', 'Closed'],
      ['ALP - sign-in.md', 'Signing in', null],
    ]);
  });

  it('grouped too, under its project’s header, titled without it', async () => {
    dashboard.setSidebarTabSize('card');
    layoutBoth('grouped');
    const { container } = render(Sidebar);
    await shown();
    expect(cards(container).map(([name, title]) => [name, title])).toEqual([
      ['ALP-3', 'Sign in with a passkey'],
      ['CR-7', 'The new sign-in'],
      ['sign-in.md', 'Signing in'],
    ]);
  });

  it('hidden, the rail keeps its icons, one line each', () => {
    dashboard.setSidebarTabSize('card');
    dashboard.sidebarOpen = false;
    const { container } = render(Sidebar);
    expect(container.querySelector('#app-sidebar-rail .card, #app-sidebar-rail .app-sidebar-card-title')).toBeNull();
  });
});
