import { fireEvent, render } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { appTabs } from '../../src/lib/app-tabs.svelte';
import { DEFAULT_CHOICE } from '../../src/lib/needs-you-choice';
import QueueBar from '../../src/lib/shell/zoom/QueueBar.svelte';
import QueueStart from '../../src/lib/shell/zoom/QueueStart.svelte';
import { queueWalk } from '../../src/lib/shell/zoom/queue.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import { summary } from './summary.helpers';

const navigate = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/navigation', async (actual) => ({
  ...(await actual()),
  navigate,
  currentAddress: () => '/projects/a/kanban',
}));

const waiting = (reviews: number, tasks: string[]) => ({
  ...summary(),
  needs_you_reviews: Array.from({ length: reviews }, (_, i) => ({
    id: `r${i}`,
    reference: `CR-${i + 1}`,
    title: `Review ${i + 1}`,
    why: 'decision',
  })),
  needs_you_tasks: tasks.map((key) => ({ id: key, key, name: `Task ${key}`, reason: 'blocked' })),
});
const withProjects = (...summaries: ReturnType<typeof waiting>[]) =>
  (dashboard.projects = summaries.map((s, i) => ({
    id: `p${i}`,
    name: `Project ${i}`,
    path: `/p/${i}`,
    missing: false,
    summary: s,
  })) as unknown as typeof dashboard.projects);

function both() {
  const start = render(QueueStart);
  const bar = render(QueueBar);
  return { start: start.container, bar: bar.container };
}

describe('queue mode (ATM-1418)', () => {
  beforeEach(() => {
    navigate.mockClear();
    dashboard.workspace = 'default';
    dashboard.needsYouChoice = DEFAULT_CHOICE;
    withProjects(waiting(1, ['A-1']), waiting(0, ['B-1']));
  });
  afterEach(() => {
    queueWalk.leave();
    dashboard.projects = [];
  });

  it('Needs you · N starts it at the first stop; the bar says where and how far, the button gone meanwhile', async () => {
    const { start, bar } = both();
    expect(start.querySelector('#queue-start')).toHaveTextContent('Needs you · 3');
    expect(bar.querySelector('#queue-bar')).toBeNull();
    await fireEvent.click(start.querySelector('#queue-start')!);
    expect(navigate).toHaveBeenLastCalledWith('/projects/p0/reviews/CR-1');
    expect(bar.querySelector('#queue-bar')).toHaveTextContent('1 of 3');
    expect(bar.querySelector('#queue-label')).toHaveTextContent('CR-1 Review 1');
    expect(start.querySelector('#queue-start')).toBeNull();
  });

  it('Done, next and Skip go on in turn; past the last, back where it started', async () => {
    const { start, bar } = both();
    await fireEvent.click(start.querySelector('#queue-start')!);
    await fireEvent.click(bar.querySelector('#queue-done')!);
    expect(navigate).toHaveBeenLastCalledWith('/projects/p0/tasks/A-1');
    expect(bar.querySelector('#queue-bar')).toHaveTextContent('2 of 3');
    await fireEvent.click(bar.querySelector('#queue-skip')!);
    expect(navigate).toHaveBeenLastCalledWith('/projects/p1/tasks/B-1');
    await fireEvent.click(bar.querySelector('#queue-done')!);
    expect(navigate).toHaveBeenLastCalledWith('/projects/a/kanban');
    expect(bar.querySelector('#queue-bar')).toBeNull();
    expect(queueWalk.mode).toBe('pages');
  });

  it('an item done drops out of what waits; the count stays true', async () => {
    const { start, bar } = both();
    await fireEvent.click(start.querySelector('#queue-start')!);
    await fireEvent.click(bar.querySelector('#queue-done')!);
    withProjects(waiting(0, ['A-1']), waiting(0, ['B-1']));
    await tick();
    expect(bar.querySelector('#queue-bar')).toHaveTextContent('2 of 3');
  });

  it('Leave goes back where it started at once', async () => {
    const { start, bar } = both();
    await fireEvent.click(start.querySelector('#queue-start')!);
    await fireEvent.click(bar.querySelector('#queue-leave')!);
    expect(navigate).toHaveBeenLastCalledWith('/projects/a/kanban');
    expect(bar.querySelector('#queue-bar')).toBeNull();
    expect(start.querySelector('#queue-start')).not.toBeNull();
  });

  it('its tab closed or another shown, the walk ends where the window is, going nowhere (CR-651)', async () => {
    appTabs.active = 'x1';
    const { start, bar } = both();
    await fireEvent.click(start.querySelector('#queue-start')!);
    expect(queueWalk.tab).toBe('x1');
    navigate.mockClear();
    appTabs.active = 'x2';
    await tick();
    expect(queueWalk.mode).toBe('pages');
    expect(navigate).not.toHaveBeenCalled();
    expect(bar.querySelector('#queue-bar')).toBeNull();
    expect(start.querySelector('#queue-start')).not.toBeNull();
    appTabs.active = '';
  });

  it('its own tab still shown, the walk goes on', async () => {
    appTabs.active = 'x1';
    const { start, bar } = both();
    await fireEvent.click(start.querySelector('#queue-start')!);
    await fireEvent.click(bar.querySelector('#queue-done')!);
    await tick();
    expect(queueWalk.mode).toBe('queue');
    expect(bar.querySelector('#queue-bar')).toHaveTextContent('2 of 3');
    appTabs.active = '';
  });

  describe('the window moved, not by the walk (ATM-1464)', () => {
    const arrive = async (address: string) => {
      dashboard.address = address;
      await tick();
    };
    afterEach(() => {
      dashboard.address = '/';
    });

    it.each([
      ['Back to where it started', '/projects/a/kanban'],
      ['a link to another page', '/projects/p1/inbox'],
      ['Back to a stop passed', '/projects/p0/reviews/CR-1'],
    ])('%s: the walk ends where the window is, going nowhere', async (_, address) => {
      const { start, bar } = both();
      await fireEvent.click(start.querySelector('#queue-start')!);
      await arrive('/projects/p0/reviews/CR-1');
      await fireEvent.click(bar.querySelector('#queue-done')!);
      await arrive('/projects/p0/tasks/A-1');
      expect(queueWalk.mode).toBe('queue');
      navigate.mockClear();
      await arrive(address);
      expect(queueWalk.mode).toBe('pages');
      expect(navigate).not.toHaveBeenCalled();
      expect(bar.querySelector('#queue-bar')).toBeNull();
    });

    it('a part of the stop (a review’s file), or the window still on its way there: the walk goes on', async () => {
      const { start, bar } = both();
      await fireEvent.click(start.querySelector('#queue-start')!);
      await arrive('/projects/a/kanban');
      expect(queueWalk.mode).toBe('queue');
      await arrive('/projects/p0/reviews/CR-1?file=src/a.rs');
      await arrive('/projects/p0/reviews/CR-1/files');
      expect(queueWalk.mode).toBe('queue');
      expect(bar.querySelector('#queue-bar')).toHaveTextContent('1 of 3');
    });
  });

  it('nothing waiting: no button', () => {
    withProjects(waiting(0, []));
    const { start } = both();
    expect(start.querySelector('#queue-start')).toBeNull();
  });
});
