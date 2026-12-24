import { fireEvent, render } from '@testing-library/svelte';
import { beforeEach, describe, expect, it } from 'vitest';
import Header from '../../src/lib/shell/Header.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import type { TasksFile } from '../../src/lib/types';
import archive from '../fixtures/archive.json';
import sprints from '../fixtures/sprints.json';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

describe('Header', () => {
  beforeEach(() => loadIntoDashboard(standard));

  it('has no attention count when nothing needs the user', () => {
    const { container } = render(Header);
    expect(container.querySelector('#attention-count')).toBeNull();
  });

  it('shows how many tasks are archived, from meta.archived, else as atm’s tally counts the archive', () => {
    loadIntoDashboard({ ...standard, meta: { ...standard.meta, archived: 600 } });
    const { container } = render(Header);
    // Its phases read as sprints (not migrated)
    expect(container.querySelector('#subtitle')).toHaveTextContent('12 tasks across 3 sprints · 600 archived —');
    loadIntoDashboard(standard, archive as TasksFile);
    expect(dashboard.archivedCount).toBe((archive as TasksFile).tasks?.length);
  });

  it('the archived count is a toggle for Include archived (T-354)', async () => {
    loadIntoDashboard({ ...standard, meta: { ...standard.meta, archived: 3 } }, archive as TasksFile);
    const { container } = render(Header);
    const toggle = container.querySelector<HTMLButtonElement>('#archived-count')!;
    expect(toggle.tagName).toBe('BUTTON');
    expect(toggle).toHaveTextContent('3 archived');
    expect(toggle).toHaveAttribute('aria-pressed', 'false');
    await fireEvent.click(toggle);
    expect(dashboard.includeArchived).toBe(true);
    expect(toggle).toHaveTextContent('showing 3 archived');
    expect(toggle).toHaveAttribute('aria-pressed', 'true');
    expect(toggle.title).toBe('Hide the archived tasks again');
    await fireEvent.click(toggle);
    expect(dashboard.includeArchived).toBe(false);
    expect(toggle).toHaveTextContent(/^3 archived$/);
  });

  it('without an archive, no toggle: the subtitle is one text, as before the archive existed', () => {
    const { container } = render(Header);
    expect(container.querySelector('#archived-count')).toBeNull();
    expect(container.querySelector('#subtitle')).toHaveTextContent(
      '12 tasks across 3 sprints — loaded from tasks.json',
    );
  });

  it('counts the sprints and the backlog in a migrated project (SR-7.6)', () => {
    loadIntoDashboard(sprints as TasksFile);
    const { container } = render(Header);
    expect(container.querySelector('#subtitle')).toHaveTextContent('5 tasks across 2 sprints · 1 in the backlog');
  });

  it('counts the tasks atm’s summary says need you, and lists them (ATM-1221: not the page’s tasks)', async () => {
    // atm's summary (ATM-717): T-005 waits for its review, T-008 on a question for you; one without an ID isn't listed
    loadIntoDashboard(standard);
    const counts = { review: 1, blocked_on_user: 1, together: 0, code_reviews: 0 };
    const summary = {
      needs_you: counts,
      needs_you_by_scope: { all: counts, active_sprint: counts },
      needs_you_tasks: [
        { id: 'T-005', name: 'Five', reason: 'review' },
        { id: 'T-008', name: 'Eight', reason: 'blocked' },
        { id: null, name: 'Lost', reason: 'blocked' },
      ],
      needs_you_reviews: [],
    };
    Object.assign(dashboard, {
      projectId: 'p1',
      projects: [{ id: 'p1', name: 'P1', summary } as unknown as (typeof dashboard.projects)[number]],
    });
    const { container } = render(Header);
    const chip = container.querySelector('#attention-count')!;
    expect(chip).toHaveTextContent('2 need you');
    await fireEvent.click(chip);
    expect([...container.querySelectorAll('.needs-you-row')].map((r) => r.getAttribute('data-id'))).toEqual([
      'T-005',
      'T-008',
    ]);
    expect(dashboard.detailOpen).toBe(false);
  });
});
