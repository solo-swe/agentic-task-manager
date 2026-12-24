import { fireEvent, render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { defaultCustomization, everything } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import ActivityWidget from '../../src/lib/progress/ActivityWidget.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import type { Task } from '../../src/lib/types';
import { DEFAULT_VOCABULARY } from '../../src/lib/vocab';
import { loadIntoDashboard } from './components.helpers';
import { fakeHistory } from './history.fakes';
import { shown as answered } from './task-detail.fakes';
import { withKinds } from './views';

vi.mock('../../src/lib/progress/task-history', async (original) => ({
  ...(await original<typeof import('../../src/lib/progress/task-history')>()),
  loadTaskHistory: () => fakeHistory.load(),
}));

const NOW = Date.parse('2026-04-01T12:00:00Z');
const done = (id: string, at: string): Task => ({
  id,
  name: id,
  phase: 1,
  description: '',
  type: 'feature',
  status: 'done',
  started_at: at,
  completed_at: at.replace(':00:00', ':30:00'),
});
const live = [done('T-1', '2026-04-01T08:00:00Z'), done('T-2', '2026-04-01T10:00:00Z')];
const archived = [done('A-1', '2026-03-20T09:00:00Z'), done('A-2', '2026-03-21T09:00:00Z')];

function pill(container: HTMLElement) {
  const card = container.querySelector('#activity-card')!;
  return {
    label: card.getAttribute('aria-label'),
    title: card.getAttribute('title'),
    marks: [...card.querySelectorAll('rect, path')].map((m) =>
      ['x', 'y', 'width', 'height', 'd'].map((a) => m.getAttribute(a)).join(' '),
    ),
  };
}

beforeEach(() => {
  customization.value = { ...defaultCustomization(), features: everything().features };
});

function emptyPage() {
  loadIntoDashboard({ tasks: [] });
  dashboard.projectId = 'p1';
  dashboard.loadedAt = NOW;
}

afterEach(() => {
  dashboard.projectId = null;
});

describe('the Activity pill', () => {
  it('a project’s: atm’s working tasks alone, none of the page’s; it says the archive is left out', async () => {
    emptyPage();
    fakeHistory.of(live, archived);
    const { container } = render(ActivityWidget);
    await answered();
    const shown = pill(container);
    expect(shown.label).toBe('Activity: 2 tasks completed, archived tasks left out');
    expect(shown.title).toMatch(/all time: 2 \(archived tasks left out\)/);
  });

  it('a project without an archive says nothing of one', async () => {
    emptyPage();
    fakeHistory.of(live);
    const { container } = render(ActivityWidget);
    await answered();
    expect(pill(container).label).toBe('Activity: 2 tasks completed');
    expect(pill(container).title).not.toContain('archived');
  });

  it('advanced, the button opens the deep dive and closes it; Escape closes it, focus back on the button', async () => {
    customization.value = { ...customization.value, pills: 'advanced' };
    emptyPage();
    fakeHistory.of(live);
    const { container } = render(ActivityWidget);
    await answered();
    const card = container.querySelector<HTMLButtonElement>('#activity-card')!;
    const panel = () => container.querySelector('#activity-panel');
    expect(card.getAttribute('aria-expanded')).toBe('false');
    expect(panel()).toBeNull();

    await fireEvent.click(card);
    expect(card.getAttribute('aria-expanded')).toBe('true');
    expect(panel()?.getAttribute('role')).toBe('dialog');
    expect(panel()?.getAttribute('aria-label')).toBe('Activity details');
    await fireEvent.click(card);
    await vi.waitFor(() => expect(panel()).toBeNull());

    card.focus();
    await fireEvent.click(card);
    await vi.waitFor(() => expect(document.activeElement).not.toBe(card));
    await fireEvent.keyDown(document.activeElement ?? document.body, { key: 'Escape' });
    await vi.waitFor(() => expect(panel()).toBeNull());
    await vi.waitFor(() => expect(document.activeElement).toBe(card));
  });

  it('the overview’s: its task files’ tasks by project, not the archives in its charts', () => {
    loadIntoDashboard({ tasks: [] });
    dashboard.loadedAt = NOW;
    const byProject = (tasks: Task[]) => withKinds(tasks, DEFAULT_VOCABULARY).map((t) => ({ ...t, type: 'One' }));
    const source = (archivedToo: boolean) => ({
      tasks: archivedToo ? [...live, ...archived] : live,
      claims: new Map(),
      byProject: byProject(archivedToo ? [...live, ...archived] : live),
      liveByProject: byProject(live),
      archived: true,
      projects: [{ name: 'One', color: 'red' }],
      of: (w: string) => w,
    });
    const one = render(ActivityWidget, { source: source(false) });
    const shown = pill(one.container);
    one.unmount();
    expect(shown.label).toBe('Activity: 2 tasks completed, archived tasks left out');
    const two = render(ActivityWidget, { source: source(true) });
    expect(pill(two.container)).toEqual(shown);
  });
});
