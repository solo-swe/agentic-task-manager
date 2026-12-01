import { render } from '@testing-library/svelte';
import { flushSync } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import TaskPage from '../../src/lib/details/TaskPage.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

// Task text renders with the real CompMD, as in the details panel's tests
vi.mock('../../src/lib/compmd', async (actual) => ({
  ...(await actual()),
  loadCompmd: (await import('./compmd.helpers')).realCompmd,
}));

// ATM-805 (docs/tab-focused-layout-design.md §5.3): a task's own page, the details panel's content at the page's width
describe('TaskPage', () => {
  beforeEach(() => loadIntoDashboard(standard));

  const show = (reference: string) => {
    const { container } = render(TaskPage, { props: { reference } });
    flushSync();
    return container;
  };

  it('shows the task the path names: its header, chips and sections, with no × (Back leaves the page)', () => {
    const task = standard.tasks.find((t) => t.id === 'T-005')!;
    const page = show('T-005');
    expect(page.querySelector('#task-page')?.getAttribute('data-task')).toBe('T-005');
    expect(page.querySelector('#detail-key')?.textContent).toContain('T-005');
    expect(page.querySelector('.detail-head h3')?.textContent).toContain(task.name);
    expect(page.querySelector('#detail-rail')).not.toBeNull();
    expect(page.querySelector('#detail-description')).not.toBeNull();
    expect(page.querySelector('.detail-close')).toBeNull();
    // The panel isn't opened by it: the page is the task's place
    expect(dashboard.detailOpen).toBe(false);
  });

  it('says so for a reference that names no task', () => {
    const page = show('T-999');
    expect(page.querySelector('#detail-key')).toBeNull();
    expect(page.querySelector('#task-page-missing')?.textContent).toContain('T-999');
  });
});
