import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { resetAppShell, type AppShell } from '../../src/lib/api/shell';
import { appTabs } from '../../src/lib/app-tabs.svelte';
import { defaultCustomization, withFeature } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import AppTitleBar from '../../src/lib/shell/AppTitleBar.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';
import { summary } from './summary.helpers';

vi.mock('../../src/lib/api/http', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/http')>()),
  inApp: true,
}));

const settings = createRawSnippet(() => ({ render: () => '<button id="settings-btn">⋯</button>' }));

const MACOS: AppShell = { system_menu_bar: true, system_window_buttons: true, system_title_bar: false };
const LINUX: AppShell = { system_menu_bar: false, system_window_buttons: false, system_title_bar: false };
const WINDOWS: AppShell = { system_menu_bar: false, system_window_buttons: false, system_title_bar: true };

let sent: string[] = [];

function app(shell: AppShell) {
  sent = [];
  mockIPC((command) => {
    if (command === 'shell') return shell;
    if (command === 'menu') return [{ label: 'View', windows: false, entries: [] }];
    sent.push(command);
    return null;
  });
}

async function pressBar(container: HTMLElement, at = '#app-titlebar-title'): Promise<string[]> {
  sent = [];
  await fireEvent.mouseDown(container.querySelector(at)!, { button: 0, detail: 1 });
  await Promise.resolve();
  return sent.filter((c) => c !== 'set_title');
}

