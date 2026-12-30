import { describe, expect, it } from 'vitest';
import { DEFAULT_CHOICE } from '../../src/lib/needs-you-choice';
import { needsYouQueue, nextInQueue, onStop, type QueueProject } from '../../src/lib/needs-you-queue';
import { summary } from './summary.helpers';

const review = (n: number) => ({
  id: `r${n}`,
  reference: `CR-${n}`,
  title: `Review ${n}`,
  why: 'decision',
});
const task = (key: string, reason: 'review' | 'blocked' | 'together') => ({
  id: key,
  key,
  name: `Task ${key}`,
  reason,
});

const project = (
  id: string,
  reviews: ReturnType<typeof review>[],
  tasks: ReturnType<typeof task>[],
  inbox = 0,
): QueueProject => ({
  id,
  summary: {
    ...summary(),
    needs_you_reviews: reviews,
    needs_you_tasks: tasks,
    inbox: { open: inbox, questions: 0 },
  } as unknown as QueueProject['summary'],
});

const walk = (queue: ReturnType<typeof needsYouQueue>) => queue.map((q) => [q.kind, q.project, q.label, q.address]);

describe('what queue mode walks (ATM-1417)', () => {
  it('nothing waiting, or no project, or a project without its summary yet: an empty queue', () => {
    expect(needsYouQueue('default', [], DEFAULT_CHOICE)).toEqual([]);
    expect(needsYouQueue('default', [project('a', [], [])], DEFAULT_CHOICE)).toEqual([]);
    expect(needsYouQueue('default', [{ id: 'a', summary: null }], DEFAULT_CHOICE)).toEqual([]);
  });

  it('one project: its code reviews, then its tasks, then its inbox while items are open, each at its page', () => {
    const queue = needsYouQueue(
      'default',
      [project('a', [review(4)], [task('A-1', 'blocked'), task('A-2', 'review')], 2)],
      DEFAULT_CHOICE,
    );
    expect(walk(queue)).toEqual([
      ['review', 'a', 'CR-4 Review 4', '/projects/a/reviews/CR-4'],
      ['task', 'a', 'A-1 Task A-1', '/projects/a/tasks/A-1'],
      ['task', 'a', 'A-2 Task A-2', '/projects/a/tasks/A-2'],
      ['inbox', 'a', '2 in the inbox', '/projects/a/inbox'],
    ]);
  });

  it('several projects, in the workspace’s order, in its own workspace’s addresses', () => {
    const queue = needsYouQueue(
      'home',
      [project('b', [], [task('B-1', 'together')]), project('a', [review(1)], [], 1)],
      DEFAULT_CHOICE,
    );
    expect(queue.map((q) => q.address)).toEqual([
      '/w/home/projects/b/tasks/B-1',
      '/w/home/projects/a/reviews/CR-1',
      '/w/home/projects/a/inbox',
    ]);
  });

  it('only the kinds the Needs you choice counts', () => {
    const p = project('a', [review(1)], [task('A-1', 'review'), task('A-2', 'blocked'), task('A-3', 'together')]);
    const kinds = (choice: Partial<typeof DEFAULT_CHOICE>) =>
      needsYouQueue('default', [p], { ...DEFAULT_CHOICE, ...choice }).map((q) => q.label.split(' ')[0]);
    expect(kinds({ code_reviews: false })).toEqual(['A-1', 'A-2', 'A-3']);
    expect(kinds({ review: false, together: false })).toEqual(['CR-1', 'A-2']);
    expect(kinds({ blocked: false })).toEqual(['CR-1', 'A-1', 'A-3']);
  });

  it('by the badges’ rule: what is out of the active sprint, a review of no task among it, left out by default', () => {
    const later = { ...task('A-2', 'together'), in_active_sprint: false };
    const p = project('a', [{ ...review(1), in_active_sprint: false } as never], [task('A-1', 'blocked'), later]);
    expect(needsYouQueue('default', [p], DEFAULT_CHOICE).map((q) => q.label.split(' ')[0])).toEqual(['A-1']);
    expect(
      needsYouQueue('default', [p], { ...DEFAULT_CHOICE, active_sprint_only: false }).map((q) => q.label.split(' ')[0]),
    ).toEqual(['CR-1', 'A-1', 'A-2']);
  });

  it('a task with neither key nor ID has no page: left out', () => {
    const p = project('a', [], [{ id: null, key: null, name: 'Nameless', reason: 'blocked' } as never]);
    expect(needsYouQueue('default', [p], DEFAULT_CHOICE)).toEqual([]);
  });

  it('the next stop: the first not done or skipped; none past the last', () => {
    const queue = needsYouQueue('default', [project('a', [review(1)], [task('A-1', 'blocked')], 1)], DEFAULT_CHOICE);
    expect(nextInQueue(queue, [])?.address).toBe('/projects/a/reviews/CR-1');
    expect(nextInQueue(queue, ['/projects/a/reviews/CR-1'])?.address).toBe('/projects/a/tasks/A-1');
    expect(nextInQueue(queue, ['/projects/a/tasks/A-1'])?.address).toBe('/projects/a/reviews/CR-1');
    expect(
      nextInQueue(
        queue,
        queue.map((q) => q.address),
      ),
    ).toBeNull();
    expect(nextInQueue([], [])).toBeNull();
  });

  it.each([
    ['its page', '/projects/a/reviews/CR-1', true],
    ['its page with a query', '/projects/a/reviews/CR-1?file=src/a.rs', true],
    ['a part of it', '/projects/a/reviews/CR-1/files', true],
    ['the page before it', '/projects/a/kanban', false],
    ['another review', '/projects/a/reviews/CR-10', false],
    ['the list it is in', '/projects/a/reviews', false],
  ])('a stop shown: %s is on it, %s', (_, address, on) => {
    expect(onStop(address, '/projects/a/reviews/CR-1')).toBe(on);
  });
});
