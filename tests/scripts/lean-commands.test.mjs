// Each command about one task reads no task beyond its own (docs/lean-commands-design.md §3.9): run with atm's
// ATM_TIMINGS, it never says its store read every item, more than once on a store kept in one file (its one parse).
// A case still failing is marked to do with the task that removes it; that task takes the mark away.
import assert from 'node:assert/strict';
import { after, before, describe, test } from 'node:test';
import { generate } from './fixtures/large-project.mjs';
import { git, makeProject, removeDir, runAtm } from './helpers.mjs';

const TASKS = 1000;
const ENV = { ATM_AGENT: 'claude:guard01', ATM_TIMINGS: '1' };
const EVERY_ITEM = /^atm timing: store: every item read /gm;

function fullReads(root, args) {
  const r = runAtm(args, root, ENV);
  assert.equal(r.code, 0, `atm ${args.join(' ')}: ${r.stderr}`);
  return (r.stderr.match(EVERY_ITEM) ?? []).length;
}

function project(store) {
  const data = generate(TASKS);
  data.meta.review = 'none';
  const root = makeProject({ files: { '.agentic-task-manager/tasks.json': data }, git: true });
  git(['add', '-A'], root);
  git(['commit', '-q', '-m', 'tasks'], root);
  if (store !== 'files') {
    const r = runAtm(['db', 'convert', '--to', store], root, ENV);
    assert.equal(r.code, 0, r.stderr);
  }
  return root;
}

const TODO =
  'today 2 to 3 full reads on the files, 1 on sidedb: whole reads where one task is asked for and claim renewal ' +
  'listing every task (the lean-commands tasks c to f)';

const PASSING = { sidedb: ['details', 'deps', 'state', 'note', 'edit'] };

const todoFor = (store, args) => (PASSING[store]?.includes(args[1]) ? false : TODO);

const COMMANDS = (id) => [
  ['task', 'details', id],
  ['task', 'deps', id],
  ['task', 'state', id, 'in_progress'],
  ['task', 'note', id, 'a note'],
  ['task', 'edit', id, '--priority', 'P1'],
  ['task', 'state', id, 'done', '--note', 'done'],
];

for (const [store, allowed] of [
  ['files', 1],
  ['sidedb', 0],
]) {
  describe(`one task's commands on ${TASKS} tasks, ${store}`, () => {
    let root;
    const id = generate(TASKS).tasks.find((t) => t.status === 'todo').id;
    before(() => {
      root = project(store);
    });
    after(() => removeDir(root));
    for (const args of COMMANDS(id)) {
      test(
        `atm ${args.slice(0, 3).join(' ')} reads every item at most ${allowed} times`,
        { todo: todoFor(store, args) },
        () => {
          const reads = fullReads(root, args);
          assert.ok(reads <= allowed, `atm ${args.join(' ')}: ${reads} full reads`);
        },
      );
    }
  });
}

test('the guard sees a full read: atm task list reads every item', () => {
  const root = project('files');
  try {
    assert.ok(fullReads(root, ['task', 'list', '--json']) >= 1);
  } finally {
    removeDir(root);
  }
});
