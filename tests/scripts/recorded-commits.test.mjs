// A commit recorded on a task is its task's, whatever its message says (ATM-1302): the review's lines and
// `atm code annotate` follow the record, not only a `feat(KEY): …` subject.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { git, makeProject, removeDir, runAtm } from './helpers.mjs';

const ENV = { ATM_AGENT: 'claude:recorded1' };
const TASK = '0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f0012';

function run(args, root) {
  const result = runAtm(args, root, ENV);
  assert.equal(result.code, 0, `atm ${args.join(' ')}: ${result.stderr}`);
  return result.stdout;
}

test('a commit recorded on a task with a message naming no scope is the task’s in its review and annotate', () => {
  const tasks = {
    meta: { format: 2, key: 'ABC', next_number: 13, review: 'none' },
    tasks: [{ id: TASK, number: 12, name: 'Notes', type: 'feature', status: 'in_progress' }],
  };
  const root = makeProject({ files: { '.agentic-task-manager/tasks.json': tasks, 'a.md': 'one\n' }, git: true });
  try {
    git(['add', '-A'], root);
    git(['commit', '-q', '-m', 'base'], root);
    const base = git(['rev-parse', 'HEAD'], root).trim();
    fs.writeFileSync(path.join(root, 'a.md'), 'one\ntwo\n');
    run(['vcs', 'commit', 'ABC-12', '--file', 'a.md', '--message', 'ABC-12: Add notes'], root);
    assert.match(run(['code', 'annotate', 'a.md:2'], root), /^a\.md:2 {2}ABC-12 \(Notes\)$/m);
    run(['review', 'create', '--task', 'ABC-12', '--title', 'Notes', '--range', `${base}..HEAD`], root);
    assert.match(run(['review', 'show', 'CR-1', '--round', '1'], root), /^ {2}a\.md: lines 2$/m);
  } finally {
    removeDir(root);
  }
});
