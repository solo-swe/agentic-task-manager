// ATM-1244: `atm task undo` takes a task's last change back and `atm task redo` makes it again, from the user's own
// undo list, the same on both stores: an undo of a rename keeps a later status change, a status change goes back
// through atm's rules, and one with no way back (done) stops the undo. Run as users do, each command a process of its
// own.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { makeProject, removeDir, runAtm } from './helpers.mjs';

const AGENT = { ATM_AGENT: 'claude:undo0001' };

function atm(root, args) {
  const r = runAtm(args, root, AGENT);
  assert.equal(r.code, 0, `atm ${args.join(' ')}: ${r.stderr}`);
  return r.stdout;
}

const task = (root) => JSON.parse(atm(root, ['task', 'details', 'DEM-1', '--json']))[0];

for (const [store, config] of [
  ['sidedb', 'store = sidedb\nvcs = git\nreviews = folder\n'],
  ['the JSON store', 'vcs = git\nreviews = folder\n'],
]) {
  test(`on ${store}: undo and redo a rename and a start, through the rules`, () => {
    const root = makeProject({
      files: {
        '.agentic-task-manager/config': config,
        'meta.json': { project: 'Demo', key: 'DEM', review: 'none' },
      },
      git: true,
    });
    try {
      atm(root, ['db', 'init', '--meta-file', 'meta.json']);
      atm(root, ['task', 'add', '--name', 'First', '--type', 'feature']);
      atm(root, ['task', 'edit', 'DEM-1', '--name', 'Renamed']);
      atm(root, ['task', 'state', 'DEM-1', 'in_progress']);
      // The start is the last change: a release takes it back
      assert.equal(atm(root, ['task', 'undo', 'DEM-1']), "Undid DEM-1's start\n");
      assert.equal(task(root).status, 'todo');
      assert.equal(task(root).name, 'Renamed');
      assert.equal(atm(root, ['task', 'undo', 'DEM-1']), "Undid DEM-1's edit\n");
      assert.equal(task(root).name, 'First');
      assert.equal(task(root).status, 'todo');
      assert.equal(atm(root, ['task', 'redo', 'DEM-1']), "Redid DEM-1's edit\n");
      assert.equal(task(root).name, 'Renamed');
      // Done has no command back: refused, nothing changed
      atm(root, ['task', 'state', 'DEM-1', 'in_progress']);
      atm(root, ['task', 'state', 'DEM-1', 'done']);
      const refused = runAtm(['task', 'undo', 'DEM-1'], root, AGENT);
      assert.notEqual(refused.code, 0, refused.stdout);
      assert.match(refused.stderr, /\(done\) can't be undone/);
      assert.equal(task(root).status, 'done');
    } finally {
      removeDir(root);
    }
  });
}
