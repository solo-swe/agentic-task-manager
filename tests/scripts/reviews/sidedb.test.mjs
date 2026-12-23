// Reviews on sidedb (ATM-1084, ADR-017 §1): a project whose config says `reviews = sidedb` keeps its reviews in the
// clone's sidedb repository, a database of their own, made by the first review. The same commands as on review
// folders, run as users run them: a task through a review, a draft, a live review; nothing in the working tree but the
// writers' lock; and `atm doctor` naming a sync interval atm can't use.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { describe, test } from 'node:test';
import { makeProject, removeDir } from '../helpers.mjs';
import { AGENT, HAKAN, atm, commitFile, ok, task } from './fixtures.mjs';

/**
 * A project in git with its reviews on sidedb: T-1 and T-2 in progress, reviewed before they are done, T-2 linked to a
 * review another clone opened (`elsewhere`, CR-9), `a.txt`.
 */
function project(config = 'vcs = git\nreviews = sidedb\n') {
  return makeProject({
    commit: true,
    files: {
      '.agentic-task-manager/config': config,
      '.agentic-task-manager/tasks.json': {
        meta: { project: 'Reviews', review: 'blocker' },
        tasks: [
          { id: 'T-1', name: 'One', type: 'feature', status: 'in_progress' },
          {
            id: 'T-2',
            name: 'Two',
            type: 'feature',
            status: 'in_progress',
            code_reviews: [{ id: 'elsewhere', ref: 'CR-9' }],
          },
        ],
      },
      'a.txt': 'one\ntwo\nthree\n',
    },
  });
}

/** What the task folder's `reviews/` holds, besides the writers' lock: nothing on sidedb. */
function reviewFiles(root) {
  const dir = path.join(root, '.agentic-task-manager/reviews');
  return fs.existsSync(dir) ? fs.readdirSync(dir).filter((f) => f !== '.lock') : [];
}

describe('reviews on sidedb', () => {
  test('a task through a review: commented, sent back, a round, approved; no review folder written', () => {
    const root = project();
    try {
      assert.equal(ok(['review', 'list'], root, HAKAN).stdout, 'No reviews.\n', 'none before the first');
      commitFile(root, 'a.txt', 'one\nTWO\nthree\n', 'the change');
      const opened = ok(
        ['review', 'create', '--title', 'Two in capitals', '--task', 'T-1', '--range', 'HEAD~1..HEAD', '--json'],
        root,
        AGENT,
      ).json();
      assert.equal(opened.reference, 'CR-1');
      assert.equal(task(root, 'T-1').status, 'in_review');
      assert.equal(task(root, 'T-1').code_reviews[0].ref, 'CR-1');

      ok(
        ['review', 'comment', 'CR-1', '--file', 'a.txt', '--lines', '2', '--quote', 'TWO', '--body', 'Lower case.'],
        root,
        HAKAN,
      );
      ok(['review', 'submit', 'CR-1', '--request-changes'], root, HAKAN);
      assert.equal(task(root, 'T-1').review_state, 'changes_requested');

      ok(['review', 'reply', 'CR-1', 'c1', '--body', 'Done in round 2.'], root, AGENT);
      ok(['task', 'state', 'T-1', 'in_progress'], root, AGENT);
      commitFile(root, 'a.txt', 'one\ntwo, again\nthree\n', 'the fix');
      assert.equal(ok(['review', 'round', 'CR-1', '--range', 'HEAD~2..HEAD', '--json'], root, AGENT).json().round, 2);
      const between = ok(['review', 'show', 'CR-1', '--round', '2', '--against', '1'], root, HAKAN).stdout;
      assert.match(between, /-TWO\n\+two, again/);

      ok(['review', 'resolve', 'CR-1', 'c1'], root, HAKAN);
      ok(['review', 'submit', 'CR-1', '--approve'], root, HAKAN);
      assert.equal(task(root, 'T-1').review_state, 'approved');
      ok(['task', 'state', 'T-1', 'done'], root, AGENT);

      const comments = ok(['review', 'comments', 'CR-1'], root, HAKAN).stdout;
      assert.match(
        comments,
        /^## a\.txt:2 · round 1 · t1\n> TWO\n\n- \[x\] \*\*Hakan Serce\*\* · .* · c1\n  Lower case\./,
      );
      assert.match(comments, /\n  - \*\*claude:0f56a916\*\* · .* · c2\n    Done in round 2\./);
      const listed = ok(['review', 'list', '--json'], root, HAKAN).json();
      assert.deepEqual(
        listed.map((r) => [r.review.reference, r.review.status]),
        [['CR-1', 'approved']],
      );
      // The task's view says where its review stands, read from the reviews' database; T-2 names one another clone
      // opened, not synced here yet
      const statuses = Object.fromEntries(
        ok(['task', 'list', '--derived'], root, HAKAN)
          .json()
          .map((v) => [v.task.id, v.derived.review_statuses ?? null]),
      );
      assert.deepEqual(statuses, { 'T-1': { [opened.id]: 'approved' }, 'T-2': { elsewhere: 'not_synced' } });
      assert.deepEqual(reviewFiles(root), [], 'nothing in the working tree');
    } finally {
      removeDir(root);
    }
  });

  test('a draft is its author’s until sent, and a live review is commented on and closed', () => {
    const root = project();
    try {
      fs.writeFileSync(path.join(root, 'a.txt'), 'changed\n');
      ok(['review', 'create', '--title', 'Drafted', '--task', 'T-1', '--uncommitted'], root, AGENT);
      ok(['review', 'draft', 'add', 'CR-1', '--file', 'a.txt', '--lines', '1', '--body', 'Why?'], root, HAKAN);
      assert.equal(ok(['review', 'comments', 'CR-1', '--json'], root, HAKAN).json().length, 0, 'unsent');
      assert.equal(ok(['review', 'draft', 'list', 'CR-1'], root, { ATM_AGENT: 'Ana' }).stdout, 'CR-1: no drafts\n');
      ok(['review', 'submit', 'CR-1', '--comment'], root, HAKAN);
      assert.equal(ok(['review', 'comments', 'CR-1', '--json'], root, HAKAN).json()[0].comments[0].body, 'Why?');

      ok(['review', 'live'], root, HAKAN);
      ok(['review', 'comment', 'CR-2', '--file', 'a.txt', '--lines', '1', '--body', 'One?'], root, HAKAN);
      ok(['review', 'close', 'CR-2', '--reason', 'Seen.'], root, HAKAN);
      assert.equal(ok(['review', 'show', 'CR-2', '--json'], root, HAKAN).json().header.status, 'closed');
      assert.deepEqual(reviewFiles(root), []);
    } finally {
      removeDir(root);
    }
  });

  test('a reviews sync interval atm can’t use is named by atm doctor, and the reviews work as without', () => {
    const root = project(
      'vcs = git\nreviews = sidedb\nreviews.database = code-reviews\nreviews.sync_interval = soon\n',
    );
    try {
      const doctor = atm(['doctor'], root, HAKAN);
      assert.match(doctor.stdout + doctor.stderr, /reviews\.sync_interval: "soon" isn't a whole number of seconds/);
      ok(['review', 'create', '--title', 'Still', '--task', 'T-2', '--uncommitted'], root, AGENT);
      assert.equal(ok(['review', 'list', '--json'], root, HAKAN).json().length, 1);
    } finally {
      removeDir(root);
    }
  });
});
