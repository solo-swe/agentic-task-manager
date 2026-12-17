// Several people on one shared branch (ATM-900, ADR-014): two clones of one repository, each a person with an agent,
// following `atm docs shared` (pull before a task, push its start at once, push its done with the work), with real
// git pushes and pulls through a bare repository and atm's merge driver.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { git, makeProject, removeDir, runAtm, tempDir } from './helpers.mjs';

const FILE = '.agentic-task-manager/tasks.json';
const BRANCH = 'team/sprint-1';
const task = (id, dependencies = []) => ({
  id,
  name: `Task ${id}`,
  type: 'feature',
  description: `Do ${id}.`,
  status: 'todo',
  dependencies,
  created_at: '2026-04-01T00:00:00Z',
  updated_at: '2026-04-01T00:00:00Z',
});
const BASE = {
  // Reviewed by no one (ATM-1097: the default is async), so an agent's done is done
  meta: { project: 'Shared', workflow: { type: 'direct', shared: true }, review: 'none' },
  tasks: [task('T-1'), task('T-2'), task('T-3', ['T-1'])],
};

/** The time `minutes` after 10:00 on the test's day, as atm is told it */
const at = (minutes) => new Date(Date.UTC(2026, 4, 1, 10, minutes)).toISOString().replace('.000Z', 'Z');

/** A bare repository holding the shared branch, and two clones of it, each a person with their agent */
function team() {
  const seed = makeProject({ files: { [FILE]: BASE }, commit: true });
  assert.equal(runAtm(['db', 'init'], seed).code, 0);
  git(['add', '-A'], seed);
  git(['commit', '-q', '-m', 'atm init'], seed);
  git(['switch', '-q', '-c', BRANCH], seed);
  const origin = tempDir('atm-origin-');
  git(['init', '-q', '--bare', origin], seed);
  git(['push', '-q', origin, BRANCH], seed);
  const person = (name, email, agent) => {
    const root = tempDir('atm-clone-');
    git(['clone', '-q', '--branch', BRANCH, origin, root], seed);
    git(['config', 'user.name', name], root);
    git(['config', 'user.email', email], root);
    git(['config', 'commit.gpgsign', 'false'], root);
    // Every clone registers the merge driver
    assert.equal(runAtm(['db', 'init'], root).code, 0);
    return { root, agent };
  };
  return {
    seed,
    origin,
    ana: person('Ana Lima', 'ana@example.com', 'claude:aaaaaaaa'),
    bob: person('Bob Reis', 'bob@example.com', 'claude:bbbbbbbb'),
  };
}

const atm = (who, minutes, args) => runAtm(args, who.root, { ATM_AGENT: who.agent, ATM_NOW: at(minutes) });
const pull = (who) => git(['pull', '-q', '--no-rebase', '--no-edit'], who.root);
const push = (who) => spawnSync('git', ['push', '-q'], { cwd: who.root, encoding: 'utf8' });
const commitTasks = (who, message) => git(['commit', '-q', '-m', message, '--', FILE], who.root);
const read = (who) => JSON.parse(fs.readFileSync(path.join(who.root, FILE), 'utf8'));
const find = (who, id) => read(who).tasks.find((t) => t.id === id);

/** The loop's start on a shared branch: pull, take the next task, push the start. The task taken. */
function start(who, minutes) {
  pull(who);
  const next = atm(who, minutes, ['loop', 'next', '--claim', '--json']);
  assert.equal(next.code, 0, next.stderr);
  const id = JSON.parse(next.stdout).task.id;
  commitTasks(who, `chore: start ${id}`);
  assert.equal(push(who).status, 0);
  return id;
}

function cleanup({ seed, origin, ana, bob }) {
  for (const dir of [seed, origin, ana.root, bob.root]) removeDir(dir);
}

