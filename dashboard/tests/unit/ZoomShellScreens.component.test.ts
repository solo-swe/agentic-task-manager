import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { render } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { resetAppShell } from '../../src/lib/api/shell';
import { defaultCustomization, withFeature } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import Footer from '../../src/lib/shell/Footer.svelte';
import Header from '../../src/lib/shell/Header.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

vi.mock('../../src/lib/api/http', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/http')>()),
  inApp: true,
}));

beforeEach(() => {
  resetAppShell();
  mockIPC((command) => {
    if (command === 'shell') return { system_menu_bar: false, system_window_buttons: false, system_title_bar: false };
    if (command === 'menu') return [];
    return null;
  });
  loadIntoDashboard(standard);
  dashboard.layout = 'tab';
  customization.value = withFeature(defaultCustomization(), 'zoom_shell', true);
});

afterEach(() => {
  customization.value = defaultCustomization();
  clearMocks();
});

describe('the window’s title bar under the zoom shell', () => {
  it('a task view should keep its search, Filters, counts, needs-you chip and pills out of the title bar', () => {
    dashboard.address = '/projects/fixture/kanban';
    dashboard.tab = 'kanban';
    const { container } = render(Header);
    for (const part of ['#task-search', '#filters-toggle', '#archived-count', '#attention-count', '.review-search'])
      expect(container.querySelector(part), part).toBeNull();
  });
});

describe('the status bar under the zoom shell', () => {
  it('a project’s task view should say its tasks’ counts, and its project level none', async () => {
    dashboard.address = '/projects/fixture/kanban';
    const { container } = render(Footer);
    expect(container.querySelector('#status-counts')).toHaveTextContent(/^\d+ tasks/);
    dashboard.address = '/projects/fixture';
    await tick();
    expect(container.querySelector('#status-counts')).toBeNull();
  });

  it('All projects’ Board should say how many projects there are, once they are listed', () => {
    dashboard.projectsLoaded = true;
    dashboard.address = '/board';
    const { container } = render(Footer);
    expect(container.querySelector('#status-counts')).toHaveTextContent(/^\d+ projects?$/);
  });

  it('another layout should count nothing there', () => {
    customization.value = defaultCustomization();
    dashboard.address = '/projects/fixture/kanban';
    const { container } = render(Footer);
    expect(container.querySelector('#status-counts')).toBeNull();
  });
});
