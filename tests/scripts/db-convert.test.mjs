// ATM-1086: `atm db convert` moves a project's tasks, inbox and reviews from the task files to sidedb and back, nothing
// lost: every task (the archive's too) with every field it holds, the inbox, every review with its comments, drafts and
// replies. A clone's task file left from before the move refuses every command until convert carries it over, merged
// field by field by their clocks (ADR-022). Reviews it can't read are refused, never left behind.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { git, makeProject, removeDir, runAtm } from './helpers.mjs';

const AGENT = { ATM_AGENT: 'claude:convert1' };
const HAKAN = {};

function atm(root, args, env = AGENT) {
  const r = runAtm(args, root, env);
  assert.equal(r.code, 0, `atm ${args.join(' ')}: ${r.stderr}`);
  return r.stdout;
}

/** Every task and inbox item, the archives' too, as each holds it (its derived values left out, and its worker's
 * heartbeat: presence, which sidedb keeps on the task as its worker writes), by ID */
function allTasks(root) {
  const all = new Map();
  for (const collection of ['tasks', 'inbox']) {
    for (const archived of [[], ['--archived']]) {
      const listed = JSON.parse(
        atm(root, ['task', 'list', '--collection', collection, '--derived', '--json', ...archived]),
      );
      for (const { task } of listed) {
        delete task.heartbeat;
        all.set(task.id, task);
      }
    }
  }
  return all;
}

/** Every review's header and its comments, by reference */
function allReviews(root) {
  const reviews = new Map();
  for (const { review } of JSON.parse(atm(root, ['review', 'list', '--json']))) {
    reviews.set(review.reference, {
      review,
      comments: JSON.parse(atm(root, ['review', 'comments', review.reference, '--json'])),
    });
  }
  return reviews;
}

function project() {
  const root = makeProject({
    files: {
      'meta.json': { project: 'Convert', key: 'CON', review: 'none' },
      'tasks.json': [
        { id: 'new-1', name: 'Parse the config', type: 'feature', labels: ['core'], description: 'Read *all* of it.' },
        { id: 'new-2', name: 'Validate the config', type: 'test', dependencies: ['new-1'] },
        { id: 'new-3', name: 'Document the config', type: 'docs', priority: 'P3' },
      ],
      'a.txt': 'one\ntwo\n',
    },
    git: true,
  });
  atm(root, ['db', 'init', '--meta-file', 'meta.json']);
  atm(root, ['task', 'add', '--json-file', 'tasks.json']);
  fs.rmSync(path.join(root, 'meta.json'));
  fs.rmSync(path.join(root, 'tasks.json'));
  git(['add', '-A'], root);
  git(['commit', '-q', '-m', 'setup'], root);
  atm(root, ['task', 'state', 'CON-3', 'in_progress']);
  atm(root, ['task', 'state', 'CON-3', 'done', '--note', 'Documented']);
  atm(root, ['db', 'archive', '--keep-days', '0']);
  atm(root, ['inbox', 'add', 'Config reload without a restart'], HAKAN);
  // A review with a comment, its reply and a draft
  fs.writeFileSync(path.join(root, 'a.txt'), 'one\nTWO\n');
  git(['commit', '-q', '-am', 'capitals'], root);
  atm(root, ['task', 'state', 'CON-1', 'in_progress']);
  atm(root, ['review', 'create', '--title', 'Capitals', '--task', 'CON-1', '--range', 'HEAD~1..HEAD']);
  atm(root, ['review', 'comment', 'CR-1', '--file', 'a.txt', '--lines', '2', '--body', 'Why upper case?'], HAKAN);
  atm(root, ['review', 'reply', 'CR-1', 'c1', '--body', 'For emphasis.']);
  atm(root, ['review', 'draft', 'add', 'CR-1', '--file', 'a.txt', '--lines', '1', '--body', 'And one?'], HAKAN);
  git(['add', '-A'], root);
  git(['commit', '-q', '-m', 'work'], root);
  return root;
}

