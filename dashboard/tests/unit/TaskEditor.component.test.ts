import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import TaskEditor from '../../src/lib/details/TaskEditor.svelte';
import DetailPanel from '../../src/lib/details/DetailPanel.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import { forgetTab, THE_BROWSER_PAGE } from '../../src/lib/tab-parked';
import type { Task, TasksFile } from '../../src/lib/types';
import standard from '../fixtures/standard.json';
import { fixtureTask, loadIntoDashboard } from './components.helpers';
import { holdDetails, shown } from './task-detail.fakes';

const fakes = vi.hoisted(() => ({
  sent: [] as unknown[][],
  answer: { ok: true, body: {} } as { ok: true; body: object } | { ok: false; message: string },
}));
vi.mock('../../src/lib/api/task-edits', () => ({
  editTask: async (...args: unknown[]) => (fakes.sent.push(args), fakes.answer),
}));
vi.mock('../../src/lib/compmd', async (actual) => ({
  ...(await actual()),
  loadCompmd: (await import('./compmd.helpers')).realCompmd,
}));
vi.mock('../../src/lib/task-detail', async (actual) => ({
  ...(await actual()),
  loadTaskDetail: (await import('./task-detail.fakes')).fromLoaded,
}));

const T5 = (): Task => fixtureTask('T-005');

function editor(task: Task, collection: 'tasks' | 'inbox' = 'tasks') {
  const onsaved = vi.fn();
  const oncancel = vi.fn();
  const result = render(TaskEditor, { task, collection, refLabel: (id: string) => id, onsaved, oncancel });
  const field = <T extends HTMLElement>(id: string) => result.container.querySelector<T>(`#${id}`)!;
  return { ...result, onsaved, oncancel, field };
}

async function settled() {
  for (let i = 0; i < 3; i++) await tick();
}

beforeEach(() => {
  const tasks = standard.tasks.map((t) =>
    t.id === 'T-005' ? { ...t, labels: ['ui'], files: ['src/a.ts'], dependencies: ['T-001'] } : t,
  );
  loadIntoDashboard({ ...standard, tasks } as TasksFile);
  dashboard.projectId = 'fixture';
  fakes.sent = [];
  fakes.answer = { ok: true, body: {} };
  vi.spyOn(dashboard.loader, 'reload').mockResolvedValue(undefined as never);
});
afterEach(() => {
  dashboard.projectId = null;
  vi.restoreAllMocks();
});

describe('TaskEditor', () => {
  it('opens with the task’s fields, the name focused', () => {
    const { field } = editor(T5());
    const task = T5();
    expect(field<HTMLInputElement>('edit-name').value).toBe(task.name);
    expect(document.activeElement).toBe(field('edit-name'));
    expect(field<HTMLTextAreaElement>('edit-description').value).toBe(task.description ?? '');
    expect(field<HTMLSelectElement>('edit-type').value).toBe(task.type);
    expect(field<HTMLInputElement>('edit-labels').value).toBe('ui');
    expect(field<HTMLTextAreaElement>('edit-dependencies').value).toBe('T-001');
    expect(field<HTMLTextAreaElement>('edit-files').value).toBe('src/a.ts');
  });

  it('saves only what changed, as the user’s edit of the task by its key, then refreshes and closes', async () => {
    const { field, onsaved, oncancel } = editor(T5());
    await fireEvent.input(field('edit-name'), { target: { value: 'A better name' } });
    await fireEvent.input(field('edit-labels'), { target: { value: 'ui, api' } });
    await fireEvent.click(field('edit-save'));
    await settled();
    expect(fakes.sent).toEqual([['fixture', 'T-005', { name: 'A better name', add_labels: ['api'] }]]);
    expect(dashboard.loader.reload).toHaveBeenCalled();
    expect(onsaved).toHaveBeenCalledOnce();
    expect(oncancel).not.toHaveBeenCalled();
  });

  it('saves nothing when nothing changed, and closes', async () => {
    const { field, onsaved } = editor(T5());
    await fireEvent.click(field('edit-save'));
    await settled();
    expect(fakes.sent).toEqual([]);
    expect(onsaved).toHaveBeenCalledOnce();
  });

  it('shows atm’s refusal and stays open with the draft', async () => {
    fakes.answer = { ok: false, message: 'T-005 can’t depend on T-099, which doesn’t exist' };
    const { field, onsaved, container } = editor(T5());
    await fireEvent.input(field('edit-dependencies'), { target: { value: 'T-099' } });
    await fireEvent.click(field('edit-save'));
    await settled();
    expect(container.querySelector('#edit-error')).toHaveTextContent('T-099, which doesn’t exist');
    expect(onsaved).not.toHaveBeenCalled();
    expect(field<HTMLTextAreaElement>('edit-dependencies').value).toBe('T-099');
    expect(dashboard.loader.reload).not.toHaveBeenCalled();
  });

  it('can’t save without a name', async () => {
    const { field } = editor(T5());
    await fireEvent.input(field('edit-name'), { target: { value: '  ' } });
    expect(field<HTMLButtonElement>('edit-save').disabled).toBe(true);
  });

  it('Cancel and Escape leave without saving', async () => {
    const { field, oncancel } = editor(T5());
    await fireEvent.click(field('edit-cancel'));
    await fireEvent.keyDown(field('edit-name'), { key: 'Escape' });
    expect(oncancel).toHaveBeenCalledTimes(2);
    expect(fakes.sent).toEqual([]);
  });

  it('previews the description as written, and writes on', async () => {
    const { field, container } = editor(T5());
    await fireEvent.input(field('edit-description'), { target: { value: '# Heading\n\n**bold**' } });
    await fireEvent.click(field('edit-description-preview'));
    expect(container.querySelector('#edit-description')).toBeNull();
    expect(container.querySelector('#edit-description-shown')).not.toBeNull();
    await fireEvent.click(field('edit-description-write'));
    expect(field<HTMLTextAreaElement>('edit-description').value).toBe('# Heading\n\n**bold**');
  });

  it('has no type or priority for an inbox item', () => {
    const { container } = editor(T5(), 'inbox');
    expect(container.querySelector('#edit-type')).toBeNull();
    expect(container.querySelector('#edit-priority')).toBeNull();
    expect(container.querySelector('#edit-labels')).not.toBeNull();
  });
});

