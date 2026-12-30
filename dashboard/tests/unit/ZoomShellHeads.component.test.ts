import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { resetAppShell } from '../../src/lib/api/shell';
import { defaultCustomization, withFeature } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import TaskPage from '../../src/lib/details/TaskPage.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';
import { shown } from './task-detail.fakes';

vi.mock('../../src/lib/api/http', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/http')>()),
  inApp: true,
}));
vi.mock('../../src/lib/compmd', async (actual) => ({
  ...(await actual()),
  loadCompmd: (await import('./compmd.helpers')).realCompmd,
}));
vi.mock('../../src/lib/task-detail', async (actual) => {
  const { fromLoaded } = await import('./task-detail.fakes');
  return { ...(await actual()), loadTaskDetail: fromLoaded };
});

beforeEach(() => {
  resetAppShell();
  mockIPC((command) => {
    if (command === 'shell') return { system_menu_bar: false, system_window_buttons: false, system_title_bar: false };
    if (command === 'menu') return [];
    return null;
  });
  loadIntoDashboard(standard);
  dashboard.projectId = 'p1';
  dashboard.layout = 'tab';
});

afterEach(() => {
  customization.value = defaultCustomization();
  dashboard.projectId = null;
  clearMocks();
});

async function taskPage() {
  const { container } = render(TaskPage, { props: { reference: 'T-005' } });
  await shown();
  return container;
}

describe('a task’s page in the app (ATM-1451)', () => {
  it('under the zoom shell, its head should be in the page above its body', async () => {
    customization.value = withFeature(defaultCustomization(), 'zoom_shell', true);
    const page = await taskPage();
    const head = page.querySelector('#task-page .detail-head');
    expect(head?.querySelector('#detail-key')?.textContent).toContain('T-005');
    expect(head?.closest('.title-bar-part')).toBeNull();
  });

  it('in the sidebar’s layout, its head should go up to the title bar', async () => {
    const page = await taskPage();
    expect(page.querySelector('#task-page .title-bar-part .detail-head')).not.toBeNull();
  });
});
