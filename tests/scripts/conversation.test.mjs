// A task's conversation (ATM-1169, docs/inbox-as-tasks-design.md §4.1) as users run it: `atm task comment` starts a
// thread or replies, ticking it an issue or not, `atm task resolve` resolves an issue, and `atm task details` shows
// the threads with their state. The rules themselves are atm-common's unit tests.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { describe, test } from 'node:test';
import { makeProject, removeDir, runAtm } from './helpers.mjs';

const tasks = (root) => JSON.parse(fs.readFileSync(path.join(root, '.agentic-task-manager/tasks.json'), 'utf8'));

describe('a task’s conversation', () => {
  test('a thread is started, replied to, resolved and shown; refusals change nothing', () => {
    const root = makeProject({
      files: {
        '.agentic-task-manager/tasks.json': {
          tasks: [{ id: 'T-1', name: 'One', status: 'todo', created_by: 'Hakan' }],
        },
        'question.md': 'Which *way*?\n',
      },
    });
    try {
      const alice = { ATM_AGENT: 'claude:alice', ATM_NOW: '2026-05-01T10:00:00Z' };
      const bob = { ATM_AGENT: 'codex:bob', ATM_NOW: '2026-05-01T10:05:00Z' };
      const started = runAtm(['task', 'comment', 'T-1', '--body-file', 'question.md', '--issue'], root, alice);
      assert.equal(started.code, 0, started.stderr);
      assert.equal(started.stdout, 'T-1: c1 written, an open issue\n');

      const replied = runAtm(['task', 'comment', 'T-1', '--body', 'This way', '--reply-to', 'c1', '--json'], root, bob);
      assert.equal(replied.code, 0, replied.stderr);
      const thread = JSON.parse(replied.stdout);
      assert.deepEqual(
        [thread.id, thread.issue, thread.open, thread.started_by, thread.waiting_on, thread.comments.length],
        ['c1', true, true, 'claude:alice', 'requester', 2],
      );

      // An agent never resolves another's issue, and nothing changes
      const before = tasks(root);
      const refused = runAtm(['task', 'resolve', 'T-1', 'c1'], root, bob);
      assert.notEqual(refused.code, 0);
      assert.match(refused.stderr, /only whoever started c1 \(claude:alice\) or a person resolves it/);
      assert.equal(runAtm(['task', 'comment', 'T-1', '--body', 'x', '--reply-to', 'c9'], root, bob).code === 0, false);
      assert.deepEqual(tasks(root), before);

      const resolved = runAtm(['task', 'resolve', 'T-1', 'c1'], root, alice);
      assert.equal(resolved.code, 0, resolved.stderr);
      assert.equal(resolved.stdout, 'T-1: c1 resolved\n');
      const stored = tasks(root).tasks[0].comments;
      assert.deepEqual(
        stored.map((c) => [c.id, c.by, c.reply_to ?? null, c.text ?? null, c.issue ?? null, c.resolved ?? null]),
        [
          ['c1', 'claude:alice', null, 'Which *way*?\n', true, null],
          ['c2', 'codex:bob', 'c1', 'This way', null, null],
          ['c3', 'claude:alice', 'c1', null, null, true],
        ],
      );

      const details = runAtm(['task', 'details', 'T-1'], root, { NO_COLOR: '1' });
      assert.equal(details.code, 0, details.stderr);
      assert.match(
        details.stdout,
        /conversation\n {4}c1 {2}resolved by claude:alice\n {6}c1 {2}2026-05-01T10:00:00Z {2}claude:alice/,
      );
      const shown = JSON.parse(runAtm(['task', 'details', 'T-1', '--json'], root).stdout);
      const task = Array.isArray(shown) ? shown[0] : (shown.tasks?.[0] ?? shown);
      assert.equal(task.threads[0].open, false);
      assert.equal(task.threads[0].resolved_by, 'claude:alice');
    } finally {
      removeDir(root);
    }
  });
});
