// CR-520 c15: a review folder an older atm wrote is unreadable until `atm db migrate` converts it, once, into ADR-018's
// format; who checked a comment's box is read from the commit that checked it.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { describe, test } from 'node:test';
import { git, removeDir } from '../helpers.mjs';
import { AGENT, HAKAN, atm, commitFile, ok, project } from './fixtures.mjs';

const FOLDER = 'CR-1-abcd';

/** The folder an older atm left for a review of the range `base..head`: its header, its round, a checked comment. */
function olderFolder(root, base, head) {
  const folder = path.join(root, '.agentic-task-manager/reviews', FOLDER);
  fs.mkdirSync(path.join(folder, 'rounds'), { recursive: true });
  fs.writeFileSync(
    path.join(folder, 'review.md'),
    [
      '+++',
      'id = "0193a1b2-0000-7000-8000-00000000abcd"',
      'number = 1',
      'title = "Two in capitals"',
      'status = "open"',
      'tasks = ["T-1"]',
      'author = "claude:0f56a916"',
      'reviewers = ["Hakan Serce"]',
      `baseline = "${base}"`,
      'created = 2026-12-01T10:00:00Z',
      'updated = 2026-12-01T10:30:00Z',
      '+++',
      'What to check',
      '',
    ].join('\n'),
  );
  fs.writeFileSync(
    path.join(folder, 'rounds/1.json'),
    JSON.stringify({
      number: 1,
      kind: { kind: 'range', base, head },
      files: [],
      by: 'claude:0f56a916',
      at: '2026-12-01T10:00:00Z',
    }),
  );
  fs.writeFileSync(
    path.join(folder, 'comments.md'),
    '## a.txt:2 · round 1 · t1\n> TWO\n\n- [x] **Hakan Serce** · 2026-12-01T10:10:00Z · c1\n  Lower case.\n',
  );
  return folder;
}

describe('an older atm’s reviews (CR-520 c15)', () => {
  test('unreadable until atm db migrate converts them, once; who checked a box is its commit’s author', () => {
    const root = project();
    try {
      commitFile(root, 'a.txt', 'one\nTWO\nthree\n', 'the change');
      const base = git(['rev-parse', 'HEAD~1'], root);
      const head = git(['rev-parse', 'HEAD'], root);
      const folder = olderFolder(root, base, head);
      git(['add', '-A'], root);
      git(['commit', '-q', '-m', 'the review, as an older atm left it'], root);

      // Not read as it is: the command says how to read it
      const before = atm(['review', 'show', 'CR-1', '--json'], root, HAKAN);
      assert.equal(before.code, 1, before.stdout);
      assert.match(before.stderr, /written by an older atm: run `atm db migrate`/);

      const migrated = ok(['db', 'migrate', '--json'], root, AGENT).json();
      assert.deepEqual(migrated.reviews, { converted: [FOLDER], refused: [] });
      const review = fs.readFileSync(path.join(folder, 'review.md'), 'utf8');
      assert.match(review, /^format = 2$/m);
      assert.match(review, /^covers = \["T-1"\]$/m);
      // The round keeps its commit, its diff derived from it
      assert.equal(JSON.parse(fs.readFileSync(path.join(folder, 'rounds/1.json'), 'utf8')).commit, head);
      assert.ok(!fs.existsSync(path.join(folder, 'rounds/1.diff')));

      // Read as it was: its title, tasks, round and comment, resolved by the commit that checked the box
      const shown = ok(['review', 'show', 'CR-1', '--json'], root, HAKAN).json();
      assert.equal(shown.header.title, 'Two in capitals');
      assert.deepEqual(shown.header.tasks, ['T-1']);
      assert.equal(shown.rounds.length, 1);
      assert.deepEqual(
        shown.rounds[0].files.map((f) => f.path),
        ['a.txt'],
      );
      assert.equal(shown.chains[0].comments[0].body, 'Lower case.');
      assert.equal(shown.chains[0].comments[0].resolved, true);
      assert.match(fs.readFileSync(path.join(folder, 'comments.md'), 'utf8'), /"resolved":\{"by":"atm test"/);

      // Again: nothing left to convert
      assert.deepEqual(ok(['db', 'migrate', '--json'], root, AGENT).json().reviews, {
        converted: [],
        refused: [],
      });
    } finally {
      removeDir(root);
    }
  });

  test('a folder that can’t be converted is left as it was, named, and migrate exits 1', () => {
    const root = project();
    try {
      commitFile(root, 'a.txt', 'one\nTWO\nthree\n', 'the change');
      const base = git(['rev-parse', 'HEAD~1'], root);
      const folder = olderFolder(root, base, git(['rev-parse', 'HEAD'], root));
      // A stored change whose diff is gone: nothing to convert it from
      fs.writeFileSync(
        path.join(folder, 'rounds/1.json'),
        JSON.stringify({
          number: 1,
          kind: { kind: 'working', base },
          files: [],
          by: 'claude:0f56a916',
          at: '2026-12-01T10:00:00Z',
        }),
      );
      const before = fs.readFileSync(path.join(folder, 'review.md'), 'utf8');
      const r = atm(['db', 'migrate'], root, AGENT);
      assert.equal(r.code, 1, r.stderr);
      assert.match(r.stdout, new RegExp(`left review ${FOLDER} as it was: .*diff`));
      assert.equal(fs.readFileSync(path.join(folder, 'review.md'), 'utf8'), before);
    } finally {
      removeDir(root);
    }
  });
});
