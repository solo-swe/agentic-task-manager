// The rewrite hook (ATM-1131, ADR-018 §4.6), in a real clone: `atm db init` installs git's post-rewrite, an amend
// records its rewrite beside the reviews, a hook there before keeps running, and `atm doctor` says when it is missing.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { describe, test } from 'node:test';
import { ATM, baseEnv, git, removeDir } from '../helpers.mjs';
import { HAKAN, atm, commitFile, ok, project } from './fixtures.mjs';

/** git as people run it, the hook it runs in the suite's environment (its atm home, never this machine's) */
function amend(root, message) {
  const result = spawnSync('git', ['commit', '-q', '--amend', '-m', message], {
    cwd: root,
    encoding: 'utf8',
    env: baseEnv(),
  });
  assert.equal(result.status, 0, result.stderr);
}

const rewrites = (root) => {
  const dir = path.join(root, '.agentic-task-manager', 'rewrites');
  return fs.existsSync(dir) ? fs.readdirSync(dir).sort() : [];
};

describe('the rewrite hook', () => {
  test('atm db init installs it, and an amend records which commit became which', () => {
    const root = project();
    try {
      commitFile(root, 'a.txt', 'one\nTWO\nthree\n', 'feat(T-1): the change');
      const init = ok(['db', 'init'], root, HAKAN);
      assert.match(
        init.stdout,
        /Installed the rewrite hook \(.*post-rewrite\): review comments follow amends and rebases\./,
      );
      const old = git(['rev-parse', 'HEAD'], root);
      amend(root, 'feat(T-1): the change, amended');
      const now = git(['rev-parse', 'HEAD'], root);
      assert.deepEqual(rewrites(root), [`${old}-${now}.json`]);
      const recorded = JSON.parse(
        fs.readFileSync(path.join(root, '.agentic-task-manager', 'rewrites', `${old}-${now}.json`), 'utf8'),
      );
      assert.equal(recorded.source, 'hook');
      assert.equal(recorded.edit, 'amend');
      assert.deepEqual(
        recorded.pairs.map((p) => [p.old, p.new]),
        [[old, now]],
      );
      // Installed once: init again says nothing of it
      assert.doesNotMatch(ok(['db', 'init'], root, HAKAN).stdout, /rewrite hook/);
    } finally {
      removeDir(root);
    }
  });

  test('a post-rewrite hook there before is kept and runs first, with the same input', () => {
    const root = project();
    try {
      commitFile(root, 'a.txt', 'one\n', 'feat(T-1): the change');
      const hooks = path.join(root, '.git', 'hooks');
      fs.mkdirSync(hooks, { recursive: true });
      fs.writeFileSync(path.join(hooks, 'post-rewrite'), '#!/bin/sh\ncat > mine-saw.txt\n', { mode: 0o755 });
      assert.match(ok(['db', 'init'], root, HAKAN).stdout, /kept as post-rewrite\.before-atm and runs first/);
      const old = git(['rev-parse', 'HEAD'], root);
      amend(root, 'feat(T-1): the change, again');
      const now = git(['rev-parse', 'HEAD'], root);
      assert.equal(fs.readFileSync(path.join(root, 'mine-saw.txt'), 'utf8').trim(), `${old} ${now}`);
      assert.deepEqual(rewrites(root), [`${old}-${now}.json`]);
    } finally {
      removeDir(root);
    }
  });

  test('atm doctor warns while it is missing; atm vcs hooks install rewrite puts it back', () => {
    const root = project();
    try {
      const warned = /isn't installed: review comments won't follow amends and rebases/;
      assert.match(atm(['doctor'], root, HAKAN).stdout, warned);
      assert.match(ok(['vcs', 'hooks', 'install', 'rewrite'], root, HAKAN).stdout, /Installed the rewrite hook/);
      assert.doesNotMatch(atm(['doctor'], root, HAKAN).stdout, warned);
      assert.match(
        ok(['vcs', 'hooks', 'install', 'rewrite'], root, HAKAN).stdout,
        /The rewrite hook is installed already/,
      );
    } finally {
      removeDir(root);
    }
  });

  test('atm vcs rewritten refuses what isn’t two full commit IDs a line, and records nothing', () => {
    const root = project();
    try {
      const refused = spawnSync(ATM, ['vcs', 'rewritten', 'rebase'], {
        cwd: root,
        encoding: 'utf8',
        env: { ...baseEnv(), ...HAKAN },
        input: 'HEAD main\n',
      });
      assert.notEqual(refused.status, 0);
      assert.match(refused.stderr, /two full commit IDs/);
      assert.deepEqual(rewrites(root), []);
    } finally {
      removeDir(root);
    }
  });
});
