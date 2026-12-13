// The release machinery's scripts (packaging/, T-452): the Homebrew formula and cask from a release's checksums, the
// update manifest and the skills export. The workflows that run them (.github/workflows/release.yml, homebrew.yml)
// run on a tag; these check what can be checked without one. The tag itself is a plain `git tag`, which release.yml
// checks (ATM-705; dashboard/tests/checks/ci-workflow.test.ts).
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { describe, test } from 'node:test';
import { REPO, git, removeDir, tempDir } from './helpers.mjs';

const script = (name) => path.join(REPO, 'packaging', name);
const run = (name, args, cwd = REPO) => spawnSync('sh', [script(name), ...args], { cwd, encoding: 'utf8' });
const TARGETS = [
  'aarch64-apple-darwin',
  'x86_64-apple-darwin',
  'aarch64-unknown-linux-gnu',
  'x86_64-unknown-linux-gnu',
];

describe('packaging', () => {
  test('the Homebrew formula has each platform’s archive with its checksum', () => {
    const dir = tempDir('atm-formula-');
    try {
      const sums = path.join(dir, 'SHA256SUMS');
      const lines = TARGETS.map((t, i) => `${String(i).repeat(64)}  atm-1.2.3-${t}.tar.gz`);
      fs.writeFileSync(sums, [...lines, `${'f'.repeat(64)}  atm-1.2.3-x86_64-pc-windows-msvc.zip`].join('\n') + '\n');
      const r = run('homebrew-formula.sh', ['1.2.3', sums]);
      assert.equal(r.status, 0, r.stderr);
      assert.match(r.stdout, /^class Atm < Formula$/m);
      assert.match(r.stdout, /^ {2}version "1\.2\.3"$/m);
      TARGETS.forEach((t, i) => {
        const url = `https://github.com/solo-swe/agentic-task-manager/releases/download/v1.2.3/atm-1.2.3-${t}.tar.gz`;
        assert.ok(r.stdout.includes(`url "${url}"\n      sha256 "${String(i).repeat(64)}"`), t);
      });
      assert.match(r.stdout, /bin\.install "atm"/);
    } finally {
      removeDir(dir);
    }
  });

  test('a checksum missing from SHA256SUMS stops the formula', () => {
    const dir = tempDir('atm-formula-');
    try {
      const sums = path.join(dir, 'SHA256SUMS');
      fs.writeFileSync(sums, `${'a'.repeat(64)}  atm-1.2.3-aarch64-apple-darwin.tar.gz\n`);
      const r = run('homebrew-formula.sh', ['1.2.3', sums]);
      assert.notEqual(r.status, 0);
      assert.match(r.stderr, /atm-1\.2\.3-x86_64-apple-darwin\.tar\.gz isn't in /);
    } finally {
      removeDir(dir);
    }
  });

  // ATM-678 (audit A12): the version and the checksums go into Ruby as they are, so anything but MAJOR.MINOR.PATCH and
  // 64 hex digits is refused, before anything is printed
  test('a version that isn’t MAJOR.MINOR.PATCH, or a checksum that isn’t a SHA-256, stops the formula and the cask', () => {
    const dir = tempDir('atm-checked-');
    try {
      const sums = path.join(dir, 'SHA256SUMS');
      const listed = (version, sum) =>
        [...TARGETS.map((t) => `atm-${version}-${t}.tar.gz`), `atm-app-${version}-universal.dmg`]
          .map((file) => `${sum}  ${file}`)
          .join('\n') + '\n';
      const good = 'a'.repeat(64);
      for (const version of [
        '1.2',
        '1.2.3.4',
        'v1.2.3',
        '1.2.3-rc1',
        '1..3',
        '.1.2',
        '1.2.',
        '1.2.3"; system "x',
        '',
      ]) {
        fs.writeFileSync(sums, listed(version, good));
        for (const name of ['homebrew-formula.sh', 'homebrew-cask.sh']) {
          const r = run(name, [version, sums]);
          assert.notEqual(r.status, 0, `${name} ${version}`);
          assert.equal(r.stdout, '', `${name} ${version}: nothing printed`);
        }
      }
      for (const sum of ['A'.repeat(64), 'a'.repeat(63), 'a'.repeat(65), `${'a'.repeat(62)}"x`]) {
        fs.writeFileSync(sums, listed('1.2.3', sum));
        for (const name of ['homebrew-formula.sh', 'homebrew-cask.sh']) {
          const r = run(name, ['1.2.3', sums]);
          assert.notEqual(r.status, 0, `${name} ${sum}`);
          assert.match(r.stderr, /isn't a SHA-256/, `${name} ${sum}`);
          assert.equal(r.stdout, '', `${name} ${sum}: nothing printed`);
        }
      }
      fs.writeFileSync(sums, listed('10.20.30', good));
      for (const name of ['homebrew-formula.sh', 'homebrew-cask.sh']) {
        assert.equal(run(name, ['10.20.30', sums]).status, 0, name);
      }
    } finally {
      removeDir(dir);
    }
  });

  // T-460: the app's universal DMG, its own atm on PATH, one or the other with the formula
  test('the Homebrew cask has the universal DMG with its checksum, puts the app’s atm on PATH and says to remove the formula', () => {
    const dir = tempDir('atm-cask-');
    try {
      const sums = path.join(dir, 'SHA256SUMS');
      fs.writeFileSync(
        sums,
        `${'a'.repeat(64)}  atm-1.2.3-aarch64-apple-darwin.tar.gz\n${'b'.repeat(64)}  atm-app-1.2.3-universal.dmg\n`,
      );
      const r = run('homebrew-cask.sh', ['1.2.3', sums]);
      assert.equal(r.status, 0, r.stderr);
      assert.match(r.stdout, /^cask "atm-app" do$/m);
      assert.match(r.stdout, /^ {2}version "1\.2\.3"$/m);
      assert.match(r.stdout, new RegExp(`^ {2}sha256 "${'b'.repeat(64)}"$`, 'm'));
      assert.ok(
        r.stdout.includes(
          'url "https://github.com/solo-swe/agentic-task-manager/releases/download/v#{version}/atm-app-#{version}-universal.dmg"',
        ),
      );
      // The bundle is named for the app (productName, T-537): the Dock and ⌘-Tab show its file's name
      assert.match(r.stdout, /^ {2}name "Agentic Task Manager"$/m);
      assert.match(r.stdout, /^ {2}app "Agentic Task Manager\.app"$/m);
      assert.ok(r.stdout.includes('binary "#{appdir}/Agentic Task Manager.app/Contents/MacOS/atm"'));
      // A cask declares conflicts only with casks (Homebrew refuses `conflicts_with formula:`), and `depends_on macos:`
      // only for a minimum newer than Homebrew's own: the caveats say to remove the formula
      assert.doesNotMatch(r.stdout, /conflicts_with/);
      // The app updates itself (T-483), so brew leaves an installed one alone
      assert.match(r.stdout, /^ {2}auto_updates true$/m);
      assert.match(r.stdout, /^ {2}depends_on :macos$/m);
      assert.ok(r.stdout.includes('`brew uninstall solo-swe/tap/atm`'));
      // It says how to connect agents, and does nothing to them
      assert.ok(r.stdout.includes('Run `atm agents install` to let your AI agents use atm.'));
      assert.doesNotMatch(r.stdout, /postflight|system_command/);

      fs.writeFileSync(sums, `${'a'.repeat(64)}  atm-1.2.3-aarch64-apple-darwin.tar.gz\n`);
      const missing = run('homebrew-cask.sh', ['1.2.3', sums]);
      assert.notEqual(missing.status, 0);
      assert.match(missing.stderr, /atm-app-1\.2\.3-universal\.dmg isn't in /);
    } finally {
      removeDir(dir);
    }
  });

  // T-483: the app's update manifest names the release's signed artifacts, the universal archive for both Mac
  // architectures and the Windows installer (ATM-1011), with the version's What's new as its notes
  test('the update manifest names the signed Mac archive and Windows installer, and carries the version’s What’s new', () => {
    const dir = tempDir('atm-manifest-');
    const manifest = (args) =>
      spawnSync('node', [script('updater-manifest.mjs'), ...args], { cwd: REPO, encoding: 'utf8' });
    try {
      const assets = path.join(dir, 'dist');
      fs.mkdirSync(assets);
      const mac = 'atm-app-1.2.3-universal.app.tar.gz';
      const windows = 'atm-app-1.2.3-x86_64-setup.exe';
      for (const [file, signature] of [
        [mac, 'bWFjIHNpZ25hdHVyZQ=='],
        [windows, 'd2luZG93cyBzaWduYXR1cmU='],
      ]) {
        fs.writeFileSync(path.join(assets, file), 'the artifact');
        fs.writeFileSync(path.join(assets, `${file}.sig`), `${signature}\n`);
      }
      const notes = path.join(dir, 'WHATS-NEW.md');
      fs.writeFileSync(
        notes,
        '# What’s new\n\n## [1.2.3] - 2026-01-02\n\n- One thing.\n- Another "quoted" thing.\n\n## [1.2.2] - 2026-01-01\n\n- Older.\n',
      );
      const r = manifest(['1.2.3', notes, assets]);
      assert.equal(r.status, 0, r.stderr);
      const json = JSON.parse(r.stdout);
      assert.equal(json.version, '1.2.3');
      assert.equal(json.notes, '- One thing.\n- Another "quoted" thing.');
      assert.match(json.pub_date, /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$/);
      const download = 'https://github.com/solo-swe/agentic-task-manager/releases/download/v1.2.3';
      const macEntry = { signature: 'bWFjIHNpZ25hdHVyZQ==', url: `${download}/${mac}` };
      assert.deepEqual(json.platforms, {
        'darwin-aarch64': macEntry,
        'darwin-x86_64': macEntry,
        'windows-x86_64': { signature: 'd2luZG93cyBzaWduYXR1cmU=', url: `${download}/${windows}` },
      });

      // A version without a What's new entry, or not a version, is refused
      const none = manifest(['1.2.4', notes, assets]);
      assert.notEqual(none.status, 0);
      assert.match(none.stderr, /has no entry for 1\.2\.4/);
      assert.notEqual(manifest(['latest', notes, assets]).status, 0);

      // So is a release missing an app's artifact or its signature: no manifest without every platform
      fs.rmSync(path.join(assets, `${windows}.sig`));
      const unsigned = manifest(['1.2.3', notes, assets]);
      assert.notEqual(unsigned.status, 0);
      assert.match(
        unsigned.stderr,
        /needs atm-app-1\.2\.3-x86_64-setup\.exe and atm-app-1\.2\.3-x86_64-setup\.exe\.sig/,
      );
    } finally {
      removeDir(dir);
    }
  });

  // ADR-002: the public skills repo is shared; atm's release changes only atm's part of it
  test('the skills export replaces atm’s skills and README section, and leaves another app’s alone', () => {
    const dir = tempDir('atm-skills-repo-');
    try {
      git(['init', '-q'], dir);
      const other = path.join(dir, 'skills/other-thing');
      fs.mkdirSync(other, { recursive: true });
      fs.writeFileSync(path.join(other, 'SKILL.md'), 'another app’s skill\n');
      const gone = path.join(dir, 'skills/atm-gone');
      fs.mkdirSync(gone, { recursive: true });
      fs.writeFileSync(path.join(gone, 'SKILL.md'), 'a skill atm no longer has\n');
      fs.writeFileSync(
        path.join(dir, 'README.md'),
        '# Skills\n\n<!-- other:begin -->\n## other\n<!-- other:end -->\n\n<!-- atm:begin -->\n## atm\nold\n<!-- atm:end -->\n',
      );

      const r = run('skills-export.sh', ['1.2.3', dir]);
      assert.equal(r.status, 0, r.stderr);
      const ours = fs.readdirSync(path.join(REPO, 'skills')).filter((n) => n.startsWith('atm-'));
      for (const name of ours)
        assert.equal(
          fs.readFileSync(path.join(dir, 'skills', name, 'SKILL.md'), 'utf8'),
          fs.readFileSync(path.join(REPO, 'skills', name, 'SKILL.md'), 'utf8'),
          name,
        );
      assert.equal(fs.existsSync(gone), false, 'a skill atm dropped goes');
      assert.equal(fs.readFileSync(path.join(other, 'SKILL.md'), 'utf8'), 'another app’s skill\n');
      assert.ok(!fs.existsSync(path.join(dir, 'skills/claude-code.json')), 'Claude Code’s pre-approvals stay here');
      const readme = fs.readFileSync(path.join(dir, 'README.md'), 'utf8');
      assert.match(readme, /<!-- other:begin -->\n## other\n<!-- other:end -->/);
      assert.match(readme, /<!-- atm:begin -->\n## atm\n[\s\S]*version 1\.2\.3[\s\S]*<!-- atm:end -->/);
      assert.doesNotMatch(readme, /\nold\n/);

      // Again: the same files, one atm section
      assert.equal(run('skills-export.sh', ['1.2.3', dir]).status, 0);
      assert.equal(fs.readFileSync(path.join(dir, 'README.md'), 'utf8'), readme);
      assert.equal(run('skills-export.sh', ['not-a-version', dir]).status, 1);
    } finally {
      removeDir(dir);
    }
  });
});
