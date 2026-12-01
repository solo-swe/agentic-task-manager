import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import InboxPage from '../../src/lib/inbox/InboxPage.svelte';
import type { InboxListing } from '../../src/lib/api/inbox';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard, settled } from './components.helpers';

// The Inbox page (lib/inbox/InboxPage.svelte, ATM-762): the client (api/inbox.ts) is a stub here, as are the address
// and the navigation

const where = vi.hoisted(() => ({ address: '/projects/fixture/inbox' }));
const navigate = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/navigation', async (actual) => ({
  ...(await actual()),
  navigate,
  currentAddress: () => where.address,
}));
const api = vi.hoisted(() => ({
  loadInbox: vi.fn(),
  addItem: vi.fn(),
  editItem: vi.fn(),
  discardItem: vi.fn(),
  restoreItem: vi.fn(),
}));
vi.mock('../../src/lib/api/inbox', () => api);

const listing = (items: InboxListing['items']): InboxListing => ({ items, created: 2, discarded: 1, injected: 1 });
const ITEMS: InboxListing['items'] = [
  { id: 'IN-4', text: 'Scroll to the moved card\nAnd keep it in view.', state: 'created', created_by: 'Hakan' },
  {
    id: 'IN-3',
    text: 'Look at how others triage',
    state: 'created',
    created_by: 'claude:ab12',
    from_project: 'LFB',
  },
  { id: 'IN-2', text: 'a dark sidebar?', state: 'discarded', reason: 'The themes set it.' },
  { id: 'IN-1', text: 'Remember the diff position', state: 'injected', tasks: ['T-001', 'LFB-5'] },
];
const ok = { ok: true as const, body: {} };

