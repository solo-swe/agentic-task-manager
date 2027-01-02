import type { ReviewPage, ShownChain, ViewFile } from '$generated/api';
import { countsOf, fingerprintOf } from '../fixtures/review-page';

const PATCH = '@@ -1,2 +1,2 @@\n one\n-two\n+TWO\n';

/** A file of a view as atm serves it: `more.patch` (else a small one, `null` for one not asked for yet) with its
 * counts and fingerprint */
export const file = (path: string, more: Partial<ViewFile> = {}): ViewFile => {
  const patch = more.patch === undefined ? PATCH : more.patch;
  return {
    path,
    old_path: path,
    status: 'modified',
    binary: false,
    submodule: null,
    before: 'base1',
    after: 'head2',
    ...countsOf(patch ?? ''),
    change: fingerprintOf(patch ?? ''),
    ...more,
    annotated_at: more.annotated_at === undefined ? 'head2' : more.annotated_at,
    patch,
  };
};

/** A chain of one comment by Ana, on line 2 of `path`, or on the review as a whole (`null`) */
export const chain = (id: string, path: string | null, resolved = false): ShownChain => ({
  id,
  anchor: { round: 1, path, side: 'new', lines: path ? [2, 2] : null, quote: null },
  comments: [
    {
      id: `c-${id}`,
      author: 'Ana',
      at: '2026-11-17T10:00:00Z',
      body: `Comment ${id}`,
      resolved,
      replies: [],
      editable: false,
    },
  ],
  placed: path ? [2, 2] : null,
  drifted: null,
  in_view: true,
});

const yes = { ok: true };
const no = (why: string) => ({ ok: false, why });
/** atm's answer (`can`) for a reviewer of a waiting review: every decision, and closing */
export const REVIEWER: ReviewPage['can'] = {
  approve: yes,
  request_changes: yes,
  comment: yes,
  round: no('rounds are its author’s'),
  close: yes,
  reopen: no('CR-7 is waiting: it can’t be reopened'),
  skip: no('CR-7 has no task in review to skip'),
};

export function pageData(more: Partial<ReviewPage> = {}): ReviewPage {
  return {
    version: null,
    review: {
      id: 'r1',
      reference: 'CR-7',
      number: 7,
      title: 'Trim the names',
      status: 'waiting',
      tasks: ['ATM-1'],
      author: 'claude:a',
      reviewers: ['Ana'],
      created: '2026-11-17T10:00:00Z',
      updated: '2026-11-17T10:00:00Z',
    },
    summary: 'What changed, **in short**.',
    branch: 'dev/1',
    rounds: [1, 2, 3].map((number) => ({
      number,
      kind: { kind: 'files' },
      files: [{ path: 'src/a.rs', status: 'modified', binary: false }],
      by: 'claude:a',
      at: `2026-11-1${number}`,
    })),
    chains: [],
    drafts: [],
    view: { round: 3, against: null, files: [file('src/a.rs')], now: false },
    needs_you: true,
    you: 'Ana',
    listener: null,
    delivery: 'here',
    can: REVIEWER,
    ...more,
  };
}
