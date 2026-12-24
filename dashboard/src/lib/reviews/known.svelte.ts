import type { Status } from '$generated/api';

const known = $state<Record<string, Status>>({});

const key = (project: string, reference: string) => `${project}\u0000${reference}`;

/** What the page knows of `reference`'s status in `project`, if anything */
export function knownStatus(project: string, reference: string): Status | null {
  return known[key(project, reference)] ?? null;
}

const titles = $state<Record<string, string>>({});

/** What the page knows of `reference` in `project`: its title and status, once listed or shown */
export function knownReview(project: string, reference: string): { title: string; status: Status } | null {
  const k = key(project, reference);
  const status = known[k];
  return status && k in titles ? { title: titles[k], status } : null;
}

/** The reviews of `project` just listed or shown, with their statuses and titles */
export function learnReviews(
  project: string,
  reviews: readonly { reference: string; status: Status; title?: string }[],
): void {
  for (const r of reviews) {
    const k = key(project, r.reference);
    if (known[k] !== r.status) known[k] = r.status;
    if (r.title !== undefined && titles[k] !== r.title) titles[k] = r.title;
  }
}

const unreadable = $state<Record<string, string>>({});

/** Why `reference` in `project` can't be read, if the page listed it so */
export function knownUnreadable(project: string, reference: string): string | null {
  return unreadable[key(project, reference)] ?? null;
}

/** The reviews of `project` the list just said can't be read: every other one of the project's is readable again */
export function learnUnreadable(project: string, reviews: readonly { reference: string; problem: string }[]): void {
  const prefix = key(project, '');
  const now: Record<string, string> = Object.fromEntries(reviews.map((r) => [key(project, r.reference), r.problem]));
  for (const k of Object.keys(unreadable)) if (k.startsWith(prefix) && !(k in now)) delete unreadable[k];
  for (const [k, problem] of Object.entries(now)) if (unreadable[k] !== problem) unreadable[k] = problem;
}
