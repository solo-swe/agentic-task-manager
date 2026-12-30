import { fireEvent, render } from '@testing-library/svelte';
import { createRawSnippet, tick } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import ScopeBar from '../../src/lib/shell/ScopeBar.svelte';
import { ACTIVE, BACKLOG } from '../../src/lib/filters';
import { dashboard } from '../../src/lib/state.svelte';
import type { Release as StoredRelease, Sprint as StoredSprint } from '$generated/api';
import type { Task } from '../../src/lib/types';
import sprintsFile from '../fixtures/sprints.json';
import { loadIntoDashboard, settled } from './components.helpers';
import { servedOf } from './views';
import { matchingOf } from '../../src/lib/tally';

vi.mock('../../src/lib/tally', async (actual) => ({
  ...(await actual<typeof import('../../src/lib/tally')>()),
  matchingOf: vi.fn(() => ({ matching: 0, of: 0 })),
}));

const NOW = Date.parse('2026-04-09T12:00:00Z');
const stored = servedOf(sprintsFile);

function load(
  edit: (t: Task) => Partial<Task> = () => ({}),
  sprints: StoredSprint[] = stored.sprints ?? [],
  releases: StoredRelease[] = stored.releases ?? [],
) {
  const tasks = (stored.file.tasks ?? []).map((t) => ({ ...t, ...edit(t) }));
  loadIntoDashboard({ ...stored.file, tasks }, undefined, undefined, {
    sprintRecords: sprints,
    releaseRecords: releases,
  });
  dashboard.loadedAt = NOW;
  dashboard.tab = 'kanban';
}

const adaClosed = () =>
  (stored.sprints ?? []).map((s) => (s.id === 'Ada Lovelace' ? { ...s, state: 'closed' as const } : s));

const text = (c: HTMLElement, selector: string) => c.querySelector(selector)?.textContent?.replace(/\s+/g, ' ').trim();

