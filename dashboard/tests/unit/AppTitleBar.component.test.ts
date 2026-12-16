import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { resetAppShell, type AppShell } from '../../src/lib/api/shell';
import { appTabs } from '../../src/lib/app-tabs.svelte';
import AppTitleBar from '../../src/lib/shell/AppTitleBar.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

// The bar is the app's
vi.mock('../../src/lib/api/http', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/http')>()),
  inApp: true,
}));

const MACOS: AppShell = { system_menu_bar: true, system_window_buttons: true, system_title_bar: false };
const LINUX: AppShell = { system_menu_bar: false, system_window_buttons: false, system_title_bar: false };
const WINDOWS: AppShell = { system_menu_bar: false, system_window_buttons: false, system_title_bar: true };

/** The window commands the page sent */
let sent: string[] = [];

/** The app answers `shell` with `shell`, a short menu for `menu`, and nothing else */
function app(shell: AppShell) {
  sent = [];
  mockIPC((command) => {
    if (command === 'shell') return shell;
    if (command === 'menu') return [{ label: 'View', windows: false, entries: [] }];
    sent.push(command);
    return null;
  });
}

/** A press on the bar's free space: the window commands it sent */
async function pressBar(container: HTMLElement): Promise<string[]> {
  sent = [];
  await fireEvent.mouseDown(container.querySelector('#app-titlebar-title')!, { button: 0, detail: 1 });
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

  it('the workspace’s count of what Settings counts, beside the title and in the window’s title (ATM-1094)', async () => {
    const titles: unknown[] = [];
    mockIPC((command, args) => {
      if (command === 'shell') return LINUX;
      if (command === 'set_title') titles.push((args as { title: string }).title);
      return null;
    });
    const scoped = (review: number, blocked: number) => ({
      needs_you: { review: 0, blocked_on_user: 0, together: 0, code_reviews: 0 },
      needs_you_by_scope: {
        all: { review, blocked_on_user: blocked, together: 0, code_reviews: 0 },
        active_sprint: { review: 0, blocked_on_user: blocked, together: 0, code_reviews: 0 },
      },
    });
    dashboard.projects = [
      { id: 'a', name: 'A', path: '/a', missing: false, summary: scoped(2, 1) },
      { id: 'b', name: 'B', path: '/b', missing: false, summary: scoped(1, 0) },
    ] as unknown as typeof dashboard.projects;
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
    dashboard.setNeedsYouChoice({ active_sprint_only: false });
  });
});
