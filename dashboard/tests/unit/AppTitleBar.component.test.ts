import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { resetAppShell } from '../../src/lib/api/shell';
import { appTabs } from '../../src/lib/app-tabs.svelte';
import AppTitleBar from '../../src/lib/shell/AppTitleBar.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

// The bar is the app's: its layouts are the app's (ATM-803, ATM-804)
vi.mock('../../src/lib/api/http', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/http')>()),
  inApp: true,
}));

/** The app answers `shell` with `shell`, a short menu for `menu`, and nothing else */
function app(shell: { system_menu_bar: boolean; system_window_buttons: boolean }) {
  mockIPC((command) => {
    if (command === 'shell') return shell;
    if (command === 'menu') return [{ label: 'View', windows: false, entries: [] }];
    return null;
  });
}

describe('AppTitleBar (T-513)', () => {
  beforeEach(() => {
    resetAppShell();
    loadIntoDashboard(standard);
    appTabs.start('/projects/fixture/kanban');
    dashboard.layoutChoice = 'tab';
  });
  afterEach(() => {
    clearMocks();
    dashboard.layoutChoice = 'project';
  });

  it('on macOS leaves room for the system’s buttons while the sidebar is closed, and draws no menus (T-535)', async () => {
    app({ system_menu_bar: true, system_window_buttons: true });
    dashboard.sidebarOpen = false;
    const { container } = render(AppTitleBar, { title: 'Standard Project' });
    await waitFor(() => expect(container.querySelector('.app-titlebar.system-buttons')).not.toBeNull());
    // Closed, the sidebar button is in the bar
    expect(container.querySelector('#app-sidebar-toggle')).not.toBeNull();
    expect(container.querySelector('#window-buttons')).toBeNull();
    expect(container.querySelector('#app-menus')).toBeNull();
    // Titled by its scope and item (ATM-754): a project not listed by its ID
    expect(container.querySelector('#dashboard-title')).toHaveTextContent('fixture - Tasks');
    // Open, the traffic lights and the button are over the sidebar's strip instead
    dashboard.sidebarOpen = true;
    await waitFor(() => expect(container.querySelector('.app-titlebar.system-buttons')).toBeNull());
    expect(container.querySelector('#app-sidebar-toggle')).toBeNull();
  });

  it('project-focused, has no sidebar button, open or closed, keeps Back and Forward and the system’s room (ATM-804)', async () => {
    app({ system_menu_bar: true, system_window_buttons: true });
    dashboard.layoutChoice = 'project';
    for (const open of [true, false]) {
      dashboard.sidebarOpen = open;
      const { container, unmount } = render(AppTitleBar, { title: 'Standard Project' });
      await waitFor(() => expect(container.querySelector('.app-titlebar.system-buttons')).not.toBeNull());
      expect(container.querySelector('#app-sidebar-toggle'), `open ${open}`).toBeNull();
      expect(container.querySelector('.app-titlebar.flush'), `open ${open}`).toBeNull();
      expect(container.querySelector('#app-back'), `open ${open}`).not.toBeNull();
      unmount();
    }
    dashboard.sidebarOpen = true;
  });

  it('names each tab by the page in its own address, chosen or not (T-525, ATM-754): its scope, its item and its icon', async () => {
    app({ system_menu_bar: true, system_window_buttons: true });
    // The strip is project-focused's
    dashboard.layoutChoice = 'project';
    dashboard.projects = [
      { id: 'fixture', name: 'Standard Project', path: '', missing: false, summary: { key: 'STD' } },
    ] as unknown as typeof dashboard.projects;
    appTabs.open('/');
    const { container } = render(AppTitleBar, { title: 'Standard Project' });
    // The page still shows the project (its title), but the chosen tab is All's Overview: named so at once
    expect(container.querySelector('#dashboard-title')).toHaveTextContent('All - Overview');
    // The other, the project's board: by its key, with the item's icon
    expect(container.querySelector('.app-tab-name')).toHaveTextContent('STD - Tasks');
    const icons = [...container.querySelectorAll('.app-tab-icon svg')].map((s) => s.getAttribute('class'));
    expect(icons).toEqual([expect.stringContaining('square-kanban'), expect.stringContaining('layout-dashboard')]);
    dashboard.projects = [];
  });

  it('project-focused, a pinned tab is first and compact: its icon, its title for screen readers and on hover, no × (ATM-808)', () => {
    app({ system_menu_bar: true, system_window_buttons: true });
    dashboard.layoutChoice = 'project';
    appTabs.open('/projects/fixture/reviews');
    appTabs.place(appTabs.tabs.find((t) => t.address === '/projects/fixture/reviews')!.id, true);
    const { container } = render(AppTitleBar, { title: 'Standard Project' });
    const [pinned, open] = [...container.querySelectorAll<HTMLElement>('.title-bar-tab')];
    appTabs.place(appTabs.tabs[0].id, false);
    expect(pinned).toHaveClass('compact');
    expect(open).not.toHaveClass('compact');
    expect(pinned.querySelector('.title-bar-tab-close')).toBeNull();
    expect(open.querySelector('.title-bar-tab-close')).not.toBeNull();
    expect(pinned.querySelector('.pinned-title')).toHaveTextContent('fixture - Code Reviews');
    expect(pinned.querySelector('.app-tab-icon')).toHaveAttribute('title', 'fixture - Code Reviews');
    expect(open.querySelector('.pinned-title')).toBeNull();
  });

  it('tab-focused, no strip: the bar shows the active tab’s title and icon (ATM-807)', async () => {
    app({ system_menu_bar: true, system_window_buttons: true });
    appTabs.open('/projects/fixture/reviews');
    const { container } = render(AppTitleBar, { title: 'Standard Project' });
    expect(container.querySelector('.title-bar-tab')).toBeNull();
    expect(container.querySelector('#app-tab-new')).toBeNull();
    expect(container.querySelector('#app-titlebar-title #dashboard-title')).toHaveTextContent('fixture - Code Reviews');
    expect(container.querySelector('#app-titlebar-title .app-tab-icon svg')?.getAttribute('class')).toContain(
      'file-diff',
    );
  });

  it('on Windows and Linux draws its own buttons and the app’s menus', async () => {
    app({ system_menu_bar: false, system_window_buttons: false });
    const { container } = render(AppTitleBar, { title: 'Standard Project' });
    await waitFor(() => expect(container.querySelector('#window-buttons')).not.toBeNull());
    expect(container.querySelector('#app-menus')).not.toBeNull();
    expect(container.querySelector('.app-titlebar.system-buttons')).toBeNull();
    for (const id of ['#window-minimize', '#window-maximize', '#window-close'])
      expect(container.querySelector(id), id).not.toBeNull();
  });
});
