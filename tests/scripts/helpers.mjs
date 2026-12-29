// Shared helpers for the atm script tests. Tests run this checkout's atm binary, as users and agents do.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
/** The atm the suite runs: this checkout's (`cargo build` first; ATM_RUST_BIN names another build, e.g. a release
 * one) */
export const ATM =
  process.env.ATM_RUST_BIN || path.join(REPO, 'target/debug', process.platform === 'win32' ? 'atm.exe' : 'atm');
/** atm's version: the Rust workspace's (Cargo.toml's [workspace.package]) */
export const PLUGIN_VERSION = /\[workspace\.package\][^[]*?\nversion = "([^"]+)"/.exec(
  fs.readFileSync(path.join(REPO, 'Cargo.toml'), 'utf8'),
)?.[1];
/** The built dashboard's build ID (<meta name="atm-dashboard-build">; `pnpm run build` in dashboard/ writes it) */
export const PLUGIN_BUILD = /<meta name="atm-dashboard-build" content="([^"]*)"/.exec(
  fs.readFileSync(path.join(REPO, 'dashboard/dist/tasks-dashboard.html'), 'utf8'),
)?.[1];

/** atm's state folder (the project list, the server record, ADR-003) for tests that don't pick their own, so no test
 * reads or changes the real one. Tests that pick their own set ATM_HOME, its older name: baseEnv drops this machine's
 * ATM_STATE_DIR, which would win over it. */
const TEST_HOME = tempDir('atm-home-');
process.on('exit', () => fs.rmSync(TEST_HOME, { recursive: true, force: true }));

/** The environment without this machine's agent identity, so every test decides who the agent is. */
// Git for Windows turns LF into CRLF in the working trees it checks out (core.autocrlf): every git the tests run, theirs
// and atm's, keeps files as written, as on Unix (T-480)
process.env.GIT_CONFIG_COUNT = '1';
process.env.GIT_CONFIG_KEY_0 = 'core.autocrlf';
process.env.GIT_CONFIG_VALUE_0 = 'false';

export function baseEnv() {
  // A config file that isn't there (ADR-013 §5), so this machine's own never changes what atm does in a test
  const env = { ...process.env, ATM_HOME: TEST_HOME, ATM_CONFIG: path.join(TEST_HOME, 'no-config') };
  delete env.ATM_STATE_DIR;
  // Every agent harness's markers (ATM-660, atm-lib's `harness_identity`): the suite may run inside one
  for (const marker of [
    'CLAUDE_CODE_SESSION_ID',
    'CLAUDECODE',
    'CODEX_THREAD_ID',
    'CODEX_SANDBOX',
    'GEMINI_CLI',
    'GEMINI_SESSION_ID',
    'OPENCODE',
    'AI_AGENT',
  ])
    delete env[marker];
  delete env.ATM_AGENT;
  delete env.ATM_NOW;
  return env;
}

/** Run `atm args...`; returns { code, stdout, stderr }. */
export function runAtm(args, cwd, env = {}) {
  const result = spawnSync(ATM, args, {
    cwd,
    encoding: 'utf8',
    env: { ...baseEnv(), ...env },
    // A large project's lists in full (convert-repository.mjs: this repository's), past the default 1 MB
    maxBuffer: 256 * 1024 * 1024,
  });
  if (result.error) throw result.error;
  return { code: result.status, stdout: result.stdout, stderr: result.stderr };
}

export function git(args, cwd) {
  const result = spawnSync('git', args, { cwd, encoding: 'utf8' });
  if (result.status !== 0) throw new Error(`git ${args.join(' ')} failed: ${result.stderr}`);
  return result.stdout.trim();
}

/** A path as atm prints it: `/` between its parts on every platform (T-480), where Node's path.join gives `\` on
 * Windows. */
export const shown = (p) => (process.platform === 'win32' ? p.replace(/\\/g, '/') : p);

/** A fresh temporary directory, as atm writes its path: the real path (macOS's /var is /private/var), and on Windows
 * the long names (never `RUNNER~1`) with `/` between the parts (T-480). Node's fs takes `/` on Windows too. */
export function tempDir(prefix = 'atm-test-') {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), prefix));
  return process.platform === 'win32' ? fs.realpathSync.native(dir).replace(/\\/g, '/') : fs.realpathSync(dir);
}

/**
 * Create a project from a scenario `setup`:
 *   files:  { "relative/path": "text" | <JSON value> }   written before anything else
 *   git:    true to `git init`; commit: true to also commit everything
 *   commands: [["git", "mv", ...], ...] extra commands run after the commit, with $ATM set to the launcher
 */
export function makeProject(setup = {}) {
  const root = tempDir();
  for (const [file, content] of Object.entries(setup.files || {})) {
    const full = path.join(root, file);
    fs.mkdirSync(path.dirname(full), { recursive: true });
    fs.writeFileSync(full, typeof content === 'string' ? content : JSON.stringify(content, null, 2) + '\n');
  }
  if (setup.git || setup.commit) {
    git(['init', '-q', '-b', 'main'], root);
    git(['config', 'user.email', 'test@example.com'], root);
    git(['config', 'user.name', 'atm test'], root);
    git(['config', 'commit.gpgsign', 'false'], root);
  }
  if (setup.commit) {
    git(['add', '-A'], root);
    git(['commit', '-q', '-m', 'setup', '--allow-empty'], root);
  }
  for (const [cmd, ...args] of setup.commands || []) {
    const env = { ...baseEnv(), ATM };
    const result = spawnSync(cmd, args, { cwd: root, encoding: 'utf8', env });
    if (result.status !== 0) throw new Error(`${cmd} ${args.join(' ')} failed: ${result.stderr}`);
  }
  return root;
}

/** Replace {root}, {version} and {build} placeholders in strings anywhere inside an expected value. */
export function fill(value, vars) {
  if (typeof value === 'string') return value.replace(/\{(root|version|build)\}/g, (_, k) => vars[k]);
  if (Array.isArray(value)) return value.map((v) => fill(v, vars));
  if (value && typeof value === 'object')
    return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, fill(v, vars)]));
  return value;
}

export function removeDir(dir) {
  // Windows refuses to remove a file a process still has open (EPERM, EBUSY) while one that just ended lets go: a few
  // tries apart
  fs.rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}
