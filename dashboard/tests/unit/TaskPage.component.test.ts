import { render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import TaskPage from '../../src/lib/details/TaskPage.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';
import { shown } from './task-detail.fakes';

// Task text renders with the real CompMD, as in the details panel's tests
vi.mock('../../src/lib/compmd', async (actual) => ({
  ...(await actual()),
  loadCompmd: (await import('./compmd.helpers')).realCompmd,
}));
// The task as atm answers it (ATM-1222), from what the test loaded
const asked = vi.hoisted(() => [] as string[]);
vi.mock('../../src/lib/task-detail', async (actual) => {
  const { fromLoaded } = await import('./task-detail.fakes');
  return {
    ...(await actual()),
    loadTaskDetail: (project: string, key: string) => (asked.push(`${project} ${key}`), fromLoaded(project, key)),
  };
});

// ATM-805 (docs/tab-focused-layout-design.md §5.3): a task's own page, the details panel's content at the page's width
describe('TaskPage', () => {
  beforeEach(() => {
    loadIntoDashboard(standard);
    dashboard.projectId = 'p1';
    asked.length = 0;
  });
  afterEach(() => {
    dashboard.projectId = null;
  });

  const show = async (reference: string) => {
    const { container } = render(TaskPage, { props: { reference } });
    await shown();
    return container;
  };

  it('shows the task the path names: its header, chips and sections, with no × (Back leaves the page)', async () => {
    const task = standard.tasks.find((t) => t.id === 'T-005')!;
    const page = await show('T-005');
    expect(page.querySelector('#task-page')?.getAttribute('data-task')).toBe('T-005');
    expect(page.querySelector('#detail-key')?.textContent).toContain('T-005');
    expect(page.querySelector('.detail-head h3')?.textContent).toContain(task.name);
    expect(page.querySelector('#detail-rail')).not.toBeNull();
    expect(page.querySelector('#detail-description')).not.toBeNull();
    expect(page.querySelector('.detail-close')).toBeNull();
    // The panel isn't opened by it: the page is the task's place
    expect(dashboard.detailOpen).toBe(false);
  });

  it('says so for a reference that names no task', async () => {
    const page = await show('T-999');
    expect(page.querySelector('#detail-key')).toBeNull();
    expect(page.querySelector('#task-page-missing')?.textContent).toContain('T-999');
  });

  // ATM-1222: the task is atm's answer for its key, asked again with each change atm tells of
  it('reads its task from atm by the key, again with each change', async () => {
    await show('T-005');
    expect(asked).toEqual(['p1 T-005']);
    dashboard.loadedAt += 1;
    await shown();
    expect(asked).toEqual(['p1 T-005', 'p1 T-005']);
  });
});