describe('InboxPage', () => {
  beforeEach(() => {
    loadIntoDashboard(standard);
    dashboard.projectId = 'fixture';
    // Every item listed, whatever became of it
    where.address = '/projects/fixture/inbox?state=all';
    dashboard.address = where.address;
    for (const f of Object.values(api)) f.mockReset();
    api.loadInbox.mockResolvedValue({ unchanged: false, listing: listing(ITEMS), validators: {} });
    for (const f of [api.addItem, api.editItem, api.discardItem, api.restoreItem]) f.mockResolvedValue(ok);
    navigate.mockClear();
  });
  afterEach(() => {
    dashboard.projectId = null;
  });

  const row = (c: HTMLElement, id: string) => c.querySelector<HTMLElement>(`[data-item="${id}"]`)!;

  it('lists the items by their first line, with the counts; each state its own actions', async () => {
    const { container } = render(InboxPage);
    await waitFor(() => expect(container.querySelectorAll('.inbox-item')).toHaveLength(4));
    // Every item asked for: the filters are read from them (ATM-798)
    expect(api.loadInbox).toHaveBeenCalledWith('fixture', 'all', false, undefined, undefined);
    expect(row(container, 'IN-4').querySelector('.inbox-title')).toHaveTextContent('Scroll to the moved card');
    expect([...container.querySelectorAll('.inbox-chip')].map((c) => c.textContent)).toEqual([
      'Not processed2',
      'Tasks created1',
      'Planned0',
      'In progress0',
      'Closed0',
      'Discarded1',
      'All4',
    ]);
    const actions = (id: string) =>
      [...row(container, id).querySelectorAll<HTMLElement>('[data-action]')].map((a) => a.dataset.action);
    expect(actions('IN-4')).toEqual(['edit', 'discard']);
    expect(actions('IN-2')).toEqual(['restore']);
    expect(actions('IN-1')).toEqual([]);
    expect(row(container, 'IN-2')).toHaveTextContent('discarded: The themes set it.');
    // Left by another project's agent (ATM-772): from that project; the project's own say nothing of it
    expect(row(container, 'IN-3').querySelector('.inbox-from')).toHaveTextContent('from LFB');
    expect(row(container, 'IN-3').querySelector('.inbox-from')).toHaveAttribute(
      'title',
      'Left here by claude:ab12 working in LFB',
    );
    expect(row(container, 'IN-4').querySelector('.inbox-from')).toBeNull();
    // Injected: its tasks, this project's a link to its details here, another's as text
    const tasks = row(container, 'IN-1').querySelector('.inbox-tasks')!;
    expect(tasks.querySelector('a[data-task="T-001"]')).toHaveAttribute(
      'href',
      '/projects/fixture/inbox?state=all&task=T-001',
    );
    expect(tasks).toHaveTextContent('LFB-5');
    expect(tasks.querySelector('a[data-task="LFB-5"]')).toBeNull();
    // Without states in the answer, the keys alone
    expect(tasks.querySelector('.inbox-task-status')).toBeNull();
  });

  it('an injected item’s tasks say what each is now: its status by its label, one atm can’t find so (ATM-773)', async () => {
    api.loadInbox.mockResolvedValue({
      unchanged: false,
      listing: listing([
        {
          id: 'IN-1',
          text: 'Remember the diff position',
          state: 'injected',
          tasks: ['T-001', 'LFB-5', 'T-099'],
          task_states: [
            { key: 'T-001', found: true, name: 'One', status: 'done', kind: 'done', archived: false },
            { key: 'LFB-5', found: true, name: 'Theirs', status: 'in_progress', kind: 'active', project: 'lfb' },
            { key: 'T-099', found: false },
          ],
        },
      ]),
      validators: {},
    });
    const { container } = render(InboxPage);
    await waitFor(() => expect(row(container, 'IN-1')).toBeTruthy());
    const states = [...row(container, 'IN-1').querySelectorAll<HTMLElement>('.inbox-task-status')];
    expect(states.map((s) => [s.textContent, s.dataset.kind, s.title])).toEqual([
      ['Done', 'done', 'One'],
      ['In Progress', 'active', 'Theirs'],
      ['not found', 'missing', 'atm can’t find this task'],
    ]);
  });

  // ATM-798 (IN-16): an injected item under what became of its tasks, each filter with its count
  it('the filters: not processed, by what became of the tasks, discarded, all; each lists its items', async () => {
    const injected = (id: string, task_states: InboxListing['items'][number]['task_states']) => ({
      id,
      text: id,
      state: 'injected' as const,
      tasks: task_states!.map((s) => s.key),
      task_states,
    });
    api.loadInbox.mockResolvedValue({
      unchanged: false,
      listing: listing([
        { id: 'IN-9', text: 'open', state: 'created' },
        injected('IN-8', [{ key: 'T-1', found: true, status: 'todo', kind: 'todo' }]),
        injected('IN-7', [{ key: 'T-2', found: true, status: 'todo', kind: 'todo', sprint: 'S1' }]),
        injected('IN-6', [
          { key: 'T-3', found: true, status: 'done', kind: 'done', sprint: 'S1' },
          { key: 'T-4', found: true, status: 'todo', kind: 'todo' },
        ]),
        injected('IN-5', [{ key: 'T-5', found: true, status: 'done', kind: 'done', archived: true }]),
        { id: 'IN-2', text: 'no', state: 'discarded', reason: 'No.' },
      ]),
      validators: {},
    });
    const { container, rerender } = render(InboxPage);
    await waitFor(() => expect(container.querySelectorAll('.inbox-item')).toHaveLength(6));
    expect([...container.querySelectorAll('.inbox-chip')].map((c) => c.textContent)).toEqual([
      'Not processed1',
      'Tasks created1',
      'Planned1',
      'In progress1',
      'Closed1',
      'Discarded1',
      'All6',
    ]);
    const listed = () => [...container.querySelectorAll<HTMLElement>('.inbox-item')].map((i) => i.dataset.item);
    for (const [state, ids] of [
      ['created', ['IN-9']],
      ['tasks', ['IN-8']],
      ['planned', ['IN-7']],
      ['progress', ['IN-6']],
      ['closed', ['IN-5']],
    ] as const) {
      where.address = `/projects/fixture/inbox?state=${state}`;
      dashboard.address = where.address;
      await rerender({});
      await waitFor(() => expect(listed()).toEqual(ids));
      expect(container.querySelector(`.inbox-chip[data-state="${state}"]`)).toHaveAttribute('aria-pressed', 'true');
    }
    // Another filter is the same answer: not asked again
    expect(api.loadInbox).toHaveBeenCalledTimes(1);
  });

  it('the rest of an item’s text on a click on its title', async () => {
    const { container } = render(InboxPage);
    await waitFor(() => expect(row(container, 'IN-4')).toBeTruthy());
    const title = row(container, 'IN-4').querySelector<HTMLButtonElement>('button.inbox-title')!;
    await fireEvent.click(title);
    expect(title).toHaveAttribute('aria-expanded', 'true');
    expect(row(container, 'IN-4').querySelector('.inbox-text')).toBeTruthy();
    // One line: no more text to show, but the item opens on its thread (ATM-812)
    const short = row(container, 'IN-3').querySelector<HTMLButtonElement>('button.inbox-title')!;
    await fireEvent.click(short);
    expect(row(container, 'IN-3').querySelector('.inbox-text')).toBeNull();
    expect(row(container, 'IN-3').querySelector('#inbox-thread-IN-3')).toBeTruthy();
  });

  it('the quick-add box is focused; Enter adds and empties it, keeping the focus; ⇧Enter is a new line', async () => {
    const { container } = render(InboxPage);
    const box = container.querySelector<HTMLTextAreaElement>('#inbox-add-text')!;
    expect(document.activeElement).toBe(box);
    await fireEvent.input(box, { target: { value: 'two lines' } });
    await fireEvent.keyDown(box, { key: 'Enter', shiftKey: true });
    expect(api.addItem).not.toHaveBeenCalled();
    await fireEvent.keyDown(box, { key: 'Enter' });
    await waitFor(() => expect(api.addItem).toHaveBeenCalledWith('fixture', 'two lines'));
    await waitFor(() => expect(box.value).toBe(''));
    expect(document.activeElement).toBe(box);
    // Asked again after it
    expect(api.loadInbox.mock.calls.length).toBeGreaterThan(1);
  });

  it('a refused add says why and keeps the text', async () => {
    api.addItem.mockResolvedValue({ ok: false, message: 'an item of at most 20,000 characters' });
    const { container } = render(InboxPage);
    const box = container.querySelector<HTMLTextAreaElement>('#inbox-add-text')!;
    await fireEvent.input(box, { target: { value: 'x' } });
    await fireEvent.click(container.querySelector('#inbox-add')!);
    await waitFor(() => expect(container.querySelector('#inbox-problem')).toHaveTextContent('20,000'));
    expect(box.value).toBe('x');
  });

  it('the filter and archived are the address’s: a choice is a step there; the address’s is asked', async () => {
    where.address = '/projects/fixture/inbox?state=discarded&archived=1';
    dashboard.address = where.address;
    const { container } = render(InboxPage);
    await waitFor(() => expect(api.loadInbox).toHaveBeenCalledWith('fixture', 'all', true, undefined, undefined));
    expect(container.querySelector('[data-state="discarded"]')).toHaveAttribute('aria-pressed', 'true');
    // Only the discarded one listed
    await waitFor(() => expect(container.querySelectorAll('.inbox-item')).toHaveLength(1));
    expect(row(container, 'IN-2')).toBeTruthy();
    expect(container.querySelector<HTMLInputElement>('#inbox-archived')!.checked).toBe(true);
    await fireEvent.click(container.querySelector('.inbox-chip[data-state="all"]')!);
    expect(navigate).toHaveBeenLastCalledWith('/projects/fixture/inbox?state=all&archived=1');
    await fireEvent.click(container.querySelector('#inbox-archived')!);
    expect(navigate).toHaveBeenLastCalledWith('/projects/fixture/inbox?state=discarded');
  });

  it('Discard asks why, and needs a reason; Restore brings one back', async () => {
    const { container } = render(InboxPage);
    await waitFor(() => expect(row(container, 'IN-3')).toBeTruthy());
    await fireEvent.click(row(container, 'IN-3').querySelector('[data-action="discard"]')!);
    await settled();
    const confirm = document.querySelector<HTMLButtonElement>('#inbox-discard-confirm')!;
    expect(confirm.disabled).toBe(true);
    const reason = document.querySelector<HTMLTextAreaElement>('#inbox-discard-reason')!;
    await fireEvent.input(reason, { target: { value: '  Done already. ' } });
    await fireEvent.click(confirm);
    await waitFor(() => expect(api.discardItem).toHaveBeenCalledWith('fixture', 'IN-3', 'Done already.'));
    await fireEvent.click(row(container, 'IN-2').querySelector('[data-action="restore"]')!);
    await waitFor(() => expect(api.restoreItem).toHaveBeenCalledWith('fixture', 'IN-2'));
  });

  it('Edit changes an open item’s text in place', async () => {
    const { container } = render(InboxPage);
    await waitFor(() => expect(row(container, 'IN-3')).toBeTruthy());
    await fireEvent.click(row(container, 'IN-3').querySelector('[data-action="edit"]')!);
    const text = screen.getByRole('textbox', { name: "The item's text" }) as HTMLTextAreaElement;
    expect(text.value).toBe('Look at how others triage');
    await fireEvent.input(text, { target: { value: 'Look at how Linear triages' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(api.editItem).toHaveBeenCalledWith('fixture', 'IN-3', 'Look at how Linear triages'));
  });

  it('an empty inbox says how it is used; one that can’t be read, why', async () => {
    where.address = '/projects/fixture/inbox';
    dashboard.address = where.address;
    api.loadInbox.mockResolvedValue({ unchanged: false, listing: listing([]), validators: {} });
    const one = render(InboxPage);
    await waitFor(() => expect(one.container.querySelector('#inbox-empty')).toHaveTextContent('/atm-triage-inbox'));
    one.unmount();
    api.loadInbox.mockRejectedValue(new Error('HTTP 500'));
    const two = render(InboxPage);
    await waitFor(() => expect(two.container.querySelector('#inbox-problem')).toHaveTextContent('HTTP 500'));
  });
});
