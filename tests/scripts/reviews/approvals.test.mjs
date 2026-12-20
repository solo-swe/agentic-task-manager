// An approval counts until a new commit on the task (ATM-1112, docs/code-reviews-analysis.md §3.5): the CMD-697 and
// CMD-639 cases as they were reported, as agents and people run atm.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { describe, test } from 'node:test';
import { removeDir } from '../helpers.mjs';
import { AGENT, HAKAN, atm, commitFile, ok, project, task } from './fixtures.mjs';

/** T-1 committed by its agent, in review as CR-1, approved by Hakan */
function approved() {
  const root = project();
  commitFile(root, 'a.txt', 'one\nTWO\nthree\n', 'feat(T-1): the change');
  ok(['review', 'create', '--title', 'T-1', '--task', 'T-1', '--range', 'HEAD~1..HEAD'], root, AGENT);
  ok(['review', 'submit', 'CR-1', '--approve'], root, HAKAN);
  assert.equal(task(root, 'T-1').status, 'in_review');
  return root;
}

describe('an approval counts until a new commit on the task', () => {
  test('done straight from approved, by its agent', () => {
    const root = approved();
    try {
      ok(['task', 'state', 'T-1', 'done', '--note', 'Shipped.'], root, AGENT);
      assert.equal(task(root, 'T-1').status, 'done');
    } finally {
      removeDir(root);
    }
  });

  // CMD-697: an approved task handed back by `atm loop next` lost its approval, and `done` was refused
  test('taken back to in progress with no new commit, it is still done on its approval, the note naming the review', () => {
    const root = approved();
    try {
      ok(['task', 'state', 'T-1', 'in_progress'], root, AGENT);
      assert.equal(task(root, 'T-1').status, 'in_progress');
      const done = ok(['task', 'state', 'T-1', 'done', '--note', 'Nothing left.'], root, AGENT);
      assert.match(done.stdout, /T-1: approved in CR-1/);
      assert.equal(task(root, 'T-1').status, 'done');
    } finally {
      removeDir(root);
    }
  });

  // CMD-639: with the claim released by putting the task back to to do, the maintainer's done was refused too
  test('back in to do with no new commit, a person marks it done on its approval', () => {
    const root = approved();
    try {
      ok(['task', 'state', 'T-1', 'in_progress'], root, AGENT);
      ok(['task', 'state', 'T-1', 'todo', '--note', 'Handing it back.'], root, AGENT);
      ok(['task', 'state', 'T-1', 'done'], root, HAKAN);
      assert.equal(task(root, 'T-1').status, 'done');
    } finally {
      removeDir(root);
    }
  });

  test('a new commit on the task makes the approval stale: its agent needs a new round', () => {
    const root = approved();
    try {
      ok(['task', 'state', 'T-1', 'in_progress'], root, AGENT);
      fs.writeFileSync(path.join(root, 'a.txt'), 'one\nTWO\nTHREE\n');
      ok(['vcs', 'commit', 'T-1', '--file', 'a.txt'], root, AGENT);
      const refused = atm(['task', 'state', 'T-1', 'done'], root, AGENT);
      assert.notEqual(refused.code, 0);
      assert.match(refused.stderr, /T-1 is reviewed \(blocker\)/);
      assert.equal(task(root, 'T-1').status, 'in_progress');
    } finally {
      removeDir(root);
    }
  });

  test('still in review, approved, a new commit on the task: its agent’s done is refused until a round', () => {
    const root = approved();
    try {
      fs.writeFileSync(path.join(root, 'a.txt'), 'one\nTWO\nTHREE\n');
      ok(['vcs', 'commit', 'T-1', '--file', 'a.txt'], root, AGENT);
      const refused = atm(['task', 'state', 'T-1', 'done'], root, AGENT);
      assert.equal(refused.code, 1);
      assert.match(refused.stderr, /T-1's approval in CR-1 is stale: a commit landed on it since/);
      assert.equal(task(root, 'T-1').status, 'in_review');
      // A round, approved again: done
      ok(['review', 'round', 'CR-1', '--range', 'HEAD~2..HEAD'], root, AGENT);
      ok(['review', 'submit', 'CR-1', '--approve'], root, HAKAN);
      ok(['task', 'state', 'T-1', 'done'], root, AGENT);
      assert.equal(task(root, 'T-1').status, 'done');
    } finally {
      removeDir(root);
    }
  });

  test('a later review of the task that isn’t approved takes the earlier approval’s place', () => {
    const root = approved();
    try {
      ok(['task', 'state', 'T-1', 'done'], root, HAKAN);
      // Reopened for more work, a second review sent back
      ok(['task', 'state', 'T-1', 'todo', '--reason', 'More to do.'], root, HAKAN);
      ok(['task', 'state', 'T-1', 'in_progress'], root, AGENT);
      commitFile(root, 'a.txt', 'one\nTWO\nthree!\n', 'feat(T-1): again');
      ok(['review', 'create', '--title', 'T-1 again', '--task', 'T-1', '--range', 'HEAD~1..HEAD'], root, AGENT);
      ok(['review', 'submit', 'CR-2', '--request-changes', '--body', 'Not like this.'], root, HAKAN);
      ok(['task', 'state', 'T-1', 'in_progress'], root, AGENT);
      const refused = atm(['task', 'state', 'T-1', 'done'], root, AGENT);
      assert.notEqual(refused.code, 0);
    } finally {
      removeDir(root);
    }
  });
});
