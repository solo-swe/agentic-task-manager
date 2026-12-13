import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Layout } from '../../src/lib/appearance';
import Header from '../../src/lib/shell/Header.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

vi.mock('../../src/lib/api/http', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/http')>()),
  inApp: true,
}));

/** What the tab's header shows of the layout: the tab's scope with its chevron (the item tabs are the e2e specs':
 * the project's page reads the router) */
function shown() {
  const header = render(Header).container;
  return {
    scope: header.querySelector('#in-tab-scope-name')?.textContent ?? null,
    chevron: header.querySelector('#in-tab-scope #project-selector') !== null,
  };
}

// ATM-961 (docs/ui-simplification-design.md §3.3): one layout each, no choice: the app's sidebar, the web app's page
describe('the layouts, the app’s and the web app’s', () => {
  beforeEach(() => {
    mockIPC(() => null);
    loadIntoDashboard(standard);
  });
  afterEach(() => {
    clearMocks();
    dashboard.layout = 'tab';
  });

  it('the app’s is the one it starts with', () => {
    expect(dashboard.layout).toBe('tab');
  });

  it.each<[Layout, boolean]>([
    ['project', false],
    ['tab', true],
  ])('%s: a sidebar is %s', (layout, sidebar) => {
    dashboard.layout = layout;
    expect(dashboard.withSidebar).toBe(sidebar);
  });

  it('the web app’s page has its project with the chevron that changes it', () => {
    dashboard.layout = 'project';
    expect(shown()).toEqual({ scope: 'Standard Project', chevron: true });
  });

  it('in the app the sidebar has the scope: the tab has none', () => {
    dashboard.layout = 'tab';
    expect(shown()).toEqual({ scope: null, chevron: false });
  });

  // docs/workspaces-sidebar-design.md §7: no workspace switcher in the title bar (the sidebar's icons and the
  // Workspaces menu switch)
  it.each<Layout>(['project', 'tab'])('%s, with several workspaces, the title bar has no switcher', (layout) => {
    dashboard.workspaces = [
      { id: 'default', projects: 1 },
      { id: 'work', projects: 0 },
    ];
    dashboard.layout = layout;
    expect(render(Header).container.querySelector('#workspace-selector')).toBeNull();
  });
});
