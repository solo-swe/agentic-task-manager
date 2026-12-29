// `atm sync` (docs/git-ref-store-design.md §2.2): a project on sidedb synced with its remote now, its tasks and its
// reviews, without waiting on sidedb's schedule. Two clones of one remote: a task added in one, both synced, is in the
// other. A project on the task files has nothing of atm's to sync, and each store says why.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { git, makeProject, removeDir, runAtm, tempDir } from './helpers.mjs';

const AGENT = { ATM_AGENT: 'claude:sync1' };

function atm(root, args, env = AGENT) {
  const r = runAtm(args, root, env);
  assert.equal(r.code, 0, `atm ${args.join(' ')}: ${r.stderr}`);
  return r.stdout;
}

const names = (root) => JSON.parse(atm(root, ['task', 'list', '--json'])).map((t) => t.name);

test('a task added in one clone is in the other once both sync', () => {
  const remote = tempDir('atm-sync-remote-');
  const dir = tempDir('atm-sync-');
  git(['init', '-q', '--bare', '-b', 'main', remote], remote);
  const one = makeProject({
    files: {
      '.agentic-task-manager/config': 'store = sidedb\nvcs = git\nreviews = sidedb\n',
      'meta.json': { project: 'Sync', key: 'SYN', review: 'none' },
    },
    git: true,
  });
  try {
    git(['remote', 'add', 'origin', remote], one);
    atm(one, ['db', 'init', '--meta-file', 'meta.json']);
    atm(one, ['task', 'add', '--name', 'First', '--type', 'feature']);
    git(['add', '.agentic-task-manager'], one);
    git(['commit', '-q', '-m', 'setup'], one);
    git(['push', '-q', 'origin', 'main'], one);
    assert.equal(
      atm(one, ['sync']),
      'Tasks: synced with the remote.\nReviews: nothing to sync, the review store holds no reviews yet.\n',
    );
    assert.deepEqual(JSON.parse(atm(one, ['sync', '--json'])), {
      tasks: { outcome: 'synced' },
      reviews: { outcome: 'nothing_to_sync', why: 'the review store holds no reviews yet' },
    });

    const two = path.join(dir, 'two');
    git(['clone', '-q', remote, two], dir);
    git(['config', 'user.email', 'two@example.com'], two);
    git(['config', 'user.name', 'atm two'], two);
    assert.deepEqual(names(two), ['First']);

    atm(one, ['task', 'add', '--name', 'Second', '--type', 'feature']);
    atm(one, ['sync']);
    atm(two, ['sync']);
    assert.deepEqual(names(two).sort(), ['First', 'Second']);
    const refused = runAtm(['--no-sync', 'task', 'list'], two, AGENT);
    assert.equal(refused.code, 2, 'no --no-sync any more');
  } finally {
    removeDir(one);
    removeDir(dir);
    removeDir(remote);
  }
});

test(
  'a write stays in its clone until atm sync sends it',
  { todo: 'sidedb 0.8.0 pushes it when Repository::status drops the handles it opened (ATM-1402)' },
  () => {
    const remote = tempDir('atm-sync-remote-');
    const dir = tempDir('atm-sync-');
    git(['init', '-q', '--bare', '-b', 'main', remote], remote);
    const one = makeProject({
      files: {
        '.agentic-task-manager/config': 'store = sidedb\nvcs = git\nreviews = sidedb\n',
        'meta.json': { project: 'Sync', key: 'SYN', review: 'none' },
      },
      git: true,
    });
    try {
      git(['remote', 'add', 'origin', remote], one);
      atm(one, ['db', 'init', '--meta-file', 'meta.json']);
      atm(one, ['task', 'add', '--name', 'First', '--type', 'feature']);
      git(['add', '.agentic-task-manager'], one);
      git(['commit', '-q', '-m', 'setup'], one);
      git(['push', '-q', 'origin', 'main'], one);
      atm(one, ['sync']);
      const two = path.join(dir, 'two');
      git(['clone', '-q', remote, two], dir);
      git(['config', 'user.email', 'two@example.com'], two);
      git(['config', 'user.name', 'atm two'], two);
      atm(two, ['sync']);

      atm(one, ['task', 'add', '--name', 'Second', '--type', 'feature']);
      atm(one, ['task', 'list']);
      atm(two, ['sync']);
      assert.deepEqual(names(two), ['First']);
      atm(one, ['sync']);
      atm(two, ['sync']);
      assert.deepEqual(names(two).sort(), ['First', 'Second']);
    } finally {
      removeDir(one);
      removeDir(dir);
      removeDir(remote);
    }
  },
);