test('a project goes to sidedb and back with nothing lost, the archive working again', () => {
  const root = project();
  try {
    const tasks = allTasks(root);
    const reviews = allReviews(root);
    assert.equal(tasks.size, 4);
    assert.ok(reviews.get('CR-1').comments.length > 0);

    const moving = runAtm(['db', 'convert', '--to', 'sidedb'], root, AGENT);
    assert.equal(moving.code, 0, moving.stderr);
    const to = moving.stdout;
    assert.equal(
      moving.stderr,
      [
        'Moving tasks: 0 of 3',
        'Moving tasks: 3 of 3',
        'Moving inbox items: 0 of 1',
        'Moving inbox items: 1 of 1',
        'Moving reviews: 0 of 1',
        'Moving reviews: 1 of 1',
        '',
      ].join('\n'),
      'its progress, a plain line each outside a terminal',
    );
    assert.match(to, /^Moved to sidedb: 3 task\(s\), 1 inbox item\(s\), 1 review\(s\)/m);
    assert.match(to, /^Committed [0-9a-f]{12}\.$/m);
    for (const gone of ['tasks.json', 'tasks-archive.json', 'inbox.json', 'reviews']) {
      assert.equal(fs.existsSync(path.join(root, '.agentic-task-manager', gone)), false, gone);
    }
    assert.match(fs.readFileSync(path.join(root, '.agentic-task-manager/config'), 'utf8'), /^store = sidedb$/m);
    assert.equal(git(['status', '--porcelain', '--', '.agentic-task-manager'], root), '', 'all committed');
    assert.deepEqual(allTasks(root), tasks);
    assert.deepEqual(allReviews(root), reviews);
    // On it already: nothing to do
    const again = runAtm(['db', 'convert', '--to', 'sidedb'], root, AGENT);
    assert.notEqual(again.code, 0);
    assert.match(again.stderr, /on sidedb already/);

    const movingBack = runAtm(['db', 'convert', '--to', 'json-git'], root, AGENT);
    assert.equal(movingBack.code, 0, movingBack.stderr);
    const back = movingBack.stdout;
    assert.match(movingBack.stderr, /^Moving tasks: 3 of 3$/m);
    assert.match(movingBack.stderr, /^Moving reviews: 1 of 1$/m);
    assert.match(back, /^Moved to json-git: 3 task\(s\), 1 inbox item\(s\), 1 review\(s\)/m);
    assert.match(back, /none archived: atm db archive/);
    assert.equal(git(['status', '--porcelain', '--', '.agentic-task-manager'], root), '', 'all committed');
    assert.deepEqual(allTasks(root), tasks);
    assert.deepEqual(allReviews(root), reviews);
  } finally {
    removeDir(root);
  }
});

test('a task file left from before the move refuses commands until convert merges it in', () => {
  const root = project();
  try {
    atm(root, ['db', 'convert', '--to', 'sidedb']);
    atm(root, ['task', 'edit', 'CON-1', '--name', 'Parse the whole config']);
    // A clone that hadn't pulled the move changed CON-2 in its task file, its name's clock later; CON-1 on sidedb is newer
    const file = path.join(root, '.agentic-task-manager/tasks.json');
    const old = JSON.parse(git(['show', 'HEAD~1:.agentic-task-manager/tasks.json'], root));
    const two = old.tasks.find((t) => t.name === 'Validate the config');
    two.name = 'Validate the config strictly';
    two.updated_at = '2099-01-01T00:00:00Z';
    two.clocks = { ...two.clocks, name: `4070908800000.0@${two.clocks.name.split('@')[1]}` };
    old.tasks.find((t) => t.name === 'Parse the config').name = 'An older name';
    fs.writeFileSync(file, JSON.stringify(old, null, 2));
    const refused = runAtm(['task', 'list'], root, AGENT);
    assert.notEqual(refused.code, 0);
    assert.match(refused.stderr, /atm db convert --to sidedb/);

    const merged = atm(root, ['db', 'convert', '--to', 'sidedb']);
    assert.match(merged, /^Removed \.agentic-task-manager\/tasks\.json/m);
    assert.equal(fs.existsSync(file), false);
    const names = JSON.parse(atm(root, ['task', 'list', '--json'])).map((t) => t.name);
    assert.ok(names.includes('Validate the config strictly'), names.join(', '));
    assert.ok(names.includes('Parse the whole config'), 'the store’s newer CON-1 stays');
  } finally {
    removeDir(root);
  }
});

test('reviews it cannot read are refused, and nothing is moved', () => {
  const root = project();
  try {
    const folder = fs.readdirSync(path.join(root, '.agentic-task-manager/reviews')).find((f) => f.startsWith('CR-1'));
    fs.writeFileSync(path.join(root, '.agentic-task-manager/reviews', folder, 'review.md'), 'not a review\n');
    const refused = runAtm(['db', 'convert', '--to', 'sidedb'], root, AGENT);
    assert.notEqual(refused.code, 0);
    assert.match(refused.stderr, /1 review\(s\) can't be read, so they can't be carried \(CR-1/);
    assert.ok(fs.existsSync(path.join(root, '.agentic-task-manager/tasks.json')));
    assert.equal(fs.existsSync(path.join(root, '.agentic-task-manager/config')), false, 'no configuration written');
  } finally {
    removeDir(root);
  }
});
