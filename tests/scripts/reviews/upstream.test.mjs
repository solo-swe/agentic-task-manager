// A decision reaching the first clone (ATM-1159, docs/review-ownership-design.md §2.5): on a shared branch, Ana's
// agent opens a review and pushes it; Bob, on another clone, asks for changes and pushes that. Ana's running watch
// fetches the shared branch and ends with Bob's words and decision, marked upstream, before anyone pulls; her working
// files stay as they were.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { git, makeProject, removeDir, runAtm, tempDir } from '../helpers.mjs';

const TASKS = '.agentic-task-manager/tasks.json';
const REVIEWS = '.agentic-task-manager/reviews';
const BRANCH = 'team/sprint-1';
const BASE = {
  meta: { project: 'Shared', workflow: { type: 'direct', shared: true }, review: 'blocker' },
  tasks: [
    {
      id: 'T-1',
      name: 'Task T-1',
      type: 'feature',
      description: 'Do T-1.',
      status: 'todo',
      dependencies: [],
      created_at: '2026-04-01T00:00:00Z',
      updated_at: '2026-04-01T00:00:00Z',
    },
  ],
};

/** A bare repository holding the shared branch, and two clones of it */
function team() {
  const seed = makeProject({ files: { [TASKS]: BASE }, commit: true });
  assert.equal(runAtm(['db', 'init'], seed).code, 0);
  git(['add', '-A'], seed);
  git(['commit', '-q', '-m', 'atm init'], seed);
  git(['switch', '-q', '-c', BRANCH], seed);
  const origin = tempDir('atm-origin-');
  git(['init', '-q', '--bare', origin], seed);
  git(['push', '-q', origin, BRANCH], seed);
  const clone = (name, email) => {
    const root = tempDir('atm-clone-');
    git(['clone', '-q', '--branch', BRANCH, origin, root], seed);
    git(['config', 'user.name', name], root);
    git(['config', 'user.email', email], root);
    git(['config', 'commit.gpgsign', 'false'], root);
    assert.equal(runAtm(['db', 'init'], root).code, 0);
    return root;
  };
  return { seed, origin, ana: clone('Ana Lima', 'ana@example.com'), bob: clone('Bob Reis', 'bob@example.com') };
}

const ANA = { ATM_AGENT: 'claude:aaaaaaaa' };
const BOB = { ATM_AGENT: 'Bob Reis' };

function ok(args, root, env) {
  const run = runAtm(args, root, env);
  assert.equal(run.code, 0, `atm ${args.join(' ')}: ${run.stderr}`);
  return run;
}

const push = (root) => assert.equal(spawnSync('git', ['push', '-q'], { cwd: root, encoding: 'utf8' }).status, 0);

test('a decision pushed from another clone ends the watch, marked upstream, before anyone pulls', () => {
  const t = team();
  const { ana, bob } = t;
  try {
    // Ana's agent does T-1 and opens its review, pushed with the task's status
    ok(['task', 'state', 'T-1', 'in_progress'], ana, ANA);
    fs.writeFileSync(path.join(ana, 'one.txt'), 'one\n');
    ok(['vcs', 'commit', 'T-1', '--file', 'one.txt'], ana, ANA);
    ok(['review', 'create', '--task', 'T-1', '--title', 'One', '--range', 'HEAD~1..HEAD'], ana, ANA);
    git(['add', REVIEWS], ana);
    git(['commit', '-q', '-m', 'chore: CR-1 opened', '--', REVIEWS, TASKS], ana);
    push(ana);
    // Nothing upstream yet: the watch ends with nothing to tell
    assert.equal(runAtm(['review', 'watch', '--once', '--timeout', '3s'], ana, ANA).code, 3);
    // Bob pulls, asks for changes, and pushes his decision with the review folder
    git(['pull', '-q', '--no-rebase', '--no-edit'], bob);
    ok(['review', 'submit', 'CR-1', '--request-changes', '--body', 'Not yet.'], bob, BOB);
    git(['add', REVIEWS], bob);
    git(['commit', '-q', '-m', 'chore: CR-1 changes requested', '--', REVIEWS, TASKS], bob);
    push(bob);
    // Ana's watch fetches the shared branch and tells it, marked: pull before acting
    const heard = ok(['review', 'watch', '--once', '--json', '--timeout', '30s'], ana, ANA);
    const lines = heard.stdout
      .trim()
      .split('\n')
      .map((line) => JSON.parse(line));
    assert.deepEqual(
      lines.map((l) => [l.review, l.body ?? l.decision, l.upstream]),
      [
        ['CR-1', 'Not yet.', true],
        ['CR-1', 'changes_requested', true],
      ],
      heard.stdout,
    );
    // Fetched, never merged: her review is as it was until she pulls
    const shown = ok(['review', 'show', 'CR-1', '--json'], ana, ANA);
    assert.equal(JSON.parse(shown.stdout).header.status, 'waiting', shown.stdout);
    git(['pull', '-q', '--no-rebase', '--no-edit'], ana);
    const pulled = ok(['review', 'show', 'CR-1', '--json'], ana, ANA);
    assert.equal(JSON.parse(pulled.stdout).header.status, 'changes_requested');
    // Told once: after the pull, the watch has nothing new
    assert.equal(runAtm(['review', 'watch', '--once', '--timeout', '3s'], ana, ANA).code, 3);
  } finally {
    for (const dir of [t.seed, t.origin, ana, bob]) removeDir(dir);
  }
});
