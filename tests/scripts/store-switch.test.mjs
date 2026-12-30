// ATM-1434: no data lost however clones convert, sync and switch stores (ATM-IN-85, ATM-IN-86). Two clones of one
// remote, driven as users run atm: conversions in either clone, online or offline, back and forth, and a store switch
// arriving after a pull or seen upstream before one. Each scenario ends with every clone holding every change made.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { git, makeProject, removeDir, runAtm, tempDir } from './helpers.mjs';

const AGENT = { ATM_AGENT: 'claude:switch1' };
const PERSON = {};

function atm(root, args, env = AGENT) {
  const r = runAtm(args, root, env);
  assert.equal(r.code, 0, `atm ${args.join(' ')} in ${path.basename(root)}: ${r.stderr}`);
  return r.stdout;
}

const tasks = (root) => JSON.parse(atm(root, ['task', 'list', '--json']));
const statusOf = (root, name) => tasks(root).find((t) => t.name === name)?.status ?? 'missing';
const reviewOf = (root, reference) =>
  JSON.parse(atm(root, ['review', 'list', '--json'])).find(({ review }) => review.reference === reference)?.review
    .status ?? 'missing';
const commitAll = (root, message) => {
  git(['add', '-A'], root);
  git(['commit', '-q', '-m', message], root);
};
const offline = (root, dir) => git(['remote', 'set-url', 'origin', path.join(dir, 'gone.git')], root);
const online = (root, remote) => git(['remote', 'set-url', 'origin', remote], root);

/** A project on the task files with two tasks and a review waiting, pushed to a remote, and a second clone of it */
function twoClones() {
  const remote = tempDir('atm-switch-remote-');
  const dir = tempDir('atm-switch-');
  git(['init', '-q', '--bare', '-b', 'main', remote], remote);
  const a = makeProject({
    files: { 'meta.json': { project: 'Switch', key: 'SWI', review: 'none' }, 'a.txt': 'one\n' },
    git: true,
  });
  git(['remote', 'add', 'origin', remote], a);
  atm(a, ['db', 'init', '--meta-file', 'meta.json']);
  fs.rmSync(path.join(a, 'meta.json'));
  atm(a, ['task', 'add', '--name', 'Alpha', '--type', 'feature']);
  atm(a, ['task', 'add', '--name', 'Beta', '--type', 'feature']);
  commitAll(a, 'setup');
  fs.writeFileSync(path.join(a, 'a.txt'), 'one\ntwo\n');
  commitAll(a, 'a change');
  atm(a, ['review', 'create', '--title', 'A change', '--range', 'HEAD~1..HEAD']);
  commitAll(a, 'its review');
  git(['push', '-q', 'origin', 'main'], a);
  const b = path.join(dir, 'b');
  git(['clone', '-q', remote, b], dir);
  git(['config', 'user.email', 'b@example.com'], b);
  git(['config', 'user.name', 'atm b'], b);
  const done = () => [a, dir, remote].forEach(removeDir);
  return { remote, dir, a, b, done };
}

/** Clone A's changes CompMD lost: Alpha done, Gamma added, the review closed */
function changeInA(a) {
  atm(a, ['task', 'state', 'SWI-1', 'in_progress']);
  atm(a, ['task', 'state', 'SWI-1', 'done', '--note', 'Finished in A']);
  atm(a, ['task', 'add', '--name', 'Gamma', '--type', 'feature']);
  atm(a, ['review', 'close', 'CR-1', '--reason', 'Not needed'], PERSON);
}

function assertAsChangedInA(root) {
  const where = path.basename(root);
  assert.equal(statusOf(root, 'Alpha'), 'done', `Alpha in ${where}`);
  assert.equal(statusOf(root, 'Gamma'), 'todo', `Gamma in ${where}`);
  assert.equal(reviewOf(root, 'CR-1'), 'closed', `CR-1 in ${where}`);
}

test(
  'CompMD’s sequence: a second clone converting from its older files loses nothing of the first’s',
  {
    todo: 'ATM-1437: B’s conversion replaces the store’s newer tasks and reviews',
  },
  () => {
    const { a, b, done } = twoClones();
    try {
      changeInA(a);
      atm(a, ['db', 'convert', '--to', 'sidedb']);
      atm(b, ['db', 'convert', '--to', 'sidedb']);
      atm(a, ['sync']);
      atm(b, ['sync']);
      atm(a, ['sync']);
      assertAsChangedInA(a);
      assertAsChangedInA(b);
    } finally {
      done();
    }
  },
);

test(
  'the second clone converting offline, syncing later, loses nothing either',
  {
    todo: 'ATM-1437, ATM-1438: B’s offline store holds its own copies of the tasks, and the sync refuses the two',
  },
  () => {
    const { remote, dir, a, b, done } = twoClones();
    try {
      changeInA(a);
      atm(a, ['db', 'convert', '--to', 'sidedb']);
      offline(b, dir);
      atm(b, ['db', 'convert', '--to', 'sidedb']);
      online(b, remote);
      atm(b, ['sync']);
      atm(a, ['sync']);
      atm(b, ['sync']);
      assertAsChangedInA(a);
      assertAsChangedInA(b);
    } finally {
      done();
    }
  },
);

