// What Settings ▸ General ▸ Notifications counts as needing the user, and where the count shows (ATM-1094): which
// kinds (tasks in review, code reviews, blocked tasks, work to do together), in which scope (every task's, or the
// active sprint's only), counted from atm's summaries (`needs_you_by_scope`). The app's icon counts the same in the
// app itself, from the choice the page sends it (`reportNeedsYou`).
import type { ProjectEntry } from './load';

/** The kinds counted and their scope, as the app's `needs_you` command takes them */
export interface NeedsYouChoice {
  review: boolean;
  code_reviews: boolean;
  blocked: boolean;
  together: boolean;
  /** The active sprint's only; a project without an active sprint counts every task */
  active_sprint_only: boolean;
}

/** Every kind, of every task: what is counted until the user chooses otherwise */
export const EVERY_KIND: NeedsYouChoice = {
  review: true,
  code_reviews: true,
  blocked: true,
  together: true,
  active_sprint_only: false,
};

/** The kinds Settings lists, in its order, with their labels */
export const NEEDS_YOU_KINDS: readonly { kind: keyof Omit<NeedsYouChoice, 'active_sprint_only'>; label: string }[] = [
  { kind: 'review', label: 'Tasks in review' },
  { kind: 'code_reviews', label: 'Code reviews needing your input' },
  { kind: 'blocked', label: 'Blocked tasks' },
  { kind: 'together', label: 'Tasks to be done with you' },
];

/** A kept choice: each part a boolean, or its default when missing or malformed */
export function knownChoice(kept: unknown): NeedsYouChoice {
  const value = kept && typeof kept === 'object' && !Array.isArray(kept) ? (kept as Record<string, unknown>) : {};
  const part = (key: keyof NeedsYouChoice) => (typeof value[key] === 'boolean' ? value[key] : EVERY_KIND[key]);
  return {
    review: part('review'),
    code_reviews: part('code_reviews'),
    blocked: part('blocked'),
    together: part('together'),
    active_sprint_only: part('active_sprint_only'),
  };
}

/** What needs the user in project `p`, of the kinds `choice` counts, in its scope. A server older than ATM-1094 has
 * one count of each kind, every task's: it is read for either scope. None for a project without a summary */
export function chosenCount(p: ProjectEntry, choice: NeedsYouChoice): number {
  const summary = p.summary;
  if (!summary || p.missing) return 0;
  const scoped = summary.needs_you_by_scope;
  const n = scoped ? (choice.active_sprint_only ? scoped.active_sprint : scoped.all) : summary.needs_you;
  return (
    (choice.review ? n.review : 0) +
    (choice.code_reviews ? (n.code_reviews ?? 0) : 0) +
    (choice.blocked ? n.blocked_on_user : 0) +
    (choice.together ? (n.together ?? 0) : 0)
  );
}

/** The workspace's total: every project's chosen count */
export function chosenTotal(projects: readonly ProjectEntry[], choice: NeedsYouChoice): number {
  return projects.reduce((n, p) => n + chosenCount(p, choice), 0);
}

/** A window's title with the count in front, as a browser's tab shows one: `(3) ATM - Tasks`; the title alone for
 * none */
export function countedTitle(title: string, count: number): string {
  return count > 0 ? `(${count}) ${title}` : title;
}
