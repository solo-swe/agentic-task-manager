// ATM-1086: a clone of this repository (its tasks and archive, its inbox and its hundreds of reviews, as committed)
// converted to sidedb and back, nothing lost: every task's fields, every review's files byte for byte. A minute or
// more on a debug build, past the CLI suite's limits, so it runs on its own, as CI's Linux CLI job runs it after the
// suite (the cases of every platform are db-convert.test.mjs's, in the suite):
//
//   cargo build && node --test --test-timeout=600000 tests/scripts/convert-repository.mjs   (cargo make convert-repository)
//
// Its reviews name the repository's commits, so it needs the history: a shallow checkout skips it.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { after, before, test } from 'node:test';
import { isDeepStrictEqual } from 'node:util';
import { REPO, git, removeDir, runAtm, tempDir } from './helpers.mjs';

const skip =
  git(['rev-parse', '--is-shallow-repository'], REPO) === 'true' && 'a shallow checkout: its reviews’ commits';
const AGENT = { ATM_AGENT: 'claude:convert2' };
let root;
let migrated;
let tasks;
let reviews;

function atm(args) {
  const r = runAtm(args, root, AGENT);
  assert.equal(r.code, 0, `atm ${args.join(' ')}: ${r.stderr}${r.stdout.slice(-2000)}`);
  return r.stdout;
}

/** Every task and inbox item, the archives' too, its fields as it holds them (not its worker's heartbeat), by ID */
function allTasks() {
  const all = new Map();
  for (const collection of ['tasks', 'inbox']) {
    for (const archived of [[], ['--archived']]) {
      for (const { task } of JSON.parse(
        atm(['task', 'list', '--collection', collection, '--derived', '--json', ...archived]),
      )) {
        delete task.heartbeat;
        all.set(task.id, task);
      }
    }
  }
  return all;
}

function allReviews() {
  return new Map(JSON.parse(atm(['review', 'list', '--json'])).map(({ review }) => [review.id, review]));
}

/** The tasks that differ from those read first, by ID: none */
function differing(now) {
  return [...tasks.keys()].filter((id) => !isDeepStrictEqual(tasks.get(id), now.get(id))).slice(0, 5);
}

before(() => {
  if (skip) return;
  const dir = tempDir('atm-convert-');
  root = path.join(dir, 'clone');
  git(['clone', '-q', '--no-local', REPO, root], dir);
  // A review's commits may be on another branch this checkout has only as its remote's
  git(['fetch', '-q', REPO, '+refs/remotes/*:refs/remotes/source/*'], root);
  git(['config', 'user.email', 'test@example.com'], root);
  git(['config', 'user.name', 'atm test'], root);
  git(['config', 'commit.gpgsign', 'false'], root);
  // Its reviews as this atm writes them
  atm(['db', 'migrate']);
  git(['add', '-A'], root);
  git(['commit', '-q', '-m', 'migrated'], root);
  migrated = git(['rev-parse', 'HEAD'], root);
});

after(() => {
  if (root) removeDir(path.dirname(root));
});

test('the copy holds tasks, an archive, inbox items and reviews, all readable', { skip }, () => {
  tasks = allTasks();
  reviews = allReviews();
  assert.ok(tasks.size > 1000, `${tasks.size} tasks`);
  assert.ok([...tasks.values()].some((t) => t.collection === 'inbox'));
  assert.ok(reviews.size > 100, `${reviews.size} reviews`);
  assert.deepEqual(JSON.parse(atm(['review', 'list', '--json'])).length, reviews.size);
});

test('on sidedb it holds every task and review, and no store file is left', { skip }, () => {
  const out = atm(['db', 'convert', '--to', 'sidedb']);
  assert.match(out, new RegExp(`^Moved to sidedb: .* ${reviews.size} review\\(s\\)`, 'm'));
  assert.equal(fs.existsSync(path.join(root, '.agentic-task-manager/reviews')), false);
  const now = allTasks();
  assert.equal(now.size, tasks.size);
  assert.deepEqual(differing(now), []);
  assert.deepEqual(allReviews(), reviews);
});

test('back on the task files, every task is as it was and every review file byte for byte', { skip }, () => {
  atm(['db', 'convert', '--to', 'json-git']);
  const now = allTasks();
  assert.equal(now.size, tasks.size);
  assert.deepEqual(differing(now), []);
  assert.deepEqual(allReviews(), reviews);
  assert.equal(git(['diff', '--stat', migrated, 'HEAD', '--', '.agentic-task-manager/reviews'], root), '');
  assert.equal(git(['status', '--porcelain'], root), '');
});
