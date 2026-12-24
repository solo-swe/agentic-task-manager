// ATM-1245: `atm task details` lists a task's latest revisions on a project whose store keeps its history (sidedb),
// each by who wrote it (an agent's session, a person by name) and the fields it changed, newest first; the JSON store
// keeps none, and says so when asked. Run as users do, each command a process of its own.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { makeProject, removeDir, runAtm } from './helpers.mjs';

const AGENT = { ATM_AGENT: 'claude:hist0001' };

function atm(root, args, env = AGENT) {
  const r = runAtm(args, root, env);
  assert.equal(r.code, 0, `atm ${args.join(' ')}: ${r.stderr}`);
  return r.stdout;
}

function project(config) {
  const root = makeProject({
    files: {
      '.agentic-task-manager/config': config,
      'meta.json': { project: 'Demo', key: 'DEM', review: 'none' },
    },
    git: true,
  });
  atm(root, ['db', 'init', '--meta-file', 'meta.json']);
  atm(root, ['task', 'add', '--name', 'First', '--type', 'feature']);
  return root;
}

test('on sidedb, a task’s history lists an agent’s and a person’s changes by their names, newest first', () => {
  const root = project('store = sidedb\nvcs = git\nreviews = folder\n');
  try {
    // A person: no agent in the environment, so atm writes as the clone's git user
    atm(root, ['task', 'edit', 'DEM-1', '--name', 'Renamed'], {});
    const [task] = JSON.parse(atm(root, ['task', 'details', 'DEM-1', '--json']));
    const revisions = task.history.revisions;
    assert.ok(revisions.length >= 2, JSON.stringify(task.history));
    const [newest] = revisions;
    assert.ok(!newest.author.startsWith('claude:'), JSON.stringify(newest));
    assert.ok(newest.changed.includes('name'), JSON.stringify(newest));
    assert.equal(revisions.at(-1).author, 'claude:hist0001', JSON.stringify(revisions));
    const text = atm(root, ['task', 'details', 'DEM-1']);
    assert.match(text, /\n {2}history\n/);
    assert.match(text, / claude:hist0001 /);
    const one = JSON.parse(atm(root, ['task', 'details', 'DEM-1', '--history', '1', '--json']));
    assert.equal(one[0].history.revisions.length, 1);
    assert.equal(one[0].history.more, true);
  } finally {
    removeDir(root);
  }
});

test('the JSON store keeps no history: none in the details, and said plainly when asked for', () => {
  const root = project('vcs = git\nreviews = folder\n');
  try {
    const [task] = JSON.parse(atm(root, ['task', 'details', 'DEM-1', '--json']));
    assert.equal(task.history, undefined);
    assert.doesNotMatch(atm(root, ['task', 'details', 'DEM-1']), /history/);
    assert.match(
      atm(root, ['task', 'details', 'DEM-1', '--history', '3']),
      /no history: this project's store keeps none/,
    );
  } finally {
    removeDir(root);
  }
});
