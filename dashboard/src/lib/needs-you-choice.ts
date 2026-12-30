import type { ProjectSummary, ReviewForYou, TaskForYou, UserNeedReason } from '$generated/api';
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

/** Every kind, of the active sprint (found trying the zoom shell, ATM-1411): what is counted until the user chooses
 * otherwise, as work planned for later doesn't wait on them now */
export const DEFAULT_CHOICE: NeedsYouChoice = {
  review: true,
  code_reviews: true,
  blocked: true,
  together: true,
  active_sprint_only: true,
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
  const part = (key: keyof NeedsYouChoice) => (typeof value[key] === 'boolean' ? value[key] : DEFAULT_CHOICE[key]);
  return {
    review: part('review'),
    code_reviews: part('code_reviews'),
    blocked: part('blocked'),
    together: part('together'),
    active_sprint_only: part('active_sprint_only'),
  };
}

const CHOSEN: Record<UserNeedReason, keyof NeedsYouChoice> = {
  review: 'review',
  blocked: 'blocked',
  together: 'together',
};

/** What waits on the user in a project, of the kinds `choice` counts and in its scope: its code reviews and its tasks
 * (an older server marks none as out of the active sprint, so all count) */
export interface ChosenNeeds {
  reviews: ReviewForYou[];
  tasks: TaskForYou[];
}

/** The one rule the badges, the title's count and queue mode count by: what `summary` says waits on the user, of the
 * kinds `choice` counts, in its scope; nothing of a list an older server doesn't send */
export function chosenNeeds(
  summary: Partial<Pick<ProjectSummary, 'needs_you_reviews' | 'needs_you_tasks'>> | null | undefined,
  choice: NeedsYouChoice,
): ChosenNeeds {
  const inScope = (item: { in_active_sprint?: boolean }) =>
    !choice.active_sprint_only || item.in_active_sprint !== false;
  return {
    reviews: choice.code_reviews ? (summary?.needs_you_reviews ?? []).filter(inScope) : [],
    tasks: (summary?.needs_you_tasks ?? []).filter((t) => choice[CHOSEN[t.reason]] && inScope(t)),
  };
}

/** How many things wait on the user in project `p` (`chosenNeeds`); none for a missing project or one without a
 * summary */
export function chosenCount(p: ProjectEntry, choice: NeedsYouChoice): number {
  if (p.missing) return 0;
  const { reviews, tasks } = chosenNeeds(p.summary, choice);
  return reviews.length + tasks.length;
}

const WHY: Record<UserNeedReason, string> = {
  review: 'to review',
  blocked: 'a question for you',
  together: 'to do with you',
};

/** What a project's count is made of, a line each, as its badge's tooltip lists them: `CR-7 Title`, `ATM-3 Name: a
 * question for you` */
export function chosenLines(p: ProjectEntry, choice: NeedsYouChoice): string[] {
  if (p.missing) return [];
  const { reviews, tasks } = chosenNeeds(p.summary, choice);
  return [
    ...reviews.map((r) => `${r.reference} ${r.title}`),
    ...tasks.map((t) => `${t.key ?? t.id ?? ''} ${t.name}: ${WHY[t.reason]}`.trim()),
  ];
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
