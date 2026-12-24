import { fireEvent } from '@testing-library/svelte';
import { emptyFilters } from '../../src/lib/filters';
import { parseTasksFile } from '../../src/lib/load';
import { dashboard } from '../../src/lib/state.svelte';
import type { Release } from '../../src/lib/releases';
import type { SprintModel } from '../../src/lib/sprints';
import type { Task, TasksFile } from '../../src/lib/types';
import { DEFAULT_VOCABULARY, type Vocabulary } from '../../src/lib/vocab';
import { sprintModel, tallyOf, withKinds, withLinks } from './views';

/** What atm serves beside the tasks, as a test gives it */
export interface TaskFileExtras {
  sprints?: SprintModel;
  releases?: Release[];
}

/** The tasks the last `loadIntoDashboard` gave, as atm serves them: what a test hands a component, as the views get
 * them from atm's pages (ATM-1218: the page holds none itself) */
let loadedTasks: { tasks: Task[]; byId: ReadonlyMap<string, Task>; archived: Task[] } = {
  tasks: [],
  byId: new Map(),
  archived: [],
};

/** The fixture's tasks, as atm serves them */
export const fixtureTasks = (): Task[] => loadedTasks.tasks;

/** The fixture's archived tasks, as atm serves them */
export const fixtureArchive = (): Task[] => loadedTasks.archived;

/** The fixture's task `id`, as atm serves it; a test names one it has */
export function fixtureTask(id: string): Task {
  const task = loadedTasks.byId.get(id);
  if (!task) throw new Error(`no task ${id} in the fixture`);
  return task;
}

/**
 * Put the shared dashboard state into a freshly loaded state for a component test, as atm serves the project: its
 * vocabulary (`vocab`, the defaults unless given), each task's kind (ATM-718), and its sprints and releases (ATM-720:
 * `served`'s, else the fake's for the fixture's meta, views.ts), atm's tally of them; the tasks themselves are the
 * test's to give (`fixtureTasks`, `fixtureTask`). `archive` stands for the project's archive, counted in the tally.
 */
export function loadIntoDashboard(
  data: TasksFile,
  archive?: TasksFile,
  vocab: Vocabulary = DEFAULT_VOCABULARY,
  served: TaskFileExtras = {},
) {
  // atm's answers on each task (its kind, then the links and places it works out over the project, ATM-719)
  const withTheirKinds = { ...data, tasks: withLinks(withKinds(data.tasks ?? [], vocab), data.meta) };
  const { tasks, taskMap, projectName, meta, bytes } = parseTasksFile(withTheirKinds, JSON.stringify(data).length);
  const archived = withKinds(archive?.tasks ?? [], vocab);
  const releases = (meta as { releases?: { id: string }[] } | undefined)?.releases ?? [];
  const sprints = served.sprints ?? sprintModel(meta, [...tasks, ...archived], vocab);
  loadedTasks = { tasks, byId: taskMap, archived };
  Object.assign(dashboard, {
    projectName,
    meta,
    tasksBytes: bytes,
    vocab,
    sprints,
    // atm's tally of them (ATM-1221), which the header, the scope bar and the filters read
    tally: tallyOf(tasks, archived, vocab, sprints),
    releases:
      served.releases ??
      releases.map((r) => ({
        state: 'planned',
        sprints: [],
        total: 0,
        done: 0,
        in_pr: 0,
        merged: 0,
        ...r,
        notes: { groups: [], open: [] },
      })),
    loaded: true,
    detailId: null,
    detailOpen: false,
    includeArchived: false,
    // Keep component tests free of background reloads (the real default is on)
    autoRefresh: false,
  });
  Object.assign(dashboard.view, { filters: emptyFilters(), query: '' });
  dashboard.loader.loadError = null;
}

/** Let Bits UI's layers arm (T-431): a dialog or popup listens for Escape and outside clicks a moment after it opens */
export const settled = () => new Promise((resolve) => setTimeout(resolve, 20));

/** A click on `el` as a pointer makes it, which is how Bits UI tells a click outside a dialog or popup (it acts on
 * the pointerdown a few milliseconds later) */
export async function press(el: Element) {
  // Off the popup's box, which is jsdom's empty one at 0, 0: Bits UI checks that the click is truly outside it
  const at = { button: 0, clientX: 1, clientY: 1 };
  await fireEvent.pointerDown(el, at);
  await fireEvent.pointerUp(el, at);
  await fireEvent.click(el, at);
  await settled();
}
