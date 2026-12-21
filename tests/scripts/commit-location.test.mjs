// Where a task's work is (ATM-1165, ADR-017 §2): derived from git and shown beside its status, never stored. A task's
// commit on its branch, then in a PR, then merged and tagged, through `atm task details` (text and --json) as users run
// it.

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { git, makeProject, removeDir, runAtm } from './helpers.mjs';

const TASKS = {
  meta: { project: 'where', review: 'none' },
  tasks: [{ id: 'T-1', name: 'One', status: 'todo', type: 'feature' }],
};

function atm(args, root) {
  const result = runAtm(args, root);
  assert.equal(result.code, 0, `atm ${args.join(' ')}: ${result.stderr}`);
  return result.stdout;
}

/** The task's `work` line, as `atm task details` prints it. */
function workLine(root) {
  const line = atm(['task', 'details', 'T-1'], root)
    .split('\n')
    .find((l) => l.trim().startsWith('work '));
  return line?.trim().replace(/^work\s+/, '');
}

function location(root) {
  return JSON.parse(atm(['task', 'details', 'T-1', '--json'], root))[0].commit_location;
}

test("a task's commit is shown on its branch, in its PR, then merged and released", () => {
  const root = makeProject({ git: true, commit: true, files: { '.agentic-task-manager/tasks.json': TASKS } });
  try {
    // Without a commit there is nothing to show
    assert.equal(workLine(root), undefined);
    assert.equal(location(root), undefined);

    // Its work, committed on a branch of its own
    git(['checkout', '-q', '-b', 'feature'], root);
    fs.writeFileSync(path.join(root, 'work.txt'), 'work\n');
    git(['add', 'work.txt'], root);
    git(['commit', '-q', '-m', 'work'], root);
    const sha = git(['rev-parse', 'HEAD'], root);
    atm(['task', 'state', 'T-1', 'in_progress'], root);
    atm(['task', 'state', 'T-1', 'done', '--commit', sha], root);
    assert.equal(workLine(root), 'on feature, not in main yet');
    assert.deepEqual(location(root), { commit: sha, branch: 'feature', base: 'main', in_base: false });

    // In a pull request
    atm(['vcs', 'pr', 'T-1', '--number', '5', '--url', 'https://github.com/o/r/pull/5'], root);
    assert.equal(workLine(root), 'on feature, not in main yet · PR #5 open');

    // Merged, its branch deleted, and released
    git(['checkout', '-q', 'main'], root);
    git(['merge', '-q', '--no-ff', 'feature', '-m', 'Merge feature'], root);
    git(['branch', '-q', '-D', 'feature'], root);
    git(['tag', '-a', 'v1.0', '-m', 'v1.0'], root);
    atm(['vcs', 'pushed', '--pr', '5', '--at', '2026-12-21T10:00:00Z'], root);
    assert.equal(workLine(root), 'in main · PR #5 merged · released in v1.0');
    assert.deepEqual(location(root), {
      commit: sha,
      branch: 'main',
      base: 'main',
      in_base: true,
      release: 'v1.0',
    });
  } finally {
    removeDir(root);
  }
});

test('a commit this clone does not have shows nothing, and the task still shows', () => {
  const root = makeProject({ git: true, commit: true, files: { '.agentic-task-manager/tasks.json': TASKS } });
  try {
    atm(['task', 'state', 'T-1', 'in_progress'], root);
    atm(['task', 'state', 'T-1', 'done', '--commit', '0123456789abcdef0123456789abcdef01234567'], root);
    assert.equal(workLine(root), undefined);
    assert.equal(location(root), undefined);
  } finally {
    removeDir(root);
  }
});
