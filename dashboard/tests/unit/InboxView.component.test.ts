import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import InboxView from '../../src/lib/inbox/InboxView.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import { GroupPages, listSource } from '../../src/lib/tasks/list-source.svelte';
import type { TasksFile } from '../../src/lib/types';
import { fixtureTask, loadIntoDashboard } from './components.helpers';

// The Inbox page (ATM-1172): the quick-add box, the board or the list over the items the page holds, and Waiting on
// you. Adding is the tasks' route (stubbed, ATM-1182); Asked of you has its own tests
const sent = vi.hoisted(() => ({
  added: [] as unknown[][],
  answer: { ok: true } as { ok: boolean; message?: string },
}));
vi.mock('../../src/lib/api/task-edits', () => ({
  addInboxItem: async (...args: unknown[]) => (sent.added.push(args), sent.answer),
}));
vi.mock('../../src/lib/api/inbox', () => ({
  loadAsked: async () => ({ unchanged: false, asked: [], validators: {} }),
}));
const prefs = vi.hoisted(() => new Map<string, unknown>());
vi.mock('../../src/lib/prefs', async (original) => ({
  ...(await original<typeof import('../../src/lib/prefs')>()),
  getPref: (key: string, fallback: unknown) => (prefs.has(key) ? prefs.get(key) : fallback),
  setPref: (key: string, value: unknown) => prefs.set(key, value),
}));

const data = (tasks: unknown[]) => ({ meta: { project: 'P' }, tasks }) as unknown as TasksFile;
const asking = { id: 'u1', key: 'ATM-IN-1', name: 'A note', status: 'todo', comments: [{ id: 'c1', issue: true }] };

let reload: ReturnType<typeof vi.spyOn>;
beforeEach(() => {
  sent.added = [];
  sent.answer = { ok: true };
  prefs.clear();
  dashboard.projectId = 'p1';
  loadIntoDashboard(data([]));
  reload = vi.spyOn(dashboard.loader, 'reload').mockResolvedValue(undefined);
});
afterEach(() => {
  dashboard.projectId = null;
  reload.mockRestore();
});

describe('InboxView', () => {
  it('Enter adds the box’s text, empties it and keeps the focus; ⇧Enter is a new line', async () => {
    const { container } = render(InboxView);
    const box = container.querySelector<HTMLTextAreaElement>('#inbox-add-text')!;
    await fireEvent.input(box, { target: { value: ' Fix the login ' } });
    await fireEvent.keyDown(box, { key: 'Enter', shiftKey: true });
    expect(sent.added).toEqual([]);
    await fireEvent.keyDown(box, { key: 'Enter' });
    await waitFor(() => expect(reload).toHaveBeenCalled());
    expect(sent.added).toEqual([['p1', 'Fix the login']]);
    expect(box).toHaveValue('');
    expect(document.activeElement).toBe(box);
  });

  it('a refusal is said, and the text kept', async () => {
    sent.answer = { ok: false, message: 'the inbox is full' };
    const { container } = render(InboxView);
    const box = container.querySelector<HTMLTextAreaElement>('#inbox-add-text')!;
    await fireEvent.input(box, { target: { value: 'x' } });
    await fireEvent.click(container.querySelector('#inbox-add')!);
    await waitFor(() => expect(container.querySelector('#inbox-problem')).toHaveTextContent('the inbox is full'));
    expect(box).toHaveValue('x');
  });

  it('the board by default, the list once chosen, remembered', async () => {
    const { container } = render(InboxView);
    expect(container.querySelector('#kanban')).not.toBeNull();
    await fireEvent.click(container.querySelector('#inbox-list')!);
    expect(container.querySelector('#kanban')).toBeNull();
    expect(prefs.get('inboxLayout')).toBe('list');
    expect(container.querySelector('#inbox-list')).toHaveAttribute('aria-pressed', 'true');
  });

  it('an empty inbox says how to fill it; Waiting on you only when a question waits', () => {
    const { container } = render(InboxView);
    expect(container.querySelector('#inbox-empty')).not.toBeNull();
    expect(container.querySelector('#inbox-waiting-filter')).toBeNull();
  });

  it('Waiting on you lists the items with a question for you, as atm answers its query (ATM-1240)', async () => {
    loadIntoDashboard(data([asking, { id: 'u2', key: 'ATM-IN-2', name: 'Other', status: 'todo' }]));
    dashboard.tab = 'inbox';
    listSource.query = new URLSearchParams('collection=inbox');
    // atm's pages: the item with a question for Waiting on you, none for the board's columns
    const kinds = { todo: 1, active: 0, review: 0, blocked: 0, done: 0, skipped: 0 };
    const waiting = new GroupPages('p1', new URLSearchParams(), false, async () => ({
      tasks: [fixtureTask('u1')],
      total: 1,
      kinds,
    }));
    await waiting.start();
    const asked: string[] = [];
    const pagesOf = vi.spyOn(listSource, 'pagesOf').mockImplementation((key, query) => {
      asked.push(`${key} ${query}`);
      return key === 'inbox:waiting' ? waiting : null;
    });
    try {
      const { container } = render(InboxView);
      const toggle = container.querySelector('#inbox-waiting-filter')!;
      expect(toggle).toHaveTextContent('Waiting on you (1)');
      expect(asked).toContain('inbox:waiting collection=inbox&question_for_you=true');
      await fireEvent.click(toggle);
      expect(
        [...container.querySelectorAll<HTMLElement>('#inbox-waiting .task-card')].map((c) => c.dataset.id),
      ).toEqual(['u1']);
    } finally {
      pagesOf.mockRestore();
      listSource.query = null;
    }
  });
});
