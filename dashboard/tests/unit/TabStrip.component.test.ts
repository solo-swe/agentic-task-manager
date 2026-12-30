import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { appTabs, type AppTab } from '../../src/lib/app-tabs.svelte';
import TabStrip from '../../src/lib/shell/zoom/TabStrip.svelte';
import { dashboard } from '../../src/lib/state.svelte';

vi.mock('../../src/lib/navigation', async (actual) => ({
  ...(await actual()),
  showTab: vi.fn(),
  rememberScroll: vi.fn(),
}));

const tab = (id: string, address: string, pinned = false): AppTab => ({
  id,
  address,
  history: { entries: [{ address, state: {} }], at: 0 },
  ...(pinned ? { pinned: true } : {}),
});

const strip = (container: HTMLElement) =>
  [...container.querySelectorAll<HTMLElement>('.strip-tab')].map((t) => [
    t.dataset.tab,
    t.querySelector('.strip-tab-title')?.textContent ?? null,
    t.querySelector('.strip-tab-close') !== null,
  ]);

describe('the zoom shell’s tab strip (ATM-1448)', () => {
  beforeEach(() => {
    Element.prototype.scrollIntoView = vi.fn();
    dashboard.workspaces = [{ id: 'default', projects: 2 }];
    dashboard.projects = [
      { id: 'atm', name: 'atm', path: '/a', missing: false, summary: null },
      { id: 'sdb', name: 'sidedb', path: '/b', missing: false, summary: null },
    ] as unknown as typeof dashboard.projects;
    appTabs.strip = true;
    appTabs.tabs = [
      tab('x1', '/projects/atm/reviews/CR-612', true),
      tab('x2', '/projects/atm/kanban'),
      tab('x3', '/projects/sdb/list'),
    ];
    appTabs.active = 'x2';
  });
  afterEach(() => {
    appTabs.tabs = [];
    appTabs.active = '';
    appTabs.strip = false;
    dashboard.projects = [];
    dashboard.workspaces = [{ id: 'default', projects: 0 }];
  });

  it('should show the pinned first as their icons alone, the others with their names and ×', () => {
    const { container } = render(TabStrip);
    expect(strip(container)).toEqual([
      ['x1', null, false],
      ['x2', 'Kanban · atm', true],
      ['x3', 'Task List · sidedb', true],
    ]);
  });

  it('should mark the tab shown as selected, the only one a Tab stop, its crumbs on hover', () => {
    const { container } = render(TabStrip);
    const tabs = [...container.querySelectorAll<HTMLElement>('[role="tab"]')];
    expect(tabs.map((t) => t.getAttribute('aria-selected'))).toEqual(['false', 'true', 'false']);
    expect(tabs.map((t) => t.tabIndex)).toEqual([-1, 0, -1]);
    expect(container.querySelector('[data-tab="x3"]')?.getAttribute('title')).toBe('atm › sidedb › Task List');
  });

  it('a click on a tab should show it', async () => {
    const { container } = render(TabStrip);
    await fireEvent.click(container.querySelector('#app-tab-x3')!);
    expect(appTabs.active).toBe('x3');
  });

  it('a middle click should close a tab but not a pinned one, and × should close it', async () => {
    const { container } = render(TabStrip);
    await fireEvent(container.querySelector('#app-tab-x1')!, new MouseEvent('auxclick', { button: 1, bubbles: true }));
    await fireEvent(container.querySelector('#app-tab-x3')!, new MouseEvent('auxclick', { button: 1, bubbles: true }));
    expect(appTabs.tabs.map((t) => t.id)).toEqual(['x1', 'x2']);
    await fireEvent.click(container.querySelector('[data-tab="x2"] .strip-tab-close')!);
    expect(appTabs.tabs.map((t) => t.id)).toEqual(['x1']);
  });

  it('+ should open a new tab on Workspaces right of the tab shown, and show it', async () => {
    const { container } = render(TabStrip);
    await fireEvent.click(container.querySelector('#tab-strip-new')!);
    expect(appTabs.tabs.map((t) => t.address)).toEqual([
      '/projects/atm/reviews/CR-612',
      '/projects/atm/kanban',
      '/workspaces',
      '/projects/sdb/list',
    ]);
    expect(appTabs.current?.address).toBe('/workspaces');
  });

  it('all tabs ▾ should list every tab, the filter keeping those whose name has what is typed', async () => {
    const { container } = render(TabStrip);
    const trigger = container.querySelector<HTMLElement>('#tab-strip-all')!;
    await fireEvent.pointerDown(trigger, { button: 0, pointerType: 'mouse' });
    await fireEvent.pointerUp(trigger, { button: 0, pointerType: 'mouse' });
    const menu = await waitFor(() => {
      const found = document.querySelector('#tab-strip-all-menu');
      expect(found).not.toBeNull();
      return found!;
    });
    const listed = () => [...menu.querySelectorAll<HTMLElement>('.strip-all-tab')].map((t) => t.dataset.tab);
    expect(listed()).toEqual(['x1', 'x2', 'x3']);
    await fireEvent.input(menu.querySelector('#tab-strip-filter')!, { target: { value: 'side' } });
    expect(listed()).toEqual(['x3']);
  });

  it('View ▸ Show Sidebar’s key should open all tabs ▾, its filter empty', async () => {
    render(TabStrip);
    dashboard.openTabsOpen = true;
    const menu = await waitFor(() => {
      const found = document.querySelector('#tab-strip-all-menu');
      expect(found).not.toBeNull();
      return found!;
    });
    expect(menu.querySelector<HTMLInputElement>('#tab-strip-filter')!.value).toBe('');
    expect(menu.querySelectorAll('.strip-all-tab')).toHaveLength(3);
    dashboard.openTabsOpen = false;
  });
});
