// A note, a question, an answer or a reason holds at most 20,000 characters (ATM-1169; DM-4.2): anything longer
// belongs in a file in the repository. The other note behavior is in scenarios/notes.json; exact lengths are easier
// to write here.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { describe, test } from 'node:test';
import { makeProject, removeDir, runAtm } from './helpers.mjs';

const tasks = (root) => JSON.parse(fs.readFileSync(path.join(root, '.agentic-task-manager/tasks.json'), 'utf8'));
const LIMIT = 20000;

describe('note length', () => {
  test('20,000 characters are fine; 20,001 are refused with a hint, and nothing changes', () => {
    const root = makeProject({
      files: { '.agentic-task-manager/tasks.json': { tasks: [{ id: 'T-1', status: 'in_progress' }] } },
    });
    try {
      const env = { ATM_AGENT: 'alice' };
      const tooLong = runAtm(['task', 'state', 'T-1', 'todo', '--note', 'x'.repeat(LIMIT + 1)], root, env);
      assert.equal(tooLong.code, 2);
      assert.match(
        tooLong.stderr,
        /a note is at most 20000 characters \(this one has 20001\); put longer text in a file/,
      );
      assert.deepEqual(tasks(root), { tasks: [{ id: 'T-1', status: 'in_progress' }] });

      assert.equal(runAtm(['task', 'note', 'T-1', 'y'.repeat(LIMIT + 1)], root, env).code, 2);
      assert.equal(runAtm(['task', 'note', 'T-1', 'y'.repeat(LIMIT)], root, env).code, 0);
      assert.equal(tasks(root).tasks[0].notes[0].text.length, LIMIT);
    } finally {
      removeDir(root);
    }
  });

  test('an answer past the limit is refused, and nothing changes', () => {
    const blocked = { tasks: [{ id: 'T-1', status: 'blocked', waiting_on: 'user', questions: ['Which?'] }] };
    const root = makeProject({ files: { '.agentic-task-manager/tasks.json': blocked } });
    try {
      const refused = runAtm(['task', 'state', 'T-1', 'todo', '--answer', 'a'.repeat(LIMIT + 1)], root);
      assert.equal(refused.code, 2);
      assert.match(refused.stderr, /a note is at most 20000 characters/);
      assert.deepEqual(tasks(root), blocked);
    } finally {
      removeDir(root);
    }
  });
});
