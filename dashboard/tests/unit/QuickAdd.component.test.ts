import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import QuickAdd from '../../src/lib/inbox/QuickAdd.svelte';
import type { ProjectEntry } from '../../src/lib/load';
import { dashboard } from '../../src/lib/state.svelte';

const sent = vi.hoisted(() => ({
  added: [] as unknown[][],
  answer: { ok: true } as { ok: boolean; message?: string; body?: Record<string, unknown> },
  went: [] as string[],
}));
vi.mock('../../src/lib/navigation', async (original) => ({
  ...(await original<typeof import('../../src/lib/navigation')>()),
  currentAddress: () => '/projects/atm/kanban',
  navigate: (address: string) => void sent.went.push(address),
}));
vi.mock('../../src/lib/api/task-edits', () => ({
  addInboxItem: async (...args: unknown[]) => (sent.added.push(args), sent.answer),
}));
const prefs = vi.hoisted(() => new Map<string, unknown>());
vi.mock('../../src/lib/prefs', async (original) => ({
  ...(await original<typeof import('../../src/lib/prefs')>()),
  getPref: (key: string, fallback: unknown) => (prefs.has(key) ? prefs.get(key) : fallback),
  setPref: (key: string, value: unknown) => prefs.set(key, value),
}));

const entry = (id: string, name: string, missing = false) =>
  ({ id, name, path: `/src/${id}`, missing, summary: null }) as ProjectEntry;
const $ = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
const open = () => $('#quick-add-overlay')?.classList.contains('open') ?? false;

let reload: ReturnType<typeof vi.spyOn>;
beforeEach(() => {
  sent.added = [];
  sent.answer = { ok: true };
  sent.went = [];
  dashboard.editOnOpen = null;
  prefs.clear();
  dashboard.closeDialog();
  dashboard.projects = [entry('atm', 'ATM'), entry('old', 'Old', true), entry('web', 'Web')];
  dashboard.projectId = 'atm';
  reload = vi.spyOn(dashboard.loader, 'reload').mockResolvedValue(undefined);
});
afterEach(() => {
  dashboard.closeDialog();
  dashboard.projects = [];
  dashboard.projectId = null;
  reload.mockRestore();
});

async function pressQ() {
  render(QuickAdd);
  await fireEvent.keyDown(window, { key: 'q' });
  await waitFor(() => expect(open()).toBe(true));
}

