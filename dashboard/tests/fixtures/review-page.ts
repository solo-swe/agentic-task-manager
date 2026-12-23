// The review page's fixture (ATM-1114): one review, CR-7, as atm serves its page, and the files its rounds' sides are
// read from. Typed with atm's own types (ATM-1199), so a field atm sends and the fixture lacks fails to compile here.

import type { ReviewPage, ShownChain, ShownComment, ViewFile } from '$generated/api';

/** `n` lines, `line N` each, except where `change` gives another text */
export const lines = (n: number, change: (i: number) => string | null = () => null) =>
  Array.from({ length: n }, (_, i) => change(i + 1) ?? `line ${i + 1}`).join('\n') + '\n';

/** What round 2 made of line `i` of src/app.rs: line 5 the total, every fourth line upper case, the rest as they were */
const changedTo = (i: number) => (i === 5 ? 'let total = 0;' : i % 4 === 0 ? `LINE ${i}` : null);

/** A Rust file whose diff is long enough to scroll: round 2 changed its line 5 and every fourth line (40, 60, 80…) */
export const APP_BEFORE = lines(120);
export const APP_AFTER = lines(120, changedTo);
const APP_PATCH = [
  'diff --git a/src/app.rs b/src/app.rs',
  '--- a/src/app.rs',
  '+++ b/src/app.rs',
  ...Array.from({ length: 120 }, (_, k) => k + 1).flatMap((i) => {
    const to = changedTo(i);
    return to ? [`@@ -${i} +${i} @@`, `-line ${i}`, `+${to}`] : [];
  }),
  '',
].join('\n');
export const NOTES = '# Notes\n\nWhy the total starts at zero.\n';
const NOTES_PATCH =
  'diff --git a/docs/notes.md b/docs/notes.md\nnew file mode 100644\n--- /dev/null\n+++ b/docs/notes.md\n' +
  '@@ -0,0 +1,3 @@\n+# Notes\n+\n+Why the total starts at zero.\n';

/** The time the review was made and last changed: an hour before the run, so it is among the recent ones */
export const MADE = new Date(Date.now() - 60 * 60_000).toISOString();

export const YOU = 'Ana';
export const AGENT = 'claude:a';

export function comment(id: string, body: string, author = YOU, resolved: boolean | null = false): ShownComment {
  return { id, author, at: MADE, body, resolved, replies: [], editable: false };
}

/** A chain on line `line` of `path`, made on round `round` and placed there */
export function chainOn(id: string, path: string, line: number, round: number, comments: ShownComment[]): ShownChain {
  return {
    id,
    anchor: { round, path, side: 'new', lines: [line, line], quote: `line ${line}` },
    comments,
    placed: [line, line],
    drifted: null,
    in_view: true,
  };
}

export const APP: ViewFile = {
  path: 'src/app.rs',
  old_path: 'src/app.rs',
  status: 'modified',
  binary: false,
  submodule: null,
  patch: APP_PATCH,
  before: 'base',
  after: 'r2',
};

export const NOTES_FILE: ViewFile = {
  path: 'docs/notes.md',
  old_path: 'docs/notes.md',
  status: 'added',
  binary: false,
  submodule: null,
  patch: NOTES_PATCH,
  before: null,
  after: 'r2',
};

/** CR-7, waiting on Ana: two rounds of the agent's commits, two files, Ana's question on line 5 */
export function reviewFixture(): ReviewPage {
  return {
    review: {
      id: 'r7',
      reference: 'CR-7',
      number: 7,
      title: 'The total starts at zero',
      status: 'waiting',
      tasks: ['T-001'],
      author: AGENT,
      reviewers: [YOU],
      created: MADE,
      updated: MADE,
    },
    summary: 'Starts the total at zero, and says why.',
    branch: 'dev/1',
    rounds: [1, 2].map((number) => ({
      number,
      kind: { kind: 'range', base: number === 1 ? 'base' : 'r1', head: `r${number}` },
      files: [],
      by: AGENT,
      at: MADE,
    })),
    chains: [chainOn('t1', 'src/app.rs', 5, 2, [comment('c1', 'Why zero?')])],
    drafts: [],
    view: { round: 2, against: null, files: [APP, NOTES_FILE], now: false },
    needs_you: true,
    you: YOU,
    listener: null,
    delivery: 'here',
    can: {
      approve: { ok: true },
      request_changes: { ok: true },
      comment: { ok: true },
      round: { ok: false, why: 'only CR-7’s author adds its rounds' },
      close: { ok: true },
      reopen: { ok: false, why: 'CR-7 is waiting: it can’t be reopened' },
      skip: { ok: false, why: 'T-001 isn’t in review' },
    },
  };
}

/** The files the fixture's sides are read from: revision, path, text and how it is shown */
export const SIDES: { revision: string; path: string; text: string; code?: string }[] = [
  { revision: 'base', path: 'src/app.rs', text: APP_BEFORE, code: 'rust' },
  { revision: 'r2', path: 'src/app.rs', text: APP_AFTER, code: 'rust' },
  { revision: 'r2', path: 'docs/notes.md', text: NOTES },
];
