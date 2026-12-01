// What became of an inbox item (ATM-798, inbox IN-16): the Inbox page's filters, an injected item placed by what its
// tasks are now (`task_states`, as atm answers them, ATM-773). An item's filter is one of:
// - `created`: not processed yet (atm's open items);
// - `tasks`: tasks created, none in a sprint yet;
// - `planned`: at least one in a sprint, none started;
// - `progress`: at least one started (at work, in review, blocked, or done), not all closed;
// - `closed`: all done or skipped;
// - `discarded`.
// A task atm can't find says nothing of the work, so it is left out; an item none of whose tasks are found is where
// it was when injected, tasks created. A task of another project has no sprint (atm reads none from there), so it is
// planned only by being started.
import type { InboxItem, TaskState } from './api/inbox';

export type InboxFilter = 'created' | 'tasks' | 'planned' | 'progress' | 'closed' | 'discarded' | 'all';

/** The filters in the page's order, with their labels */
export const INBOX_FILTERS: readonly { filter: InboxFilter; label: string }[] = [
  { filter: 'created', label: 'Not processed' },
  { filter: 'tasks', label: 'Tasks created' },
  { filter: 'planned', label: 'Planned' },
  { filter: 'progress', label: 'In progress' },
  { filter: 'closed', label: 'Closed' },
  { filter: 'discarded', label: 'Discarded' },
  { filter: 'all', label: 'All' },
];

export const isInboxFilter = (value: string): value is InboxFilter => INBOX_FILTERS.some((f) => f.filter === value);

/** Kinds of a task whose work has started */
const STARTED = new Set(['active', 'review', 'blocked', 'done']);
/** Kinds of a task that is over */
const CLOSED = new Set(['done', 'skipped']);

/** Where an injected item's tasks are, from their states */
export function outcomeOf(states: readonly TaskState[]): 'tasks' | 'planned' | 'progress' | 'closed' {
  const found = states.filter((s) => s.found);
  if (!found.length) return 'tasks';
  if (found.every((s) => CLOSED.has(s.kind ?? ''))) return 'closed';
  if (found.some((s) => STARTED.has(s.kind ?? ''))) return 'progress';
  return found.some((s) => !!s.sprint) ? 'planned' : 'tasks';
}

/** The filter an item is under (never `all`) */
export function filterOf(item: InboxItem): Exclude<InboxFilter, 'all'> {
  if (item.state === 'injected') return outcomeOf(item.task_states ?? []);
  return item.state === 'discarded' ? 'discarded' : 'created';
}

/** The items under `filter`, in their order */
export function itemsUnder(items: readonly InboxItem[], filter: InboxFilter): InboxItem[] {
  return filter === 'all' ? [...items] : items.filter((i) => filterOf(i) === filter);
}

/** How many items each filter has */
export function filterCounts(items: readonly InboxItem[]): Record<InboxFilter, number> {
  const counts = Object.fromEntries(INBOX_FILTERS.map((f) => [f.filter, 0])) as Record<InboxFilter, number>;
  for (const item of items) counts[filterOf(item)] += 1;
  counts.all = items.length;
  return counts;
}
