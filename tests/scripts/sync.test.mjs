// `atm sync` (docs/git-ref-store-design.md §2.2): a project on sidedb synced with its remote now, its tasks and its
// reviews, without waiting on sidedb's schedule. Two clones of one remote: a task added in one, both synced, is in the
// other. A project on the task files has nothing of atm's to sync, and says that git carries it.
import assert from 'node:assert/strict';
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
    assert.equal(atm(one, ['sync']), 'Synced with the remote.\n');
    assert.deepEqual(JSON.parse(atm(one, ['sync', '--json'])), { carrier: 'sidedb' });

    const two = path.join(dir, 'two');
    git(['clone', '-q', remote, two], dir);
    git(['config', 'user.email', 'two@example.com'], two);
    git(['config', 'user.name', 'atm two'], two);
    assert.deepEqual(names(two), ['First']);

    atm(one, ['task', 'add', '--name', 'Second', '--type', 'feature']);
    atm(one, ['sync']);
    atm(two, ['sync']);
    assert.deepEqual(names(two).sort(), ['First', 'Second']);
  } finally {
    removeDir(one);
    removeDir(dir);
    removeDir(remote);
  }
});

test('on the task files there is nothing of atm’s to sync', () => {
  const root = makeProject({ files: { 'meta.json': { project: 'Files', key: 'FIL' } }, git: true });
  try {
    atm(root, ['db', 'init', '--meta-file', 'meta.json']);
    assert.equal(
      atm(root, ['sync']),
      "Nothing to sync: this project's data is in its files, which git pushes and pulls.\n",
    );
  } finally {
    removeDir(root);
  }
});