describe('ScopeBar (T-323)', () => {
  beforeEach(() => load());

  it('the active sprint: its goal, due date, release and progress, marked ▶', async () => {
    const model = dashboard.sprints;
    const figures = { days_left: 3, added: 1, carried: 1 };
    dashboard.sprints = {
      ...model,
      sprints: model.sprints.map((s) => (s.id === 'Ada Lovelace' ? { ...s, ...figures } : s)),
    };
    dashboard.view.setSprintScope([ACTIVE]);
    const { container } = render(ScopeBar);
    await tick();
    expect(container.querySelector('#scope-bar')?.getAttribute('data-state')).toBe('active');
    expect(text(container, '#scope-trigger')).toBe('Ada Lovelace');
    expect(container.querySelector('#scope-trigger .sprint-marker.active')).not.toBeNull();
    expect(text(container, '.sprint-goal')).toBe('Sign-in, end to end');
    expect(text(container, '.sprint-due')).toBe('due in 3 days');
    expect(text(container, '.sprint-release')).toBe('release 1.0');
    expect(text(container, '.sprint-progress')).toBe('0 of 3 done');
    expect(text(container, '.sprint-added')).toBe('1 added mid-sprint');
    expect(text(container, '.sprint-carried')).toBe('1 carried in');
    expect(container.querySelector('#scope-filtered')).toBeNull();
  });

  it('narrowed by other filters or the search: "showing N, filtered"; ✕ clears them and keeps the sprint', async () => {
    dashboard.view.setSprintScope([ACTIVE]);
    dashboard.view.toggleFilter('status', 'todo');
    vi.mocked(matchingOf).mockReturnValue({ matching: 2, of: 5 });
    const { container } = render(ScopeBar);
    await tick();
    expect(text(container, '.sprint-progress')).toBe('0 of 3 done');
    expect(text(container, '#scope-filtered')).toBe('showing 2, filtered: Status To Do');
    await fireEvent.click(container.querySelector('#scope-filtered button')!);
    expect(dashboard.view.filters.status.size).toBe(0);
    expect([...dashboard.view.filters.sprint]).toEqual([ACTIVE]);
    expect(container.querySelector('#scope-filtered')).toBeNull();
  });

  it('the active sprint all done: close it, the release, more work from the backlog', async () => {
    load((t) => (t.sprint?.toLowerCase() === 'ada lovelace' ? { status: 'done' } : {}));
    dashboard.view.setSprintScope([ACTIVE]);
    const { container } = render(ScopeBar);
    await tick();
    expect(text(container, '#scope-done')).toBe('All 3 tasks done');
    expect(text(container, '#scope-hint')).toBe('Close it with /atm-close-sprint · release 1.0 is ready to ship');
    expect(container.querySelector('.scope-facts')?.textContent).toContain('Pull from the backlog (1 task)');
    expect(container.querySelector('.sprint-progress')).toBeNull();
  });

  it('the active sprint with only reviews or blocks left: settle them before closing', async () => {
    load((t) =>
      t.id === 'T-002' ? { status: 'in_review' } : t.sprint?.toLowerCase() === 'ada lovelace' ? { status: 'done' } : {},
    );
    dashboard.view.setSprintScope([ACTIVE]);
    const { container } = render(ScopeBar);
    await tick();
    expect(text(container, '#scope-hint')).toBe('1 in review: settle it before closing');
    expect(text(container, '.sprint-progress')).toBe('2 of 3 done');
  });

  it('an active sprint with no tasks: pull some from the backlog', async () => {
    load((t) => (t.sprint?.toLowerCase() === 'ada lovelace' ? { sprint: undefined } : {}));
    dashboard.view.setSprintScope([ACTIVE]);
    const { container } = render(ScopeBar);
    await tick();
    expect(text(container, '#scope-hint')).toBe(
      'No tasks yet · pull some from the backlog (4 tasks) with /atm-plan-sprint',
    );
  });

  it('a planned sprint: its size, and how to start it: once the active one is closed', async () => {
    dashboard.view.setSprintScope(['Alan Turing']);
    const { container } = render(ScopeBar);
    await tick();
    expect(text(container, '.sprint-state')).toBe('planned');
    expect(text(container, '.sprint-size')).toBe('0 tasks');
    expect(text(container, '#scope-hint')).toBe(
      'starts once Ada Lovelace is closed · /atm-close-sprint then /atm-plan-sprint',
    );
    load(undefined, adaClosed());
    dashboard.view.setSprintScope(['Alan Turing']);
    await tick();
    expect(text(container, '#scope-hint')).toBe('start it with /atm-plan-sprint');
  });

  it('open tasks left in a closed sprint: noted on it, and on All tasks with a link to those sprints', async () => {
    load((t) => (t.id === 'T-001' ? { status: 'todo' } : {}));
    dashboard.view.setSprintScope(['Foundations']);
    const { container } = render(ScopeBar);
    await tick();
    expect(text(container, '#scope-leftovers')).toBe(
      '1 open after closing · no loop takes it · move it with /atm-plan-sprint',
    );
    dashboard.view.setSprintScope([]);
    await tick();
    expect(text(container, '#scope-leftovers')).toBe(
      '1 task open in closed sprints · no loop takes it · move it with /atm-plan-sprint',
    );
    await fireEvent.click(container.querySelector('#scope-show-leftovers')!);
    expect([...dashboard.view.filters.sprint]).toEqual(['Foundations']);
  });

  it("a closed sprint's release: released once it shipped", async () => {
    const sprints = (stored.sprints ?? []).map((s) => (s.id === 'Foundations' ? { ...s, release: '0.9' } : s));
    load(undefined, sprints, [{ id: '0.9', state: 'released' } as StoredRelease]);
    dashboard.view.setSprintScope(['Foundations']);
    const { container } = render(ScopeBar);
    await tick();
    expect(text(container, '.sprint-release')).toBe('released 0.9');
  });

  it('a closed sprint: marked ✓, its dates, progress and where its unfinished tasks went', async () => {
    dashboard.view.setSprintScope(['Foundations']);
    const { container } = render(ScopeBar);
    await tick();
    expect(container.querySelector('#scope-trigger .sprint-marker.closed')).not.toBeNull();
    expect(text(container, '.sprint-state')).toBe('closed');
    expect(text(container, '.sprint-dates')).toMatch(/^Apr 1 – Apr 5$/);
    expect(text(container, '.sprint-progress')).toBe('1 of 1 done');
    expect(text(container, '.sprint-carried')).toBe('1 carried to Ada Lovelace');
    expect(container.querySelector('.sprint-due')).toBeNull();
  });

  it('the backlog, and several sprints', async () => {
    dashboard.view.setSprintScope([BACKLOG]);
    const { container } = render(ScopeBar);
    await tick();
    expect(text(container, '#scope-trigger')).toBe('Backlog');
    expect(text(container, '.sprint-size')).toBe('1 task in no sprint');
    dashboard.view.setSprintScope([ACTIVE, 'Foundations']);
    await tick();
    expect(text(container, '#scope-trigger')).toBe('Filtered: 2 selected');
    expect(text(container, '.sprint-goal')).toBe('Foundations, Ada Lovelace');
    expect(text(container, '.sprint-progress')).toBe('1 of 4 done');
    expect(container.querySelector('#kanban-group-by-sprint')).not.toBeNull();
  });

  it('all tasks while a sprint is active: a link back to it', async () => {
    dashboard.view.setSprintScope([]);
    const { container } = render(ScopeBar);
    await tick();
    expect(text(container, '#scope-trigger')).toBe('All tasks');
    expect(text(container, '#scope-hint')).toBe('Ada Lovelace is active');
    await fireEvent.click(container.querySelector('#scope-show-active')!);
    expect([...dashboard.view.filters.sprint]).toEqual([ACTIVE]);
  });

  it('no active sprint: the last closed and the next planned, and how to start it; ACTIVE selects nothing', async () => {
    load(undefined, adaClosed());
    dashboard.view.setSprintScope([ACTIVE]);
    const { container } = render(ScopeBar);
    await tick();
    expect(text(container, '#scope-trigger')).toBe('All tasks');
    expect(text(container, '#scope-hint')).toMatch(
      /^No active sprint · last: Foundations, closed .+ · next planned: Alan Turing \(0 tasks\) · start it with \/atm-plan-sprint$/,
    );
  });

  it('the menu sets the Sprint filter to one choice', async () => {
    dashboard.view.setSprintScope([ACTIVE]);
    const { container } = render(ScopeBar);
    await tick();
    await fireEvent.click(container.querySelector('#scope-trigger')!);
    const choices = [...container.querySelectorAll('.scope-choice')].map((c) => c.getAttribute('data-scope'));
    expect(choices).toEqual([ACTIVE, 'Alan Turing', BACKLOG, 'all', 'Foundations']);
    expect(container.querySelector('#scope-menu')).toHaveAttribute('role', 'menu');
    expect(container.querySelector(`.scope-choice[aria-checked="true"]`)?.getAttribute('data-scope')).toBe(ACTIVE);
    expect(container.querySelector(`.scope-choice[data-scope="${BACKLOG}"]`)).toHaveAttribute('role', 'menuitemradio');
    await settled();
    await fireEvent.click(container.querySelector(`.scope-choice[data-scope="${BACKLOG}"]`)!);
    expect([...dashboard.view.filters.sprint]).toEqual([BACKLOG]);
    await vi.waitFor(() => expect(container.querySelector('#scope-menu')).toBeNull());
  });

  it('the Kanban options show on the Kanban only; Group by sprint only with more than one sprint', async () => {
    dashboard.view.setSprintScope([ACTIVE]);
    const { container } = render(ScopeBar);
    await tick();
    expect(container.querySelector('#kanban-show-skipped')).not.toBeNull();
    expect(container.querySelector('#kanban-group-by-sprint')).toBeNull();
    dashboard.tab = 'list';
    await tick();
    expect(container.querySelector('#kanban-show-skipped')).toBeNull();
  });

  it('a project without sprints has no scope bar', () => {
    loadIntoDashboard({ meta: { project: 'Plain' }, tasks: [] });
    const { container } = render(ScopeBar);
    expect(container.querySelector('#scope-bar')).toBeNull();
  });

  const tools = createRawSnippet(() => ({ render: () => '<input id="view-search" />' }));

  it('a view’s tools should sit in its scope bar, with the sprint', () => {
    const { container } = render(ScopeBar, { tools });
    expect(container.querySelector('#scope-bar .scope-tools #view-search')).not.toBeNull();
    expect(container.querySelector('#scope-trigger')).not.toBeNull();
  });

  it('a project without sprints should still have a bar for its view’s tools, and nothing else in it', () => {
    loadIntoDashboard({ meta: { project: 'Plain' }, tasks: [] });
    const { container } = render(ScopeBar, { tools });
    expect(container.querySelector('#scope-bar')?.getAttribute('data-scope')).toBe('none');
    expect(container.querySelector('#scope-bar #view-search')).not.toBeNull();
    expect(container.querySelector('#scope-trigger')).toBeNull();
  });
});
