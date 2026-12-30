import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { describe, test } from 'node:test';
import { git, makeProject, removeDir, runAtm, tempDir } from './helpers.mjs';

const AGENT = { ATM_AGENT: 'claude:switch1' };
const PERSON = {};

function atm(root, args, env = AGENT) {
  const r = runAtm(args, root, env);
  assert.equal(r.code, 0, `atm ${args.join(' ')} in ${path.basename(root)}: ${r.stderr}`);
  return r.stdout;
}

const tasksIn = (clone) => JSON.parse(atm(clone, ['task', 'list', '--json']));
const statusOfTaskNamed = (clone, name) => tasksIn(clone).find((t) => t.name === name)?.status ?? 'missing';
const statusOfReview = (clone, reference) =>
  JSON.parse(atm(clone, ['review', 'list', '--json'])).find(({ review }) => review.reference === reference)?.review
    .status ?? 'missing';
const commitEverything = (clone, message) => {
  git(['add', '-A'], clone);
  git(['commit', '-q', '-m', message], clone);
};
const takeOffline = (clone, dir) => git(['remote', 'set-url', 'origin', path.join(dir, 'gone.git')], clone);
const bringOnline = (clone, remote) => git(['remote', 'set-url', 'origin', remote], clone);
const pull = (clone) => git(['pull', '-q', '--no-rebase'], clone);
const push = (clone) => git(['push', '-q', 'origin', 'main'], clone);

function aPushedProjectOnTaskFilesWithTasksAlphaBetaAndReviewCr1AndASecondClone() {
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
  commitEverything(a, 'setup');
  fs.writeFileSync(path.join(a, 'a.txt'), 'one\ntwo\n');
  commitEverything(a, 'a change');
  atm(a, ['review', 'create', '--title', 'A change', '--range', 'HEAD~1..HEAD']);
  commitEverything(a, 'its review');
  push(a);
  const b = path.join(dir, 'b');
  git(['clone', '-q', remote, b], dir);
  git(['config', 'user.email', 'b@example.com'], b);
  git(['config', 'user.name', 'atm b'], b);
  const cleanUp = () => [a, dir, remote].forEach(removeDir);
  return { remote, dir, a, b, cleanUp };
}

function finishAlphaAddGammaAndCloseCr1In(clone) {
  atm(clone, ['task', 'state', 'SWI-1', 'in_progress']);
  atm(clone, ['task', 'state', 'SWI-1', 'done', '--note', 'Finished in A']);
  atm(clone, ['task', 'add', '--name', 'Gamma', '--type', 'feature']);
  atm(clone, ['review', 'close', 'CR-1', '--reason', 'Not needed'], PERSON);
}

function assertAlphaDoneGammaThereAndCr1ClosedIn(clone) {
  const where = path.basename(clone);
  assert.equal(statusOfTaskNamed(clone, 'Alpha'), 'done', `Alpha in ${where}`);
  assert.equal(statusOfTaskNamed(clone, 'Gamma'), 'todo', `Gamma in ${where}`);
  assert.equal(statusOfReview(clone, 'CR-1'), 'closed', `CR-1 in ${where}`);
}

describe('given clone A finished Alpha, added Gamma, closed CR-1 and converted to sidedb without pushing its commit', () => {
  test(
    'when clone B converts from its older task files and both sync, then both hold every change A made',
    { todo: 'ATM-1437: B’s conversion replaces the store’s newer tasks and reviews' },
    () => {
      const { a, b, cleanUp } = aPushedProjectOnTaskFilesWithTasksAlphaBetaAndReviewCr1AndASecondClone();
      try {
        finishAlphaAddGammaAndCloseCr1In(a);
        atm(a, ['db', 'convert', '--to', 'sidedb']);
        atm(b, ['db', 'convert', '--to', 'sidedb']);
        atm(a, ['sync']);
        atm(b, ['sync']);
        atm(a, ['sync']);
        assertAlphaDoneGammaThereAndCr1ClosedIn(a);
        assertAlphaDoneGammaThereAndCr1ClosedIn(b);
      } finally {
        cleanUp();
      }
    },
  );

  test(
    'when clone B converts offline and syncs once back online, then both hold every change A made',
    { todo: 'ATM-1437, ATM-1438: B’s offline store holds its own copies of the tasks, and the sync refuses the two' },
    () => {
      const { remote, dir, a, b, cleanUp } = aPushedProjectOnTaskFilesWithTasksAlphaBetaAndReviewCr1AndASecondClone();
      try {
        finishAlphaAddGammaAndCloseCr1In(a);
        atm(a, ['db', 'convert', '--to', 'sidedb']);
        takeOffline(b, dir);
        atm(b, ['db', 'convert', '--to', 'sidedb']);
        bringOnline(b, remote);
        atm(b, ['sync']);
        atm(a, ['sync']);
        atm(b, ['sync']);
        assertAlphaDoneGammaThereAndCr1ClosedIn(a);
        assertAlphaDoneGammaThereAndCr1ClosedIn(b);
      } finally {
        cleanUp();
      }
    },
  );
});

