// No AI attribution in a commit message (I36, ATM-1018): the check's cases, then the commit-msg hook and CI's commit
// check, each run as git and CI run them.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { describe, test } from 'node:test';
import { attributionProblems } from '../../.githooks/attribution.mjs';
import { REPO, git, makeProject, removeDir } from './helpers.mjs';

const HOOK = path.join(REPO, '.githooks/commit-msg');
const CHECK = path.join(REPO, '.githooks/check-commits.mjs');

describe('the attribution check', () => {
  // (case, message, what it says: none, or the kind of each problem)
  const cases = [
    ['an ordinary message', 'feat(ATM-1): a thing\n\nWhy it was done.\n', []],
    ['an empty message', '', []],
    ['a person as co-author', 'fix: x\n\nCo-Authored-By: Ada Lovelace <ada@example.com>\n', []],
    ['Claude as co-author', 'fix: x\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n', ['Co-Authored-By']],
    ['in another case', 'fix: x\n\nco-authored-by: claude <noreply@anthropic.com>\n', ['Co-Authored-By']],
    ['by its address only', 'fix: x\n\nCo-Authored-By: bot <noreply@anthropic.com>\n', ['Co-Authored-By']],
    ['another assistant', 'fix: x\n\nCo-Authored-By: GitHub Copilot <copilot@github.com>\n', ['Co-Authored-By']],
    ['a GPT model', 'fix: x\n\nCo-authored-by: GPT-5 <gpt@example.com>\n', ['Co-Authored-By']],
    ['a session trailer', 'fix: x\n\nClaude-Session: https://claude.ai/code/session_01abc\n', ['session trailer']],
    ['any session trailer with a link', 'fix: x\n\nAgent-Session: https://example.com/s/1\n', ['session trailer']],
    ['a session link in the body', 'fix: x\n\nSee https://claude.ai/chat/0123 for the plan.\n', ['link']],
    ['a shared chat', 'fix: x\n\nhttps://chatgpt.com/share/abc\n', ['link']],
    [
      'a generated-with line',
      'fix: x\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)\n',
      ['generated'],
    ],
    [
      'both trailers',
      'fix: x\n\nCo-Authored-By: Claude <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/s\n',
      ['Co-Authored-By', 'session trailer'],
    ],
    ['a mention in the body', 'docs: the claude-api skill\n\nClaude Code reads skills from ~/.claude/skills.\n', []],
    ['a word like a trailer, not AI', 'fix: x\n\nReviewed-By: Hakan\nSession: none\n', []],
    ['a link to claude.ai that is no session', 'docs: x\n\nhttps://claude.ai/download\n', []],
    ['in a git comment', 'fix: x\n\n# Co-Authored-By: Claude <noreply@anthropic.com>\n', []],
    [
      'below the scissors line',
      'fix: x\n# ------------------------ >8 ------------------------\nCo-Authored-By: Claude <noreply@anthropic.com>\n',
      [],
    ],
  ];
  for (const [name, message, kinds] of cases) {
    test(name, () => {
      const problems = attributionProblems(message);
      assert.equal(problems.length, kinds.length, problems.join('\n'));
      kinds.forEach((kind, i) => assert.ok(problems[i].includes(kind), problems[i]));
    });
  }
});

describe('the commit-msg hook', () => {
  const run = (message) => {
    const root = makeProject();
    try {
      const file = path.join(root, 'COMMIT_EDITMSG');
      fs.writeFileSync(file, message);
      return spawnSync(process.execPath, [HOOK, file], { encoding: 'utf8' });
    } finally {
      removeDir(root);
    }
  };

  test('lets an ordinary message through', () => {
    const r = run('feat: a thing\n');
    assert.equal(r.status, 0, r.stderr);
    assert.equal(r.stderr, '');
  });

  test('refuses attribution, saying which line and why', () => {
    const r = run('feat: a thing\n\nCo-Authored-By: Claude <noreply@anthropic.com>\n');
    assert.equal(r.status, 1);
    assert.match(r.stderr, /^commit refused: a commit message carries no AI attribution/);
    assert.match(r.stderr, /"Co-Authored-By: Claude <noreply@anthropic\.com>": a Co-Authored-By trailer/);
  });

  test('is what git runs: a commit with attribution is refused, one without is made', () => {
    const root = makeProject({ commit: true });
    try {
      const hooks = path.join(root, 'hooks');
      fs.mkdirSync(hooks);
      fs.copyFileSync(HOOK, path.join(hooks, 'commit-msg'));
      fs.copyFileSync(path.join(REPO, '.githooks/attribution.mjs'), path.join(hooks, 'attribution.mjs'));
      fs.chmodSync(path.join(hooks, 'commit-msg'), 0o755);
      git(['config', 'core.hooksPath', 'hooks'], root);
      const commit = (message) =>
        spawnSync('git', ['commit', '-q', '--allow-empty', '-m', message], { cwd: root, encoding: 'utf8' });
      const refused = commit('fix: x\n\nCo-Authored-By: Claude <noreply@anthropic.com>');
      assert.notEqual(refused.status, 0);
      assert.match(refused.stderr, /commit refused/);
      assert.equal(commit('fix: x').status, 0);
      assert.equal(git(['log', '-1', '--format=%s'], root), 'fix: x');
    } finally {
      removeDir(root);
    }
  });
});

describe("CI's commit check", () => {
  const check = (root, range) => spawnSync(process.execPath, [CHECK, range], { cwd: root, encoding: 'utf8' });

  test('checks every commit in the range and names the ones with attribution', () => {
    const root = makeProject({ commit: true });
    try {
      git(['branch', 'base'], root);
      git(['commit', '-q', '--allow-empty', '-m', 'feat: fine'], root);
      git(['commit', '-q', '--allow-empty', '-m', 'fix: y\n\nClaude-Session: https://claude.ai/code/session_1'], root);
      const bad = git(['rev-parse', 'HEAD'], root).slice(0, 10);
      const r = check(root, 'base..HEAD');
      assert.equal(r.status, 1, r.stderr);
      assert.match(
        r.stdout,
        new RegExp(`^${bad}:\\n  "Claude-Session: https://claude\\.ai/code/session_1": a session trailer$`, 'm'),
      );
      assert.match(r.stdout, /1 of 2 commits carry AI attribution/);
      // Only the commits before it: fine
      const fine = check(root, 'base..HEAD~1');
      assert.equal(fine.status, 0, fine.stdout);
      assert.equal(fine.stdout, '1 commits checked: no AI attribution.\n');
    } finally {
      removeDir(root);
    }
  });

  test('a range that is no revision, or none, or an option, is a usage error', () => {
    const root = makeProject({ commit: true });
    try {
      assert.equal(check(root, 'nowhere..HEAD').status, 2);
      assert.equal(spawnSync(process.execPath, [CHECK], { cwd: root, encoding: 'utf8' }).status, 2);
      assert.equal(check(root, '--all').status, 2);
    } finally {
      removeDir(root);
    }
  });
});
