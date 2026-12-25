import { execFileSync, spawn, type ChildProcess } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { expect, test } from './helpers';

// A project on sidedb, served by atm itself, changed by another atm process (ATM-1087): the page shows each change
// without a reload, told by the change feed.
const ATM = process.env.ATM_E2E_BIN
  ? path.resolve(process.env.ATM_E2E_BIN)
  : path.resolve(import.meta.dirname, `../../../target/debug/${process.platform === 'win32' ? 'atm.exe' : 'atm'}`);

test.describe.configure({ mode: 'serial' });

let root = '';
let home = '';
let server: ChildProcess | null = null;
let base = '';

const env = () => ({ ...process.env, ATM_STATE_DIR: home, GIT_CEILING_DIRECTORIES: os.tmpdir() });
const atm = (...args: string[]) => execFileSync(ATM, args, { cwd: root, env: env(), encoding: 'utf8' });
const git = (...args: string[]) => execFileSync('git', args, { cwd: root, stdio: 'pipe' });

test.beforeAll(async ({}, info) => {
  root = mkdtempSync(path.join(os.tmpdir(), 'atm-live-'));
  home = mkdtempSync(path.join(os.tmpdir(), 'atm-live-home-'));
  git('init', '-q', '-b', 'main');
  git('config', 'user.email', 'test@example.com');
  git('config', 'user.name', 'atm test');
  git('config', 'commit.gpgsign', 'false');
  mkdirSync(path.join(root, '.agentic-task-manager'));
  writeFileSync(path.join(root, '.agentic-task-manager/config'), 'store = sidedb\nvcs = git\nreviews = folder\n');
  writeFileSync(path.join(root, 'meta.json'), JSON.stringify({ project: 'Live', key: 'LIV', review: 'none' }));
  atm('db', 'init', '--meta-file', 'meta.json');
  atm('task', 'add', '--name', 'Already there', '--type', 'feature');
  atm('workspace', 'add-project', 'default', root);
  server = spawn(ATM, ['_serve', home, String(8990 + 10 * info.workerIndex)], { env: env(), stdio: 'ignore' });
  const record = path.join(home, 'server.json');
  await expect.poll(() => existsSync(record), { timeout: 20_000 }).toBe(true);
  base = `http://localhost:${JSON.parse(readFileSync(record, 'utf8')).port as number}`;
});

test.afterAll(() => {
  server?.kill('SIGTERM');
  for (const folder of [root, home]) if (folder) rmSync(folder, { recursive: true, force: true });
});

test('a task another atm adds, then starts, shows without a reload', async ({ page }) => {
  const listed = (await (await page.request.get(`${base}/api/projects`)).json()) as { projects: { id: string }[] };
  await page.goto(`${base}/projects/${listed.projects[0].id}/list`);
  const card = (name: string) => page.locator('.task-card', { hasText: name });
  await expect(card('Already there')).toHaveCount(1);
  await page.evaluate(() => ((window as unknown as { notReloaded: boolean }).notReloaded = true));

  atm('task', 'add', '--name', 'From elsewhere', '--type', 'feature');
  await expect(card('From elsewhere')).toHaveCount(1, { timeout: 20_000 });

  atm('task', 'state', 'LIV-2', 'in_progress', '--agent', 'agent:elsewhere');
  await expect(card('From elsewhere')).toHaveClass(/kind-active/, { timeout: 20_000 });
  expect(await page.evaluate(() => (window as unknown as { notReloaded?: boolean }).notReloaded)).toBe(true);
});

test('a search is answered from sidedb’s index', async ({ page }) => {
  const listed = (await (await page.request.get(`${base}/api/projects`)).json()) as { projects: { id: string }[] };
  await page.goto(`${base}/projects/${listed.projects[0].id}/list`);
  await expect(page.locator('.task-card')).toHaveCount(2);
  await page.locator('#task-search').fill('elsewhere');
  await expect(page.locator('.task-card')).toHaveText([/From elsewhere/]);
});
