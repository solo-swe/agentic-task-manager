import type { ProjectSummary, UserNeedReason } from '$generated/api';
import { placeAddress } from './address';
import type { NeedsYouChoice } from './needs-you-choice';

/** A project of the workspace, as the queue reads it: its ID and what its summary says waits for you */
export interface QueueProject {
  id: string;
  summary: Pick<ProjectSummary, 'needs_you_reviews' | 'needs_you_tasks' | 'inbox'> | null;
}

/** One stop of queue mode: what it is, in which project, what it says, and the page it opens */
export interface QueueItem {
  kind: 'review' | 'task' | 'inbox';
  project: string;
  label: string;
  address: string;
}

const CHOSEN: Record<UserNeedReason, keyof NeedsYouChoice> = {
  review: 'review',
  blocked: 'blocked',
  together: 'together',
};

function projectItems(workspace: string, p: QueueProject, choice: NeedsYouChoice): QueueItem[] {
  const s = p.summary;
  if (!s) return [];
  const item = (kind: QueueItem['kind'], label: string, address: string): QueueItem => ({
    kind,
    project: p.id,
    label,
    address,
  });
  const reviews = choice.code_reviews
    ? s.needs_you_reviews.map((r) =>
        item(
          'review',
          `${r.reference} ${r.title}`,
          placeAddress({ level: 'item', workspace, project: p.id, item: { kind: 'review', id: r.reference } }),
        ),
      )
    : [];
  const tasks = s.needs_you_tasks.flatMap((t) => {
    const key = t.key ?? t.id;
    if (!key || !choice[CHOSEN[t.reason]]) return [];
    return [
      item(
        'task',
        `${key} ${t.name}`,
        placeAddress({ level: 'item', workspace, project: p.id, item: { kind: 'task', key } }),
      ),
    ];
  });
  const inbox =
    s.inbox.open > 0
      ? [
          item(
            'inbox',
            `${s.inbox.open} in the inbox`,
            placeAddress({ level: 'view', workspace, scope: { kind: 'project', id: p.id }, view: 'inbox' }),
          ),
        ]
      : [];
  return [...reviews, ...tasks, ...inbox];
}

/**
 * What queue mode walks (docs/zoom-shell-design.md §5, step 4; ATM-1417), from what atm's summaries say waits for you,
 * of the kinds the Needs you choice counts: the workspace's projects in their order, and in each its code reviews
 * waiting for you, then its tasks waiting on you, then its inbox while items are open. atm serves no time they began
 * waiting, so the order is theirs, not oldest first.
 */
export function needsYouQueue(
  workspace: string,
  projects: readonly QueueProject[],
  choice: NeedsYouChoice,
): QueueItem[] {
  return projects.flatMap((p) => projectItems(workspace, p, choice));
}

/** The stop after those `passed` (done or skipped, by their addresses); none at the end */
export function nextInQueue(queue: readonly QueueItem[], passed: readonly string[]): QueueItem | null {
  return queue.find((item) => !passed.includes(item.address)) ?? null;
}
