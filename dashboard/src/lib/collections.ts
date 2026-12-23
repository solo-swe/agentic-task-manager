// A project's task store holds collections (ADR-019, docs/inbox-as-tasks-design.md §2): its tasks and its inbox's
// items, each read through the same task routes and shown by the same views. What applies to one is its policy's, as
// atm serves it with its tasks (`features`): a view asks it, never "is this the inbox".
import type { ViewId } from './tabs';

/** A collection, by the name a route's `?collection=` takes */
export type Collection = 'tasks' | 'inbox';

/** What a collection's policy turns on, as atm names it */
export type Feature = 'claims' | 'sprints' | 'reviews' | 'types_and_priorities';

/** Every feature: the tasks', and what an answer from an atm that names none has */
export const EVERY_FEATURE: readonly Feature[] = ['claims', 'sprints', 'reviews', 'types_and_priorities'];

const FEATURES: ReadonlySet<string> = new Set(EVERY_FEATURE);

/** The collection an answer names; the tasks for one that names none, or another */
export function collectionOf(value: unknown): Collection {
  return value === 'inbox' ? 'inbox' : 'tasks';
}

/** The features an answer names, those atm knows; every one for an answer that names none (an older atm) */
export function featuresOf(value: unknown): Feature[] {
  if (!Array.isArray(value)) return [...EVERY_FEATURE];
  return value.filter((f): f is Feature => typeof f === 'string' && FEATURES.has(f));
}

/** The collection a project's tab shows: the Inbox its inbox's items, every other tab the tasks */
export function collectionOfTab(tab: ViewId): Collection {
  return tab === 'inbox' ? 'inbox' : 'tasks';
}