test(
  'back and forth: a change made on sidedb survives the other clone converting back to the task files',
  {
    todo: 'ATM-1439: B doesn’t follow the switch back, its change left in the store it left',
  },
  () => {
    const { a, b, done } = twoClones();
    try {
      atm(a, ['db', 'convert', '--to', 'sidedb']);
      git(['push', '-q', 'origin', 'main'], a);
      git(['pull', '-q', '--no-rebase'], b);
      atm(b, ['sync']);
      atm(b, ['task', 'state', 'SWI-2', 'in_progress']);
      atm(b, ['sync']);
      atm(a, ['db', 'convert', '--to', 'json-git']);
      git(['push', '-q', 'origin', 'main'], a);
      git(['pull', '-q', '--no-rebase'], b);
      assert.equal(statusOf(b, 'Beta'), 'in_progress', 'B’s change, after following the switch back');
      if (git(['status', '--porcelain'], b)) commitAll(b, 'followed');
      git(['push', '-q', 'origin', 'main'], b);
      git(['pull', '-q', '--no-rebase'], a);
      assert.equal(statusOf(a, 'Beta'), 'in_progress', 'B’s change, in A');

      atm(a, ['db', 'convert', '--to', 'sidedb']);
      git(['push', '-q', 'origin', 'main'], a);
      git(['pull', '-q', '--no-rebase'], b);
      atm(b, ['sync']);
      assert.equal(statusOf(b, 'Beta'), 'in_progress', 'after the third conversion');
    } finally {
      done();
    }
  },
);

test('a switch arriving with a pull is followed by itself, the other clone’s later changes coming with the sync', () => {
  const { a, b, done } = twoClones();
  try {
    atm(a, ['db', 'convert', '--to', 'sidedb']);
    git(['push', '-q', 'origin', 'main'], a);
    atm(a, ['task', 'add', '--name', 'Delta', '--type', 'feature']);
    atm(a, ['sync']);
    git(['pull', '-q', '--no-rebase'], b);
    atm(b, ['sync']);
    assert.equal(statusOf(b, 'Delta'), 'todo');
    atm(b, ['task', 'state', 'SWI-2', 'in_progress']);
    atm(b, ['sync']);
    atm(a, ['sync']);
    assert.equal(statusOf(a, 'Beta'), 'in_progress');
  } finally {
    done();
  }
});

test(
  'a switch seen upstream before a pull is followed by atm sync, the clone’s own change carried and the pull clean',
  {
    todo: 'ATM-1439: atm sync doesn’t see the switch upstream, and the pull stops on the changed task file',
  },
  () => {
    const { a, b, done } = twoClones();
    try {
      atm(a, ['db', 'convert', '--to', 'sidedb']);
      git(['push', '-q', 'origin', 'main'], a);
      atm(b, ['task', 'state', 'SWI-2', 'in_progress']);
      atm(b, ['sync']);
      assert.equal(statusOf(b, 'Beta'), 'in_progress');
      git(['pull', '-q', '--no-rebase'], b);
      assert.equal(git(['status', '--porcelain'], b), '', 'the pull went in cleanly');
      atm(b, ['sync']);
      atm(a, ['sync']);
      assert.equal(statusOf(a, 'Beta'), 'in_progress', 'B’s change, in A');
      assert.equal(statusOf(b, 'Alpha'), 'todo');
    } finally {
      done();
    }
  },
);

test(
  'a switch to a store this atm doesn’t have: the clone stays on its own, says what it needs, loses nothing',
  {
    todo: 'ATM-1440: nothing says the project moved to a store this atm lacks',
  },
  () => {
    const { a, b, done } = twoClones();
    try {
      const config = path.join(a, '.agentic-task-manager', 'config');
      const before = fs.existsSync(config) ? fs.readFileSync(config, 'utf8') : '';
      fs.writeFileSync(config, `${before.replace(/^store = .*\n/m, '')}store = laterdb\n`);
      commitAll(a, 'the project moves to a store from a later atm');
      git(['push', '-q', 'origin', 'main'], a);
      atm(b, ['task', 'state', 'SWI-2', 'in_progress']);
      const synced = runAtm(['sync'], b, AGENT);
      assert.match(synced.stdout + synced.stderr, /laterdb/);
      assert.match(synced.stdout + synced.stderr, /update atm/i);
      assert.equal(statusOf(b, 'Beta'), 'in_progress', 'still working on its own store');
      assert.match(atm(b, ['project', 'status']), /laterdb/);
    } finally {
      done();
    }
  },
);

test('reviews sync after a conversion: a review closed in one clone is closed in the other', () => {
  const { a, b, done } = twoClones();
  try {
    atm(a, ['db', 'convert', '--to', 'sidedb']);
    git(['push', '-q', 'origin', 'main'], a);
    git(['pull', '-q', '--no-rebase'], b);
    atm(b, ['sync']);
    assert.equal(reviewOf(b, 'CR-1'), 'waiting');
    atm(a, ['review', 'close', 'CR-1', '--reason', 'Not needed'], PERSON);
    atm(a, ['sync']);
    atm(b, ['sync']);
    assert.equal(reviewOf(b, 'CR-1'), 'closed');
  } finally {
    done();
  }
});