describe('the details’ Edit', () => {
  beforeEach(() => forgetTab(THE_BROWSER_PAGE));

  it('an edit left open when the page goes, as on a tab switched away from, should be open again with what was typed', async () => {
    const first = render(DetailPanel);
    dashboard.showDetail('T-005');
    await shown();
    await fireEvent.click(first.container.querySelector('#detail-edit')!);
    await fireEvent.input(first.container.querySelector('#edit-name')!, { target: { value: 'Typed, not saved' } });
    first.unmount();
    const again = render(DetailPanel);
    dashboard.showDetail('T-005');
    await shown();
    expect(again.container.querySelector<HTMLInputElement>('#edit-name')?.value).toBe('Typed, not saved');
  });

  it('an edit should still come back after its task was opened and closed again before its details loaded', async () => {
    const first = render(DetailPanel);
    dashboard.showDetail('T-005');
    await shown();
    await fireEvent.click(first.container.querySelector('#detail-edit')!);
    await fireEvent.input(first.container.querySelector('#edit-name')!, { target: { value: 'Typed, not saved' } });
    first.unmount();
    const release = holdDetails();
    const loading = render(DetailPanel);
    dashboard.showDetail('T-005', T5());
    await settled();
    expect(loading.container.querySelector('#detail-loading')).not.toBeNull();
    loading.unmount();
    release();
    const again = render(DetailPanel);
    dashboard.showDetail('T-005');
    await shown();
    expect(again.container.querySelector<HTMLInputElement>('#edit-name')?.value).toBe('Typed, not saved');
  });

  it('an edit that came back should save only what it changed, not undo what others changed meanwhile', async () => {
    const first = render(DetailPanel);
    dashboard.showDetail('T-005');
    await shown();
    await fireEvent.click(first.container.querySelector('#detail-edit')!);
    await fireEvent.input(first.container.querySelector('#edit-name')!, { target: { value: 'My name' } });
    first.unmount();
    const tasks = standard.tasks.map((t) =>
      t.id === 'T-005'
        ? { ...t, description: 'An agent’s', labels: ['ui', 'api'], files: ['src/a.ts'], dependencies: ['T-001'] }
        : t,
    );
    loadIntoDashboard({ ...standard, tasks } as TasksFile);
    dashboard.projectId = 'fixture';
    const again = render(DetailPanel);
    dashboard.showDetail('T-005');
    await shown();
    await fireEvent.click(again.container.querySelector('#edit-save')!);
    await settled();
    expect(fakes.sent).toEqual([['fixture', 'T-005', { name: 'My name' }]]);
  });

  it('an edit left by showing another task should be open again, with what was typed, once its task is shown', async () => {
    const { container } = render(DetailPanel);
    dashboard.showDetail('T-005');
    await shown();
    await fireEvent.click(container.querySelector('#detail-edit')!);
    await fireEvent.input(container.querySelector('#edit-name')!, { target: { value: 'Typed, not saved' } });
    dashboard.showDetail('T-001');
    await shown();
    expect(container.querySelector('#task-editor')).toBeNull();
    dashboard.showDetail('T-005');
    await shown();
    expect(container.querySelector<HTMLInputElement>('#edit-name')?.value).toBe('Typed, not saved');
  });

  it('opens the form in the sections’ place, and Cancel brings them back', async () => {
    const { container } = render(DetailPanel);
    dashboard.showDetail('T-005');
    await shown();
    expect(container.querySelector('#task-editor')).toBeNull();
    await fireEvent.click(container.querySelector('#detail-edit')!);
    expect(container.querySelector('#task-editor')).not.toBeNull();
    expect(container.querySelector('#detail-body')).toBeNull();
    expect(container.querySelector('#detail-edit')).toBeNull();
    await fireEvent.click(container.querySelector('#edit-cancel')!);
    expect(container.querySelector('#task-editor')).toBeNull();
    expect(container.querySelector('#detail-body')).not.toBeNull();
  });

  it('Edit puts the focus in the name; a task marked to open in Edit opens in it once, the focus in its description (ATM-1269)', async () => {
    const { container } = render(DetailPanel);
    dashboard.showDetail('T-005');
    await shown();
    await fireEvent.click(container.querySelector('#detail-edit')!);
    await waitFor(() => expect(document.activeElement).toBe(container.querySelector('#edit-name')));
    await fireEvent.click(container.querySelector('#edit-cancel')!);
    dashboard.editOnOpen = 'T-001';
    dashboard.showDetail('T-001');
    await shown();
    expect(container.querySelector('#task-editor')).not.toBeNull();
    await waitFor(() => expect(document.activeElement).toBe(container.querySelector('#edit-description')));
    expect(dashboard.editOnOpen).toBeNull();
    dashboard.showDetail('T-005');
    await shown();
    expect(container.querySelector('#task-editor')).toBeNull();
  });

  it('leaves the form when another task is shown', async () => {
    const { container } = render(DetailPanel);
    dashboard.showDetail('T-005');
    await shown();
    await fireEvent.click(container.querySelector('#detail-edit')!);
    dashboard.showDetail('T-001');
    await shown();
    expect(container.querySelector('#task-editor')).toBeNull();
  });
});
