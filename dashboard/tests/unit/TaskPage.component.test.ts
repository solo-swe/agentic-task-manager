import { fireEvent, render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import TaskPage from '../../src/lib/details/TaskPage.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import { forgetTab } from '../../src/lib/tab-parked';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';
import type { Task } from '../../src/lib/types';
import { failDetails, holdDetails, shown } from './task-detail.fakes';

vi.mock('../../src/lib/compmd', async (actual) => ({
  ...(await actual()),
  loadCompmd: (await import('./compmd.helpers')).realCompmd,
}));
const tabs = vi.hoisted(() => ({ on: 'tab-1' }));
vi.mock('../../src/lib/shown-tab', () => ({ shownTab: () => tabs.on }));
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

  describe('with two tabs on two tasks, one page switched between them', () => {
    beforeEach(() => {
      forgetTab('tab-1');
      forgetTab('tab-2');
      tabs.on = 'tab-1';
    });
    const open = (reference: string) => render(TaskPage, { props: { reference } });
    const switchTo = async (page: ReturnType<typeof open>, tab: string, reference: string) => {
      tabs.on = tab;
      await page.rerender({ reference });
      await shown();
    };

    it('an edit typed on the first tab’s task should be open with its text when that tab comes back', async () => {
      const page = open('T-005');
      await shown();
      await fireEvent.click(page.container.querySelector('#detail-edit')!);
      await fireEvent.input(page.container.querySelector('#edit-name')!, { target: { value: 'Typed, not saved' } });
      await switchTo(page, 'tab-2', 'T-001');
      expect(page.container.querySelector('#task-editor')).toBeNull();
      await switchTo(page, 'tab-1', 'T-005');
      expect(page.container.querySelector<HTMLInputElement>('#edit-name')?.value).toBe('Typed, not saved');
    });

    it('a comment typed on the first tab’s task should be neither in the other task’s box nor left there', async () => {
      const page = open('T-005');
      await shown();
      await fireEvent.click(page.container.querySelector('#detail-comment')!);
      await fireEvent.input(page.container.querySelector('#conversation-new')!, { target: { value: 'On T-005' } });
      await switchTo(page, 'tab-2', 'T-001');
      expect(page.container.querySelector<HTMLTextAreaElement>('#conversation-new')?.value ?? '').toBe('');
      await switchTo(page, 'tab-1', 'T-005');
      expect(page.container.querySelector<HTMLTextAreaElement>('#conversation-new')?.value).toBe('On T-005');
    });
  });

  it('reads its task from atm by the key, again with each change', async () => {
    await show('T-005');
    expect(asked).toEqual(['p1 T-005']);
    dashboard.loadedAt += 1;
    await shown();
    expect(asked).toEqual(['p1 T-005', 'p1 T-005']);
  });
});
