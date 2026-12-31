import { fireEvent, render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import TaskPage from '../../src/lib/details/TaskPage.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';
import type { Task } from '../../src/lib/types';
import { failDetails, holdDetails, shown } from './task-detail.fakes';

vi.mock('../../src/lib/compmd', async (actual) => ({
  ...(await actual()),
  loadCompmd: (await import('./compmd.helpers')).realCompmd,
}));
const asked = vi.hoisted(() => [] as string[]);
vi.mock('../../src/lib/task-detail', async (actual) => {
  const { fromLoaded } = await import('./task-detail.fakes');
  return {
    ...(await actual()),
    loadTaskDetail: (project: string, key: string) => (asked.push(`${project} ${key}`), fromLoaded(project, key)),
  };
});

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
    expect(dashboard.detailOpen).toBe(false);
  });

  it('a task opened from its card should show the card’s head until atm answers', async () => {
    const card = { ...standard.tasks.find((t) => t.id === 'T-005')!, name: 'As the card has it' } as Task;
    const release = holdDetails();
    dashboard.showDetail('T-005', card);
    const page = await show('T-005');
    expect(page.querySelector('.detail-head h3')?.textContent).toContain('As the card has it');
    expect(page.querySelector('#detail-loading')).not.toBeNull();
    expect(page.querySelector('#detail-description')).toBeNull();
    release();
    await shown();
    expect(page.querySelector('#detail-loading')).toBeNull();
    expect(page.querySelector('#detail-description')).not.toBeNull();
    expect(dashboard.cardOf('T-005')).toBeNull();
  });

  it('a failed load should say so, with Try again, until the details load', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    failDetails();
    const page = await show('T-005');
    expect(page.querySelector('#detail-failed')).not.toBeNull();
    failDetails(false);
    await fireEvent.click(page.querySelector('#detail-retry')!);
    await shown();
    expect(page.querySelector('#detail-failed')).toBeNull();
    expect(page.querySelector('#detail-description')).not.toBeNull();
    error.mockRestore();
  });

  it('says so for a reference that names no task', async () => {
    const page = await show('T-999');
    expect(page.querySelector('#detail-key')).toBeNull();
    expect(page.querySelector('#task-page-missing')?.textContent).toContain('T-999');
  });

  it('reads its task from atm by the key, again with each change', async () => {
    await show('T-005');
    expect(asked).toEqual(['p1 T-005']);
    dashboard.loadedAt += 1;
    await shown();
    expect(asked).toEqual(['p1 T-005', 'p1 T-005']);
  });
});