test('two clones that each started the store before either synced merge at their syncs', () => {
  const remote = tempDir('atm-sync-remote-');
  const dir = tempDir('atm-sync-');
  git(['init', '-q', '--bare', '-b', 'main', remote], remote);
  const one = makeProject({
    files: {
      '.agentic-task-manager/config': 'store = sidedb\nvcs = git\nreviews = sidedb\nstore.sync_interval = 86400\n',
      'meta.json': { project: 'Apart', key: 'APA', review: 'none' },
    },
    git: true,
  });
  try {
    git(['remote', 'add', 'origin', remote], one);
    git(['add', '.agentic-task-manager'], one);
    git(['commit', '-q', '-m', 'setup'], one);
    git(['push', '-q', 'origin', 'main'], one);
    const two = path.join(dir, 'two');
    git(['clone', '-q', remote, two], dir);
    git(['config', 'user.email', 'two@example.com'], two);
    git(['config', 'user.name', 'atm two'], two);
    const nowhere = path.join(dir, 'unreachable.git');
    for (const clone of [one, two]) git(['remote', 'set-url', 'origin', nowhere], clone);

    atm(one, ['db', 'init', '--meta-file', 'meta.json']);
    atm(one, ['task', 'add', '--name', 'From one', '--type', 'feature']);
    atm(two, ['db', 'init', '--meta-file', path.join(one, 'meta.json')]);
    atm(two, ['task', 'add', '--name', 'From two', '--type', 'feature']);
    assert.deepEqual(names(one), ['From one']);
    assert.deepEqual(names(two), ['From two']);

    for (const clone of [one, two]) git(['remote', 'set-url', 'origin', remote], clone);
    atm(one, ['sync']);
    atm(two, ['sync']);
    atm(one, ['sync']);
    const keys = (root) =>
      JSON.parse(atm(root, ['task', 'list', '--json']))
        .map((t) => `${t.key} ${t.name}`)
        .sort();
    assert.deepEqual(names(one).sort(), ['From one', 'From two']);
    assert.deepEqual(keys(one), keys(two));
    assert.equal(new Set(keys(one).map((k) => k.split(' ')[0])).size, 2);
  } finally {
    removeDir(one);
    removeDir(dir);
    removeDir(remote);
  }
});

test('a remote that refuses the data is told apart from being offline, with what to do', () => {
  const remote = tempDir('atm-sync-remote-');
  git(['init', '-q', '--bare', '-b', 'main', remote], remote);
  const hook = path.join(remote, 'hooks', 'pre-receive');
  fs.writeFileSync(
    hook,
    '#!/bin/sh\nwhile read old new ref; do case "$ref" in refs/heads/main|refs/tags/*) ;; *) echo "only main and tags" >&2; exit 1;; esac; done\n',
  );
  fs.chmodSync(hook, 0o755);
  const root = makeProject({
    files: {
      '.agentic-task-manager/config': 'store = sidedb\nvcs = git\nreviews = sidedb\n',
      'meta.json': { project: 'Refused', key: 'REF', review: 'none' },
    },
    git: true,
  });
  try {
    git(['remote', 'add', 'origin', remote], root);
    git(['add', '.agentic-task-manager'], root);
    git(['commit', '-q', '-m', 'setup'], root);
    git(['push', '-q', 'origin', 'main'], root);
    atm(root, ['db', 'init', '--meta-file', 'meta.json']);
    atm(root, ['task', 'add', '--name', 'Kept here', '--type', 'feature']);
    const sync = runAtm(['sync'], root, AGENT);
    assert.notEqual(sync.code, 0);
    assert.match(sync.stderr, /the remote refuses to hold atm's data/);
    assert.match(sync.stderr, /atm db convert --to json-git/);
    assert.match(sync.stderr, /\[remote rejected\]/);
    assert.deepEqual(names(root), ['Kept here']);
  } finally {
    removeDir(root);
    removeDir(remote);
  }
});

test('a remote that cannot be reached is told as offline, the changes kept', () => {
  const dir = tempDir('atm-sync-');
  const root = makeProject({
    files: {
      '.agentic-task-manager/config': 'store = sidedb\nvcs = git\nreviews = sidedb\nstore.sync_interval = 86400\n',
      'meta.json': { project: 'Offline', key: 'OFF', review: 'none' },
    },
    git: true,
  });
  try {
    git(['remote', 'add', 'origin', path.join(dir, 'gone.git')], root);
    atm(root, ['db', 'init', '--meta-file', 'meta.json']);
    atm(root, ['task', 'add', '--name', 'Kept here', '--type', 'feature']);
    const sync = runAtm(['sync'], root, AGENT);
    assert.notEqual(sync.code, 0);
    assert.match(sync.stderr, /the remote can't be reached \(offline\)/);
    assert.doesNotMatch(sync.stderr, /refuses to hold/);
    assert.deepEqual(names(root), ['Kept here']);
  } finally {
    removeDir(root);
    removeDir(dir);
  }
});

test('on the task files there is nothing of atm’s to sync', () => {
  const root = makeProject({ files: { 'meta.json': { project: 'Files', key: 'FIL' } }, git: true });
  try {
    atm(root, ['db', 'init', '--meta-file', 'meta.json']);
    assert.equal(
      atm(root, ['sync']),
      "Tasks: nothing to sync, its task files go with the project's git pushes and pulls.\n" +
        "Reviews: nothing to sync, its review folders go with the project's git pushes and pulls.\n",
    );
  } finally {
    removeDir(root);
  }
});

test('a store sync interval atm can’t use is named by atm doctor, and the tasks work as without', () => {
  const root = makeProject({
    files: {
      '.agentic-task-manager/config': 'store = sidedb\nvcs = git\nstore.sync_interval = soon\n',
      'meta.json': { project: 'Interval', key: 'INT' },
    },
    git: true,
  });
  try {
    atm(root, ['db', 'init', '--meta-file', 'meta.json']);
    const doctor = runAtm(['doctor'], root, AGENT);
    assert.match(doctor.stdout + doctor.stderr, /store\.sync_interval: "soon" isn't a whole number of seconds/);
    atm(root, ['task', 'add', '--name', 'Still', '--type', 'feature']);
    assert.deepEqual(names(root), ['Still']);
  } finally {
    removeDir(root);
  }
});