describe('AppTitleBar (T-513)', () => {
  beforeEach(() => {
    resetAppShell();
    loadIntoDashboard(standard);
    appTabs.start('/projects/fixture/kanban');
  });
  afterEach(() => clearMocks());

  it('on macOS leaves room for the system’s buttons while the sidebar is closed, and draws no menus (T-535)', async () => {
    app(MACOS);
    dashboard.sidebarOpen = false;
    const { container } = render(AppTitleBar, { title: 'Standard Project' });
    await waitFor(() => expect(container.querySelector('.app-titlebar.system-buttons')).not.toBeNull());
    expect(container.querySelector('#app-sidebar-toggle')).not.toBeNull();
    expect(container.querySelector('#window-buttons')).toBeNull();
    expect(container.querySelector('#app-menus')).toBeNull();
    expect(container.querySelector('#dashboard-title')).toHaveTextContent('fixture - Tasks');
    dashboard.sidebarOpen = true;
    await waitFor(() => expect(container.querySelector('.app-titlebar.system-buttons')).toBeNull());
    expect(container.querySelector('#app-sidebar-toggle')).toBeNull();
  });

  it('shows the active tab’s title and icon, no strip of tabs and no New Tab (ATM-807, ATM-961)', () => {
    app(MACOS);
    appTabs.open('/projects/fixture/reviews');
    const { container } = render(AppTitleBar, { title: 'Standard Project' });
    expect(container.querySelector('.title-bar-tab')).toBeNull();
    expect(container.querySelector('#app-tab-new')).toBeNull();
    expect(container.querySelector('#app-titlebar-title #dashboard-title')).toHaveTextContent('fixture - Code Reviews');
    expect(container.querySelector('#app-titlebar-title .app-tab-icon svg')?.getAttribute('class')).toContain(
      'file-diff',
    );
  });

  it('on Linux draws its own buttons and the app’s menus, and the bar drags the window', async () => {
    app(LINUX);
    const { container } = render(AppTitleBar, { title: 'Standard Project' });
    await waitFor(() => expect(container.querySelector('#window-buttons')).not.toBeNull());
    expect(container.querySelector('#app-menus')).not.toBeNull();
    expect(container.querySelector('.app-titlebar.system-buttons')).toBeNull();
    for (const id of ['#window-minimize', '#window-maximize', '#window-close'])
      expect(container.querySelector(id), id).not.toBeNull();
    expect(await pressBar(container)).toEqual(['start_dragging']);
  });

  it('under Windows’ own title bar (ATM-1026): the app’s menus, no buttons of its own, no dragging', async () => {
    app(WINDOWS);
    const { container } = render(AppTitleBar, { title: 'Standard Project' });
    await waitFor(() => expect(container.querySelector('#app-menus')).not.toBeNull());
    expect(container.querySelector('#window-buttons')).toBeNull();
    expect(container.querySelector('.app-titlebar.system-buttons')).toBeNull();
    expect(container.querySelector('#dashboard-title')).toHaveTextContent('fixture - Tasks');
    expect(await pressBar(container)).toEqual([]);
  });

  it('under the zoom shell (ATM-1408, ATM-1448): the tab strip in the title’s place, the crumbs in a bar of their own under it, no sidebar button', async () => {
    app(LINUX);
    dashboard.sidebarOpen = false;
    dashboard.layout = 'tab';
    customization.value = withFeature(defaultCustomization(), 'zoom_shell', true);
    dashboard.address = '/projects/fixture/kanban';
    const { container } = render(AppTitleBar, { title: 'Standard Project', end: settings });
    await waitFor(() => expect(container.querySelector('#window-buttons')).not.toBeNull());
    expect(container.querySelector('#app-titlebar #crumb-bar')).toBeNull();
    expect(container.querySelector('#toolbar #crumb-bar')).toHaveTextContent('Kanban');
    expect(container.querySelector('#app-titlebar + #toolbar')).not.toBeNull();
    expect(container.querySelector('#toolbar-end #settings-btn')).not.toBeNull();
    expect(container.querySelector('#app-titlebar #settings-btn')).toBeNull();
    expect(container.querySelector('#app-titlebar #tab-strip')).not.toBeNull();
    expect(container.querySelector('#dashboard-title')).toBeNull();
    expect(container.querySelector('#app-titlebar-page')).toBeNull();
    expect(container.querySelector('#app-sidebar-toggle')).toBeNull();
    expect(container.querySelector('#app-titlebar-end')).toBeNull();
    expect(container.querySelector('#app-titlebar #app-back')).toBeNull();
    expect(await pressBar(container, '#tab-strip')).toEqual(['start_dragging']);
    customization.value = defaultCustomization();
    await waitFor(() => expect(container.querySelector('#toolbar')).toBeNull());
    expect(container.querySelector('#app-titlebar-title')).not.toBeNull();
    expect(container.querySelector('#app-titlebar-end #settings-btn')).not.toBeNull();
    dashboard.address = '/';
  });

  describe('row 1 on each platform under the zoom shell (ATM-1454)', () => {
    beforeEach(() => {
      customization.value = withFeature(defaultCustomization(), 'zoom_shell', true);
    });
    afterEach(() => {
      customization.value = defaultCustomization();
    });

    it('on macOS: room for the traffic lights even with the sidebar left open, then the tabs; no menus or buttons of its own; its free space drags', async () => {
      dashboard.sidebarOpen = true;
      app(MACOS);
      const { container } = render(AppTitleBar, { title: 'Standard Project' });
      await waitFor(() => expect(container.querySelector('.app-titlebar.system-buttons')).not.toBeNull());
      expect(container.querySelector('#app-titlebar #tab-strip')).not.toBeNull();
      expect(container.querySelector('#app-menus')).toBeNull();
      expect(container.querySelector('#window-buttons')).toBeNull();
      expect(await pressBar(container, '#tab-strip')).toEqual(['start_dragging']);
    });

    it('on Linux and Windows with atm’s own bar: the menus, the tabs, the window’s buttons, in that order', async () => {
      app(LINUX);
      const { container } = render(AppTitleBar, { title: 'Standard Project' });
      await waitFor(() => expect(container.querySelector('#window-buttons')).not.toBeNull());
      const row = container.querySelector('#app-titlebar')!;
      const parts = ['#app-menus', '#tab-strip', '#window-buttons'];
      expect([...row.querySelectorAll(parts.join())].map((el) => `#${el.id}`)).toEqual(parts);
    });

    it('under Windows’ own title bar: the tabs with the menus, no buttons and no dragging of its own', async () => {
      app(WINDOWS);
      const { container } = render(AppTitleBar, { title: 'Standard Project' });
      await waitFor(() => expect(container.querySelector('#app-menus')).not.toBeNull());
      expect(container.querySelector('#app-titlebar #tab-strip')).not.toBeNull();
      expect(container.querySelector('#window-buttons')).toBeNull();
      expect(container.querySelector('.app-titlebar.system-buttons')).toBeNull();
      expect(await pressBar(container, '#tab-strip')).toEqual([]);
    });
  });

  it('the workspace’s count of what Settings counts, beside the title and in the window’s title (ATM-1094)', async () => {
    const titles: unknown[] = [];
    mockIPC((command, args) => {
      if (command === 'shell') return LINUX;
      if (command === 'set_title') titles.push((args as { title: string }).title);
      return null;
    });
    const item = (reason: 'review' | 'blocked', inSprint: boolean, n: number) => ({
      id: `${reason}-${n}`,
      name: reason,
      reason,
      in_active_sprint: inSprint,
    });
    const waiting = (review: number, blocked: number) =>
      summary({
        needs_you_tasks: [
          ...Array.from({ length: review }, (_, i) => item('review', false, i)),
          ...Array.from({ length: blocked }, (_, i) => item('blocked', true, i)),
        ],
      });
    dashboard.projects = [
      { id: 'a', name: 'A', path: '/a', missing: false, summary: waiting(2, 1) },
      { id: 'b', name: 'B', path: '/b', missing: false, summary: waiting(1, 0) },
    ] as unknown as typeof dashboard.projects;
    dashboard.setNeedsYouChoice({ active_sprint_only: false });
    const { container } = render(AppTitleBar, { title: 'Standard Project' });
    const count = () => container.querySelector('#app-titlebar-count')?.textContent ?? null;
    expect(count()).toBe('4');
    await waitFor(() => expect(titles.at(-1)).toBe('(4) Standard Project'));
    expect(document.title).toBe('(4) Standard Project');
    dashboard.setNeedsYouChoice({ active_sprint_only: true });
    await waitFor(() => expect(count()).toBe('1'));
    dashboard.setNeedsYouTitle(false);
    await waitFor(() => expect(count()).toBeNull());
    expect(document.title).toBe('Standard Project');
    dashboard.setNeedsYouTitle(true);
  });

  it('under the zoom shell no count beside the title: what needs you is the toolbar’s (ATM-1411)', () => {
    dashboard.projects = [
      {
        id: 'a',
        name: 'A',
        path: '/a',
        missing: false,
        summary: summary({ needs_you: { review: 1, blocked_on_user: 0, together: 0, code_reviews: 0 } }),
      },
    ] as unknown as typeof dashboard.projects;
    dashboard.layout = 'tab';
    customization.value = withFeature(defaultCustomization(), 'zoom_shell', true);
    const { container } = render(AppTitleBar, { title: 'Standard Project' });
    expect(container.querySelector('#app-titlebar-count')).toBeNull();
    customization.value = defaultCustomization();
  });
});