describe('given clone A converted to sidedb and pushed, and clone B pulled and started Beta there', () => {
  test(
    'when A converts back to the task files and then to sidedb again, then Beta stays in progress in both clones',
    { todo: 'ATM-1439: B doesn’t follow the switch back, its change left in the store it left' },
    () => {
      const { a, b, cleanUp } = aPushedProjectOnTaskFilesWithTasksAlphaBetaAndReviewCr1AndASecondClone();
      try {
        atm(a, ['db', 'convert', '--to', 'sidedb']);
        push(a);
        pull(b);
        atm(b, ['sync']);
        atm(b, ['task', 'state', 'SWI-2', 'in_progress']);
        atm(b, ['sync']);
        atm(a, ['db', 'convert', '--to', 'json-git']);
        push(a);
        pull(b);
        assert.equal(statusOfTaskNamed(b, 'Beta'), 'in_progress', 'in B, back on the task files');
        if (git(['status', '--porcelain'], b)) commitEverything(b, 'followed');
        push(b);
        pull(a);
        assert.equal(statusOfTaskNamed(a, 'Beta'), 'in_progress', 'in A, back on the task files');
        atm(a, ['db', 'convert', '--to', 'sidedb']);
        push(a);
        pull(b);
        atm(b, ['sync']);
        assert.equal(statusOfTaskNamed(b, 'Beta'), 'in_progress', 'in B, on sidedb again');
      } finally {
        cleanUp();
      }
    },
  );
});

describe('given clone A converted to sidedb, pushed, and added Delta', () => {
  test('when clone B pulls and syncs with no conversion of its own, then B has Delta and A gets B’s change to Beta', () => {
    const { a, b, cleanUp } = aPushedProjectOnTaskFilesWithTasksAlphaBetaAndReviewCr1AndASecondClone();
    try {
      atm(a, ['db', 'convert', '--to', 'sidedb']);
      push(a);
      atm(a, ['task', 'add', '--name', 'Delta', '--type', 'feature']);
      atm(a, ['sync']);
      pull(b);
      atm(b, ['sync']);
      assert.equal(statusOfTaskNamed(b, 'Delta'), 'todo');
      atm(b, ['task', 'state', 'SWI-2', 'in_progress']);
      atm(b, ['sync']);
      atm(a, ['sync']);
      assert.equal(statusOfTaskNamed(a, 'Beta'), 'in_progress');
    } finally {
      cleanUp();
    }
  });
});

describe('given clone A converted to sidedb and pushed, and clone B started Beta in its task files without pulling', () => {
  test(
    'when B runs atm sync, then B follows the switch with Beta carried, its pull goes in cleanly, and A gets Beta',
    { todo: 'ATM-1439: atm sync doesn’t see the switch upstream, and the pull stops on the changed task file' },
    () => {
      const { a, b, cleanUp } = aPushedProjectOnTaskFilesWithTasksAlphaBetaAndReviewCr1AndASecondClone();
      try {
        atm(a, ['db', 'convert', '--to', 'sidedb']);
        push(a);
        atm(b, ['task', 'state', 'SWI-2', 'in_progress']);
        atm(b, ['sync']);
        assert.equal(statusOfTaskNamed(b, 'Beta'), 'in_progress');
        pull(b);
        assert.equal(git(['status', '--porcelain'], b), '', 'the pull went in cleanly');
        atm(b, ['sync']);
        atm(a, ['sync']);
        assert.equal(statusOfTaskNamed(a, 'Beta'), 'in_progress', 'in A');
        assert.equal(statusOfTaskNamed(b, 'Alpha'), 'todo');
      } finally {
        cleanUp();
      }
    },
  );
});

describe('given clone A pushed a switch to laterdb, a store this atm doesn’t have', () => {
  test(
    'when clone B starts Beta and syncs, then B stays on its task files, says to update atm, and keeps Beta',
    { todo: 'ATM-1440: nothing says the project moved to a store this atm lacks' },
    () => {
      const { a, b, cleanUp } = aPushedProjectOnTaskFilesWithTasksAlphaBetaAndReviewCr1AndASecondClone();
      try {
        const config = path.join(a, '.agentic-task-manager', 'config');
        const before = fs.existsSync(config) ? fs.readFileSync(config, 'utf8') : '';
        fs.writeFileSync(config, `${before.replace(/^store = .*\n/m, '')}store = laterdb\n`);
        commitEverything(a, 'the project moves to a store from a later atm');
        push(a);
        atm(b, ['task', 'state', 'SWI-2', 'in_progress']);
        const synced = runAtm(['sync'], b, AGENT);
        assert.match(synced.stdout + synced.stderr, /laterdb/);
        assert.match(synced.stdout + synced.stderr, /update atm/i);
        assert.equal(statusOfTaskNamed(b, 'Beta'), 'in_progress');
        assert.match(atm(b, ['project', 'status']), /laterdb/);
      } finally {
        cleanUp();
      }
    },
  );
});

describe('given clone A converted to sidedb and pushed, and clone B pulled and synced with CR-1 waiting', () => {
  test('when A closes CR-1 and both sync, then CR-1 is closed in B', () => {
    const { a, b, cleanUp } = aPushedProjectOnTaskFilesWithTasksAlphaBetaAndReviewCr1AndASecondClone();
    try {
      atm(a, ['db', 'convert', '--to', 'sidedb']);
      push(a);
      pull(b);
      atm(b, ['sync']);
      assert.equal(statusOfReview(b, 'CR-1'), 'waiting');
      atm(a, ['review', 'close', 'CR-1', '--reason', 'Not needed'], PERSON);
      atm(a, ['sync']);
      atm(b, ['sync']);
      assert.equal(statusOfReview(b, 'CR-1'), 'closed');
    } finally {
      cleanUp();
    }
  });
});