test('two loops on one shared branch never start one task twice; a done task, with its person, reaches the other after a push and a pull', () => {
  const t = team();
  const { ana, bob } = t;
  try {
    assert.equal(start(ana, 0), 'T-1');
    // Bob pulls Ana's start first: his loop takes the next task, not hers
    assert.equal(start(bob, 1), 'T-2');
    assert.deepEqual(find(bob, 'T-1').started_by_person, { name: 'Ana Lima', email: 'ana@example.com' });
    assert.equal(find(bob, 'T-1').started_by, 'claude:aaaaaaaa');
    // Ana finishes: her work, then the done status, pushed with it
    fs.writeFileSync(path.join(ana.root, 'one.txt'), 'one\n');
    assert.equal(atm(ana, 5, ['vcs', 'commit', 'T-1', '--file', 'one.txt']).code, 0);
    const done = atm(ana, 6, ['task', 'state', 'T-1', 'done', '--note', 'one']);
    assert.equal(done.code, 0, done.stderr);
    commitTasks(ana, 'chore: T-1 done');
    pull(ana);
    assert.equal(push(ana).status, 0);
    // One pull later, Bob sees it done by Ana, and what waited on it is ready
    pull(bob);
    const t1 = find(bob, 'T-1');
    assert.equal(t1.status, 'done');
    assert.equal(t1.completed_by, 'claude:aaaaaaaa');
    assert.deepEqual(t1.completed_by_person, { name: 'Ana Lima', email: 'ana@example.com' });
    assert.equal(find(bob, 'T-2').status, 'in_progress', 'his own task is untouched');
    const details = atm(bob, 7, ['task', 'details', 'T-1']);
    assert.match(details.stdout, /completed +\S+ by claude:aaaaaaaa \(Ana Lima\)/);
    assert.doesNotMatch(details.stdout, /ana@example\.com/, 'the email only in --json');
    const ready = atm(bob, 7, ['task', 'list', '--ready', '--json']);
    assert.ok(
      JSON.parse(ready.stdout).some((row) => row.id === 'T-3'),
      ready.stdout,
    );
  } finally {
    cleanup(t);
  }
});

test('two starts of one task in the same minute: the merge keeps the newer, and the other agent’s claim is dropped and told', () => {
  const t = team();
  const { ana, bob } = t;
  try {
    // Both pull, both take T-1 before either push lands
    pull(ana);
    pull(bob);
    assert.equal(JSON.parse(atm(ana, 0, ['loop', 'next', '--claim', '--json']).stdout).task.id, 'T-1');
    assert.equal(JSON.parse(atm(bob, 1, ['loop', 'next', '--claim', '--json']).stdout).task.id, 'T-1');
    commitTasks(ana, 'chore: start T-1');
    assert.equal(push(ana).status, 0);
    commitTasks(bob, 'chore: start T-1');
    assert.notEqual(push(bob).status, 0, 'rejected: Ana pushed first');
    // Bob pulls: his start is the newer, so the merge keeps it, and his push goes through
    pull(bob);
    assert.equal(find(bob, 'T-1').started_by, 'claude:bbbbbbbb');
    assert.equal(push(bob).status, 0);
    // Ana pulls: T-1 is Bob's; her claim is dropped, and her own command says why
    pull(ana);
    assert.equal(find(ana, 'T-1').started_by, 'claude:bbbbbbbb');
    assert.equal(find(ana, 'T-1').started_by_person.name, 'Bob Reis');
    const refused = atm(ana, 3, ['task', 'state', 'T-1', 'done']);
    assert.equal(refused.code, 4, refused.stderr);
    assert.match(refused.stderr, /T-1 is in progress by claude:bbbbbbbb, who started it in another working copy/);
    const claims = JSON.parse(atm(ana, 3, ['claim', 'list', '--json']).stdout);
    assert.ok(!JSON.stringify(claims).includes('"T-1"'), JSON.stringify(claims));
    // Her loop takes the next task
    assert.equal(JSON.parse(atm(ana, 4, ['loop', 'next', '--claim', '--json']).stdout).task.id, 'T-2');
  } finally {
    cleanup(t);
  }
});
