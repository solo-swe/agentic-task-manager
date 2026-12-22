// The sidedb store (ADR-017, ATM-1081): a project whose config says `store = sidedb` keeps its tasks as sidedb items in
// its clone, never in the working tree. Run as users do: set up, tasks added, started, finished and listed, each command
// a process of its own reading what the one before wrote.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { makeProject, removeDir, runAtm } from './helpers.mjs';

const AGENT = { ATM_AGENT: 'claude:sidedb01' };

function atm(root, args) {
  const r = runAtm(args, root, AGENT);
  assert.equal(r.code, 0, `atm ${args.join(' ')}: ${r.stderr}`);
  return r.stdout;
}

const json = (root, args) => JSON.parse(atm(root, [...args, '--json']));

test('a project on sidedb: set up, its tasks added, worked and listed, and no task file in the working tree', () => {
  const root = makeProject({
    files: {
      '.agentic-task-manager/config': 'store = sidedb\nvcs = git\nreviews = folder\n',
      'meta.json': { project: 'Demo', key: 'DEM', review: 'none' },
    },
    git: true,
  });
  try {
    atm(root, ['db', 'init', '--meta-file', 'meta.json']);
    assert.ok(!fs.existsSync(path.join(root, '.agentic-task-manager/tasks.json')), 'no task file');
    assert.ok(fs.existsSync(path.join(root, '.agentic-task-manager/README.md')), 'the README beside the config');
    assert.ok(!fs.existsSync(path.join(root, '.gitattributes')), 'no merge driver for a task file');
    atm(root, ['sprint', 'add', 'S1']);
    const [first] = json(root, ['task', 'add', '--name', 'first', '--type', 'feature', '--sprint', 'S1']);
    assert.equal(first.number, 1, JSON.stringify(first));
    json(root, ['task', 'add', '--name', 'second', '--type', 'feature', '--sprint', 'S1', '--dep', 'DEM-1']);
    const keys = (tasks) => tasks.map((t) => t.key);
    assert.deepEqual(keys(json(root, ['task', 'list', '--ready'])), ['DEM-1']);
    atm(root, ['task', 'state', 'DEM-1', 'in_progress']);
    atm(root, ['task', 'state', 'DEM-1', 'done', '--note', 'finished']);
    assert.deepEqual(keys(json(root, ['task', 'list', '--ready'])), ['DEM-2']);
    const listed = json(root, ['task', 'list']);
    assert.deepEqual(
      listed.map((t) => [t.key, t.status]),
      [
        ['DEM-1', 'done'],
        ['DEM-2', 'todo'],
      ],
    );
    // A sprint's counts, kept by sidedb's aggregates
    const sprints = json(root, ['sprint', 'list']);
    const s1 = (sprints.sprints ?? sprints).find((s) => s.id === 'S1');
    assert.deepEqual([s1.tasks, s1.by_kind], [2, { todo: 1, done: 1 }], JSON.stringify(sprints));
    assert.ok(!fs.existsSync(path.join(root, '.agentic-task-manager/tasks.json')), 'still none');
    // No archive (ATM-1083): its commands say why, dry run too, and status never suggests one
    for (const args of [['db', 'archive'], ['db', 'archive', '--dry-run'], ['db', 'unarchive', 'DEM-1']]) {
      const refused = runAtm(args, root, AGENT);
      assert.equal(refused.code, 1, `atm ${args.join(' ')}: ${refused.stdout}`);
      assert.match(refused.stderr, /needs no archive: finished tasks stay where they are/);
    }
    assert.equal(json(root, ['project', 'status']).suggest, undefined);
    assert.ok(!fs.existsSync(path.join(root, '.agentic-task-manager/tasks-archive.json')), 'no archive file');  } finally {
    removeDir(root);
  }
});