describe('QuickAdd', () => {
  it('q opens it on the project last added to, the box focused; the picker lists the projects that are there', async () => {
    prefs.set('quickAddProject', 'web');
    await pressQ();
    expect($<HTMLSelectElement>('#quick-add-project')).toHaveValue('web');
    expect([...document.querySelectorAll('#quick-add-project option')].map((o) => o.textContent)).toEqual([
      'ATM',
      'Web',
    ]);
    await waitFor(() => expect(document.activeElement).toBe($('#quick-add-text')));
  });

  it('opened another way (the app’s menu, its shortcut) it starts on the same project, a refusal before gone', async () => {
    sent.answer = { ok: false, message: 'the inbox takes no more' };
    await pressQ();
    await fireEvent.input($('#quick-add-text')!, { target: { value: 'x' } });
    await fireEvent.keyDown($('#quick-add-text')!, { key: 'Enter' });
    await waitFor(() => expect($('#quick-add-problem')).not.toBeNull());
    dashboard.closeDialog();
    await waitFor(() => expect(open()).toBe(false));
    prefs.set('quickAddProject', 'web');
    dashboard.openDialog('quick-add');
    await waitFor(() => expect($<HTMLSelectElement>('#quick-add-project')).toHaveValue('web'));
    expect($('#quick-add-problem')).toBeNull();
  });

  it('q typed in a field, or with another dialog open, does nothing', async () => {
    render(QuickAdd);
    const input = document.body.appendChild(document.createElement('input'));
    await fireEvent.keyDown(input, { key: 'q' });
    expect(dashboard.dialog).toBeNull();
    dashboard.openDialog('agents');
    await fireEvent.keyDown(window, { key: 'q' });
    expect(dashboard.dialog).toBe('agents');
    input.remove();
  });

  it('Enter adds to the picked project, closes and remembers it; ⇧Enter is a new line', async () => {
    await pressQ();
    const box = $<HTMLTextAreaElement>('#quick-add-text')!;
    await fireEvent.change($('#quick-add-project')!, { target: { value: 'web' } });
    await fireEvent.input(box, { target: { value: ' Call the bank\nabout the card ' } });
    await fireEvent.keyDown(box, { key: 'Enter', shiftKey: true });
    expect(sent.added).toEqual([]);
    await fireEvent.keyDown(box, { key: 'Enter' });
    await waitFor(() => expect(dashboard.dialog).toBeNull());
    expect(sent.added).toEqual([['web', 'Call the bank\nabout the card']]);
    expect(prefs.get('quickAddProject')).toBe('web');
    expect(reload).not.toHaveBeenCalled();
  });

  it('an item added to the project shown reloads the page, so it shows', async () => {
    await pressQ();
    const box = $<HTMLTextAreaElement>('#quick-add-text')!;
    await fireEvent.input(box, { target: { value: 'x' } });
    await fireEvent.keyDown(box, { key: 'Enter' });
    await waitFor(() => expect(reload).toHaveBeenCalled());
    expect(sent.added).toEqual([['atm', 'x']]);
  });

  it('a refusal is said, the dialog stays open and the text kept', async () => {
    sent.answer = { ok: false, message: 'the inbox takes no more' };
    await pressQ();
    const box = $<HTMLTextAreaElement>('#quick-add-text')!;
    await fireEvent.input(box, { target: { value: 'x' } });
    await fireEvent.keyDown(box, { key: 'Enter' });
    await waitFor(() => expect($('#quick-add-problem')).toHaveTextContent('the inbox takes no more'));
    expect(dashboard.dialog).toBe('quick-add');
    expect(box).toHaveValue('x');
    expect(prefs.has('quickAddProject')).toBe(false);
  });

  it('empty text adds nothing', async () => {
    await pressQ();
    await fireEvent.keyDown($('#quick-add-text')!, { key: 'Enter' });
    expect(sent.added).toEqual([]);
    expect(dashboard.dialog).toBe('quick-add');
  });

  it('More… adds it, closes, and opens the new item over its project’s Inbox page in Edit mode (ATM-1269)', async () => {
    sent.answer = { ok: true, body: { item: { id: 'u7', number: 7, key: 'WEB-IN-7' } } };
    await pressQ();
    await fireEvent.change($('#quick-add-project')!, { target: { value: 'web' } });
    await fireEvent.input($('#quick-add-text')!, { target: { value: 'Call the bank\nabout the card' } });
    await fireEvent.click($('#quick-add-more')!);
    await waitFor(() => expect(dashboard.dialog).toBeNull());
    expect(sent.added).toEqual([['web', 'Call the bank\nabout the card']]);
    expect(sent.went).toEqual(['/projects/web/inbox?task=u7']);
    expect(dashboard.editOnOpen).toBe('u7');
    expect(dashboard.takeEditOnOpen('u7')).toBe(true);
    expect(dashboard.takeEditOnOpen('u7')).toBe(false);
  });

  it('⌘Enter and Ctrl+Enter do what More… does; an empty box adds and opens nothing', async () => {
    sent.answer = { ok: true, body: { item: { id: 'u3', number: 3, key: 'IN-3' } } };
    await pressQ();
    expect($<HTMLButtonElement>('#quick-add-more')).toBeDisabled();
    await fireEvent.keyDown($('#quick-add-text')!, { key: 'Enter', metaKey: true });
    expect(sent.added).toEqual([]);
    expect(dashboard.dialog).toBe('quick-add');
    await fireEvent.input($('#quick-add-text')!, { target: { value: 'x' } });
    await fireEvent.keyDown($('#quick-add-text')!, { key: 'Enter', ctrlKey: true });
    await waitFor(() => expect(dashboard.dialog).toBeNull());
    expect(sent.went).toEqual(['/projects/atm/inbox?task=u3']);
    expect(dashboard.editOnOpen).toBe('u3');
  });

  it('More… refused: said, nothing opened', async () => {
    sent.answer = { ok: false, message: 'the inbox takes no more' };
    await pressQ();
    await fireEvent.input($('#quick-add-text')!, { target: { value: 'x' } });
    await fireEvent.click($('#quick-add-more')!);
    await waitFor(() => expect($('#quick-add-problem')).toHaveTextContent('the inbox takes no more'));
    expect(sent.went).toEqual([]);
    expect(dashboard.editOnOpen).toBeNull();
  });

  it('with no project to add to, it says so', async () => {
    dashboard.projects = [entry('old', 'Old', true)];
    await pressQ();
    expect($('#quick-add-none')).not.toBeNull();
    expect($('#quick-add-text')).toBeNull();
  });
});
