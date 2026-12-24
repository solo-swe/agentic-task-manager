// `atm serve`: one detached dashboard server per user (ATM_HOME), serving every registered project. Each test has its
// own ATM_HOME, so it has its own server; ports come from a test range so a developer's own server is never touched,
// and every test stops what it started.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { createHash, randomUUID } from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import net from 'node:net';
import path from 'node:path';
import { after, describe, test } from 'node:test';
import {
  ATM,
  PLUGIN_BUILD,
  PLUGIN_VERSION,
  REPO,
  baseEnv,
  git,
  makeProject,
  removeDir,
  runAtm,
  shown,
  tempDir,
} from './helpers.mjs';
import { pageCsp } from '../../dashboard/tests/e2e/csp.mjs';

const TASKS = { meta: { id: 'abcd1234', project: 'Serve' }, tasks: [] };

/** The change API this atm speaks (ATM-1196), as atm-common's `API_VERSION` says it: `MAJOR.MINOR` */
function whoamiApi() {
  const source = fs.readFileSync(path.join(REPO, 'crates/atm-common/src/api_version.rs'), 'utf8');
  const found = /API_VERSION: ApiVersion = ApiVersion::new\((\d+), (\d+)\)/.exec(source);
  assert.ok(found, 'API_VERSION is written as ApiVersion::new(major, minor)');
  return `${found[1]}.${found[2]}`;
}
// A different range per run: ports of the previous run can still be in TIME_WAIT, and the server deliberately doesn't
// use SO_REUSEADDR (on macOS it would let it share a port another server is listening on).
// Below 32768, where Linux starts handing out ports to outgoing connections (32768–60999; macOS from 49152): the
// suite's own connections, from the files running in parallel, could hold a test's port for a moment, so atm served
// on the next one and the test's request to the port it asked for was refused (T-276; CI run 40470063094).
const EPHEMERAL_PORTS = 32768;
let nextPort = 20000 + (process.pid % 240) * 50;
/** A block of ports for one test, so tests never collide even if a stop fails. */
const ports = () => {
  nextPort += 10;
  assert.ok(nextPort <= EPHEMERAL_PORTS, `test ports reached ${nextPort}: keep them below ${EPHEMERAL_PORTS} (T-276)`);
  return nextPort - 10;
};

const record = (home) => {
  try {
    return JSON.parse(fs.readFileSync(path.join(home, 'server.json'), 'utf8'));
  } catch {
    return null;
  }
};
/** Running, and not a zombie (an exited process nobody reaped yet, as happens in containers without an init). */
const alive = (pid) => {
  try {
    process.kill(pid, 0);
  } catch {
    return false;
  }
  try {
    const stat = fs.readFileSync(`/proc/${pid}/stat`, 'utf8');
    return stat.slice(stat.lastIndexOf(')') + 1).trim()[0] !== 'Z';
  } catch {
    return true; // no /proc (macOS): orphans are reaped right away
  }
};
const portOf = (stdout) => Number(/localhost:(\d+)\//.exec(stdout)?.[1]);

const cleanups = [];
after(() => cleanups.forEach((fn) => fn()));

/** A user folder (ATM_HOME); its server is killed and the folder removed when the tests end. */
function home() {
  const dir = tempDir('atm-home-');
  cleanups.push(() => {
    const r = record(dir);
    if (r && alive(r.pid)) process.kill(r.pid, 'SIGTERM');
    removeDir(dir);
  });
  return dir;
}

/** A project with tasks.json in the new folder, removed when the tests end. */
function project(tasks = TASKS, files = {}) {
  const root = makeProject({
    git: true,
    files: { '.agentic-task-manager/tasks.json': tasks, ...files },
  });
  cleanups.push(() => removeDir(root));
  return root;
}

const atmIn = (atmHome) => (args, cwd) => runAtm(args, cwd, { ATM_HOME: atmHome });

/** A project's task data as the v1 route serves it, in the task file's shape: {meta, tasks} (the raw task files
 * aren't served since T-374). */
async function v1Tasks(port, id) {
  const body = await (await fetch(`http://localhost:${port}/api/v1/projects/${id}/tasks`)).json();
  return { meta: body.meta, tasks: body.tasks.map((view) => view.task) };
}

/** A GET with a chosen Host header (fetch can't set it). */
function rawGet(port, urlPath, host) {
  return new Promise((resolve, reject) => {
    const req = http.request({ host: '127.0.0.1', port, path: urlPath, headers: { Host: host } }, (res) => {
      let body = '';
      res.on('data', (d) => (body += d));
      res.on('end', () => resolve({ status: res.statusCode, body, headers: res.headers }));
    });
    req.on('error', reject);
    req.end();
  });
}

/** The ID a server gives for its atm folder (common/dashboard.py home_id): the folder's real path, hashed */
// As atm-common's `home_id`: the real path as atm shows it, hashed
const homeId = (dir) =>
  createHash('sha256')
    .update(shown(fs.realpathSync.native(dir)))
    .digest('hex')
    .slice(0, 16);

describe('serve', () => {
  test('start, reuse, status, stop', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project();
    const port = ports();
    const started = atm(['service', '--port', String(port)], root);
    assert.equal(started.code, 0, started.stderr);
    // The project's page (T-501: an address of the router, not the old #project= link)
    assert.match(started.stdout, new RegExp(`Dashboard server started: http://localhost:${port}/projects/abcd1234\n`));
    // The launching process has exited; the server keeps running, recorded in ATM_HOME
    const r = record(atmHome);
    assert.equal(r.port, port);
    assert.equal(r.version, PLUGIN_VERSION);
    assert.equal(r.build, PLUGIN_BUILD);
    const dashboard = await fetch(`http://localhost:${port}/`);
    assert.equal(dashboard.status, 200);
    assert.match(dashboard.headers.get('content-type'), /^text\/html/);
    assert.equal(dashboard.headers.get('cache-control'), 'no-store');
    assert.match(await dashboard.text(), /atm-dashboard-version/);
    assert.deepEqual(await v1Tasks(port, 'abcd1234'), TASKS);
    assert.deepEqual(await (await fetch(`http://localhost:${port}/__atm/whoami`)).json(), {
      atm: true,
      pid: r.pid,
      port,
      version: PLUGIN_VERSION,
      build: PLUGIN_BUILD,
      // Its atm folder, as an ID (T-390): `atm serve stop` finds it by this if its record is lost
      home: homeId(atmHome),
      // The platform it runs on, as Rust names it (ATM-1042: the app shows it for a machine)
      os: { darwin: 'macos', win32: 'windows' }[process.platform] ?? process.platform,
      arch: { x64: 'x86_64', arm64: 'aarch64' }[process.arch] ?? process.arch,
      // The change API it speaks (ATM-1196): a page or app of another release checks it before a change
      api: whoamiApi(),
    });
    assert.equal(r.home, homeId(atmHome));

    const again = atm(['service', 'start', '--port', String(port + 5)], root);
    assert.match(again.stdout, new RegExp(`already running: http://localhost:${port}/projects/abcd1234`));
    assert.equal(record(atmHome).pid, r.pid);
    // --json: one object, never the text (ATM-679, audit C11)
    assert.deepEqual(JSON.parse(atm(['service', 'start', '--json'], root).stdout), {
      url: `http://localhost:${port}/projects/abcd1234`,
      started: false,
      listed: true,
      migrated: [],
    });

    const running = atm(['service', 'status'], root).stdout;
    assert.match(running, new RegExp(`running: http://localhost:${port}/ .*pid ${r.pid}`));
    const status = JSON.parse(atm(['service', 'status', '--json'], root).stdout);
    assert.equal(status.running, true);
    assert.equal(status.url, `http://localhost:${port}/`);

    assert.deepEqual(JSON.parse(atm(['service', 'stop', '--json'], root).stdout), {
      stopped: [{ pid: r.pid, port, recorded: true }],
      stale_record: null,
    });
    assert.equal(alive(r.pid), false);
    assert.equal(record(atmHome), null);
    // Then whether it starts at login, in this machine's home folder (ATM-1046)
    assert.match(atm(['service', 'status'], root).stdout, /^Dashboard server is not running\.\n/);
    assert.equal(atm(['service', 'stop'], root).stdout, 'Dashboard server is not running.\n');
    assert.deepEqual(JSON.parse(atm(['service', 'stop', '--json'], root).stdout), { stopped: [], stale_record: null });
  });

  test('one server for two projects; /api/projects lists them', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const a = project();
    const b = project({
      meta: { id: 'bbbb2222', project: 'Second' },
      tasks: [],
    });
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], a).code, 0);
    const second = atm(['service', '--port', String(port)], b);
    assert.match(second.stdout, new RegExp(`already running: http://localhost:${port}/projects/bbbb2222`));
    const api = await (await fetch(`http://localhost:${port}/api/projects`)).json();
    assert.match(api.generated_at, /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/);
    assert.deepEqual(
      api.projects.map((p) => [p.id, p.name, p.path, p.missing, p.summary.total]),
      [
        ['abcd1234', 'Serve', a, false, 0],
        ['bbbb2222', 'Second', b, false, 0],
      ],
    );
    assert.equal((await v1Tasks(port, 'bbbb2222')).meta.project, 'Second');
    atm(['service', 'stop'], a);
  });

  test('/api/projects summarizes each project by status kind; skipped tasks count as neither done nor open', async () => {
    const atmHome = home();
    const env = { ATM_HOME: atmHome, ATM_NOW: '2026-03-15T12:00:00Z' };
    const atm = (args, cwd) => runAtm(args, cwd, env);
    const task = (id, status, extra = {}) => ({
      id,
      name: id,
      type: 'feature',
      status,
      ...extra,
    });
    const root = project({
      meta: { id: 'abcd1234', project: 'Summary' },
      tasks: [
        task('T-1', 'done', { completed_at: '2026-03-15T10:00:00Z' }),
        task('T-2', 'done', { completed_at: '2026-03-13T10:00:00Z' }),
        task('T-3', 'skipped', { updated_at: '2026-03-14T09:00:00Z' }),
        task('T-4', 'done', { completed_at: '2026-02-01T10:00:00Z' }),
        task('T-5', 'in_review', {
          review_requested_at: '2026-03-15T09:00:00Z',
        }),
        task('T-6', 'blocked', {
          waiting_on: 'user',
          questions: ['?'],
          blocked_at: '2026-03-15T11:00:00Z',
        }),
        task('T-7', 'todo'),
        // Blocked on an agent: open, but it doesn't need the user
        task('T-8', 'blocked', { waiting_on: 'agent', questions: ['?'] }),
      ],
    });
    const card = (id) => ({
      id,
      name: id,
      type: 'feature',
      sprint: null,
      priority: 'P2',
      labels: [],
    });
    const skippedOnly = project({
      meta: { id: 'eeee5555', project: 'Skipped' },
      tasks: [task('T-1', 'skipped')],
    });
    const gone = project({
      meta: { id: 'ffff6666', project: 'Gone' },
      tasks: [],
    });
    const port = ports();
    for (const p of [root, skippedOnly, gone]) assert.equal(atm(['workspace', 'add-project'], p).code, 0);
    removeDir(gone);
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const url = `http://localhost:${port}/api/projects`;
    const first = await fetch(url);
    const byId = Object.fromEntries((await first.json()).projects.map((p) => [p.id, p]));
    // The overview's Progress tab (ATM-722), checked on its own: its burndown has a point a day, from the first task's
    // (1 February, day 20485 since 1970) to today. Its total leaves the skipped task out; no pace, so no forecast
    const { progress, ...rest } = byId.abcd1234.summary;
    const day = (iso) => Math.floor(Date.parse(iso) / 86_400_000);
    assert.deepEqual([progress.done, progress.total, progress.open_releases, progress.forecast], [3, 7, [], null]);
    assert.deepEqual(progress.done_days, [
      [day('2026-02-01'), 1],
      [day('2026-03-13'), 1],
      [day('2026-03-15'), 1],
    ]);
    assert.deepEqual(progress.burndown[0], [day('2026-02-01'), 7, 6]);
    assert.deepEqual(progress.burndown.at(-1), [day('2026-03-15'), 7, 4]);
    assert.equal(progress.burndown.length, day('2026-03-15') - day('2026-02-01') + 1);
    assert.deepEqual(rest, {
      total: 8,
      done: 3,
      skipped: 1,
      percent: 43,
      active_sprint: null,
      recent_sprints: null,
      agents_working: 0,
      working: [],
      next: [{ id: 'T-7', name: 'T-7' }],
      last_done: {
        id: 'T-1',
        name: 'T-1',
        completed_at: '2026-03-15T10:00:00Z',
      },
      // No code reviews in this project (ATM-606: reviews.rs's tests count them)
      needs_you: {
        review: 1,
        blocked_on_user: 1,
        together: 0,
        code_reviews: 0,
      },
      // By Settings' scope (ATM-1094): no active sprint, so both are every task's
      needs_you_by_scope: {
        all: { review: 1, blocked_on_user: 1, together: 0, code_reviews: 0 },
        active_sprint: { review: 1, blocked_on_user: 1, together: 0, code_reviews: 0 },
      },
      needs_you_tasks: [
        { id: 'T-5', name: 'T-5', reason: 'review' },
        { id: 'T-6', name: 'T-6', reason: 'blocked' },
      ],
      needs_you_reviews: [],
      git: { branch: 'main', pr: null },
      description: null,
      // No meta.key (ATM-754)
      key: null,
      last_activity: '2026-03-15T11:00:00Z',
      completions_14d: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1],
      // The All projects board (T-257): T-7 ready; T-5 waits for a review; T-6 blocked on the user before T-8 on an
      // agent; T-1 the only one finished in the last 24 hours
      board: {
        todo: { count: 1, cards: [card('T-7')] },
        active: { count: 0, cards: [] },
        review: {
          count: 1,
          cards: [{ ...card('T-5'), since: '2026-03-15T09:00:00Z' }],
        },
        blocked: {
          count: 2,
          cards: [
            {
              ...card('T-6'),
              since: '2026-03-15T11:00:00Z',
              waiting_on: 'user',
              questions: 1,
            },
            { ...card('T-8'), since: null, waiting_on: 'agent', questions: 1 },
          ],
        },
        done: {
          count: 1,
          cards: [{ ...card('T-1'), completed_at: '2026-03-15T10:00:00Z' }],
        },
      },
      // No sprints, so no active sprint's board (T-340)
      board_active_sprint: null,
      // The card's line (T-255): no creation times, no work recorded
      stats: { started: null, tasks: 8, agent_minutes: 0 },
      // No inbox yet (ATM-761)
      inbox: { open: 0, questions: 0 },
    });
    assert.deepEqual(
      [byId.eeee5555.summary.percent, byId.eeee5555.summary.recent_sprints, byId.eeee5555.summary.last_activity],
      [100, null, null],
    );
    assert.deepEqual([byId.ffff6666.missing, byId.ffff6666.summary], [true, null]);

    // A claim (an agent at work) changes the summary and the ETag
    const etag = first.headers.get('etag');
    assert.equal((await fetch(url, { headers: { 'If-None-Match': etag } })).status, 304);
    assert.equal(atm(['task', 'state', 'T-7', 'in_progress', '--agent', 'claude:test'], root).code, 0);
    const changed = await fetch(url, { headers: { 'If-None-Match': etag } });
    assert.equal(changed.status, 200);
    const summary = (await changed.json()).projects.find((p) => p.id === 'abcd1234').summary;
    assert.deepEqual([summary.agents_working, summary.last_activity], [1, '2026-03-15T12:00:00Z']);
    // What the agent works on, by name; nothing is left to take next
    // (the branch HEAD names, as the project card's: the test repository has no commit yet, but HEAD is main, T-385)
    assert.deepEqual(summary.working, [{ task: 'T-7', name: 'T-7', agent: 'claude:test', branch: 'main' }]);
    assert.deepEqual(summary.next, []);
    // An item noted in the inbox (ATM-761) is a new version too: its count is the Inbox item's badge
    const before = changed.headers.get('etag');
    assert.equal(runAtm(['inbox', 'add', 'Later'], root, { ...env, ATM_AGENT: 'Ana' }).code, 0);
    const noted = await fetch(url, { headers: { 'If-None-Match': before } });
    assert.equal(noted.status, 200);
    assert.deepEqual((await noted.json()).projects.find((p) => p.id === 'abcd1234').summary.inbox, {
      open: 1,
      questions: 0,
    });
    atm(['service', 'stop'], root);
  });

  test('working, next and last_done: the next two by the loop rule; names capped at 80 characters', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const long = 'A very long task name '.repeat(6);
    const task = (id, status, extra = {}) => ({
      id,
      name: id,
      type: 'feature',
      status,
      ...extra,
    });
    const root = project({
      meta: { id: 'cccc3333', project: 'Next' },
      tasks: [
        task('T-1', 'todo', { priority: 'P3' }),
        task('T-2', 'todo'),
        task('T-3', 'todo', { priority: 'P0', name: long }),
        task('T-4', 'todo', { dependencies: ['T-5'] }),
        task('T-5', 'todo', { priority: 'P0', with: 'user' }),
        task('T-6', 'done', { completed_at: '2026-03-02T10:00:00Z' }),
        task('T-7', 'done', { completed_at: '2026-03-01T10:00:00Z' }),
      ],
    });
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const api = await (await fetch(`http://localhost:${port}/api/projects`)).json();
    const summary = api.projects.find((p) => p.id === 'cccc3333').summary;
    // P0 before P2 before P3; T-4 waits on T-5, which is done together with the user, so not next for an agent
    assert.deepEqual(
      summary.next.map((t) => t.id),
      ['T-3', 'T-2'],
    );
    assert.equal(summary.next[0].name.length, 80);
    assert.ok(summary.next[0].name.endsWith('…'));
    assert.deepEqual(summary.last_done, {
      id: 'T-6',
      name: 'T-6',
      completed_at: '2026-03-02T10:00:00Z',
    });
    atm(['service', 'stop'], root);
  });

  test("stats: started, tasks and agent time, archived tasks included; a symlinked archive isn't read (T-255)", async () => {
    const atmHome = home();
    const env = { ATM_HOME: atmHome, ATM_NOW: '2026-03-15T12:00:00Z' };
    const atm = (args, cwd) => runAtm(args, cwd, env);
    const task = (id, status, extra = {}) => ({
      id,
      name: id,
      type: 'feature',
      status,
      ...extra,
    });
    const tasks = [
      // claude:x on two tasks at once, 10:00–11:00 (until the review request) and 10:30–11:30: 90 minutes
      task('A', 'done', {
        created_at: '2026-03-01T09:00:00Z',
        started_by: 'claude:x',
        started_at: '2026-03-10T10:00:00Z',
        review_requested_at: '2026-03-10T11:00:00Z',
        completed_at: '2026-03-10T12:00:00Z',
      }),
      task('B', 'done', {
        started_by: 'claude:x',
        started_at: '2026-03-10T10:30:00Z',
        completed_at: '2026-03-10T11:30:00Z',
      }),
      // A person's work isn't agent time
      task('C', 'done', {
        started_by: 'Hakan',
        started_at: '2026-03-10T08:00:00Z',
        completed_at: '2026-03-10T09:00:00Z',
      }),
      // Nobody recorded (before v4), still at work: 11:00 until now, 60 minutes
      task('D', 'in_progress', { started_at: '2026-03-15T11:00:00Z' }),
    ];
    const archive = {
      meta: {},
      tasks: [
        // 30 minutes, and the project's first task
        task('E', 'done', {
          created_at: '2026-02-20T08:00:00Z',
          started_by: 'claude:y',
          started_at: '2026-02-20T10:00:00Z',
          completed_at: '2026-02-20T10:30:00Z',
        }),
        // Also in tasks.json: counted once, from there
        task('A', 'done', {
          started_by: 'claude:z',
          started_at: '2026-01-01T00:00:00Z',
          completed_at: '2026-01-02T00:00:00Z',
        }),
      ],
    };
    const root = project(
      { meta: { id: 'abcd1234', project: 'Stats' }, tasks },
      { '.agentic-task-manager/tasks-archive.json': archive },
    );
    const linked = project({
      meta: { id: 'eeee5555', project: 'Linked' },
      tasks: [task('L', 'todo')],
    });
    assert.equal(atm(['workspace', 'add-project'], linked).code, 0);
    const elsewhere = path.join(atmHome, 'archive.json');
    fs.writeFileSync(elsewhere, JSON.stringify(archive));
    fs.symlinkSync(elsewhere, path.join(linked, '.agentic-task-manager/tasks-archive.json'));
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const api = await (await fetch(`http://localhost:${port}/api/projects`)).json();
    const stats = (id) => api.projects.find((p) => p.id === id).summary.stats;
    assert.deepEqual(stats('abcd1234'), {
      started: '2026-02-20T08:00:00Z',
      tasks: 5,
      agent_minutes: 180,
    });
    // A task folder with a linked file is refused whole: listed without a summary, nothing read through the link
    assert.equal(api.projects.find((p) => p.id === 'eeee5555').summary, null);
    atm(['service', 'stop'], root);
  });

  test('board: to-do tasks, the ready ones in the loop’s order (10 at most), the longest running first, 30 done today at most (T-257)', async () => {
    const atmHome = home();
    const env = { ATM_HOME: atmHome, ATM_NOW: '2026-03-15T12:00:00Z' };
    const atm = (args, cwd) => runAtm(args, cwd, env);
    const task = (id, status, extra = {}) => ({
      id,
      name: id,
      type: 'feature',
      status,
      ...extra,
    });
    const ready = Array.from({ length: 12 }, (_, i) => task(`T-${String(i + 1).padStart(2, '0')}`, 'todo'));
    const done = Array.from({ length: 31 }, (_, i) =>
      task(`D-${String(i + 1).padStart(2, '0')}`, 'done', {
        completed_at: `2026-03-15T${String(Math.floor(i / 3)).padStart(2, '0')}:${String((i % 3) * 10).padStart(2, '0')}:00Z`,
      }),
    );
    const root = project({
      meta: { id: 'bbbb2222', project: 'Board' },
      tasks: [
        ...ready,
        // Waiting on a dependency: on the board after the ready ones (T-349), so not among the first 10
        task('T-20', 'todo', { dependencies: ['A'] }),
        task('A', 'in_progress', {
          started_by: 'claude:x',
          started_at: '2026-03-15T10:00:00Z',
        }),
        task('B', 'in_progress', {
          started_by: 'claude:y',
          started_at: '2026-03-15T09:00:00Z',
          labels: ['ux'],
        }),
        // Finished yesterday morning: more than 24 hours ago
        task('OLD', 'done', { completed_at: '2026-03-14T11:00:00Z' }),
        ...done,
      ],
    });
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const api = await (await fetch(`http://localhost:${port}/api/projects`)).json();
    const { board } = api.projects.find((p) => p.id === 'bbbb2222').summary;
    assert.equal(board.todo.count, 13);
    assert.deepEqual(
      board.todo.cards.map((c) => c.id),
      ['T-01', 'T-02', 'T-03', 'T-04', 'T-05', 'T-06', 'T-07', 'T-08', 'T-09', 'T-10'],
    );
    assert.deepEqual(board.active.cards, [
      {
        id: 'B',
        name: 'B',
        type: 'feature',
        sprint: null,
        priority: 'P2',
        labels: ['ux'],
        by: 'claude:y',
        since: '2026-03-15T09:00:00Z',
      },
      {
        id: 'A',
        name: 'A',
        type: 'feature',
        sprint: null,
        priority: 'P2',
        labels: [],
        by: 'claude:x',
        since: '2026-03-15T10:00:00Z',
      },
    ]);
    assert.equal(board.done.count, 31);
    assert.equal(board.done.cards.length, 30);
    assert.equal(board.done.cards[0].id, 'D-31');
    assert.ok(!board.done.cards.some((c) => c.id === 'OLD'));
    atm(['service', 'stop'], root);
  });

  test('git: the branch and the latest PR recorded on the tasks; a branch switch changes the ETag', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const task = (id, extra = {}) => ({
      id,
      name: id,
      type: 'feature',
      status: 'done',
      ...extra,
    });
    const url = (n) => `https://github.com/acme/demo/pull/${n}`;
    const root = project({
      meta: {
        id: 'dddd4444',
        project: 'Git',
        description: '  A tool for agents. '.repeat(20),
      },
      tasks: [
        task('T-1', {
          pr: { number: 3, url: url(3) },
          merged_at: '2026-03-01T10:00:00Z',
        }),
        task('T-2', { pr: { number: 5 } }),
        task('T-3', { pr: { number: 5, url: url(5) } }),
        task('T-4'),
      ],
    });
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const api = `http://localhost:${port}/api/projects`;
    const first = await fetch(api);
    const gitOf = (body) => body.projects.find((p) => p.id === 'dddd4444').summary.git;
    const body = await first.json();
    assert.deepEqual(gitOf(body), {
      branch: 'main',
      pr: { number: 5, url: url(5), state: 'open' },
    });
    // meta.description, trimmed and capped at 200 characters (T-209: the name's tooltip on the card)
    const summaryDescription = body.projects.find((p) => p.id === 'dddd4444').summary.description;
    assert.equal(summaryDescription.length, 200);
    assert.ok(summaryDescription.startsWith('A tool for agents.') && summaryDescription.endsWith('…'));
    git(['checkout', '-q', '-b', 'feature'], root);
    const switched = await fetch(api, {
      headers: { 'If-None-Match': first.headers.get('etag') },
    });
    assert.equal(switched.status, 200);
    assert.equal(gitOf(await switched.json()).branch, 'feature');
    atm(['service', 'stop'], root);
  });

  test('a project with sprints: the active sprint with its progress, recent sprints for the rings, next from the active sprint (SR-7.7)', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const task = (id, status, sprint) => ({
      id,
      name: id,
      type: 'feature',
      status,
      ...(sprint ? { sprint } : {}),
    });
    const sprints = [
      { id: 'Old', state: 'closed', end: '2026-01-01T00:00:00Z' },
      { id: 'Older', state: 'closed', end: '2025-12-01T00:00:00Z' },
      { id: 'Now', state: 'active', goal: 'Ship', due: '2026-04-01' },
      { id: 'Next', state: 'planned' },
      { id: 'Empty', state: 'planned' },
    ];
    const tasks = [
      task('T-1', 'done', 'Old'),
      task('T-2', 'done', 'Older'),
      task('T-3', 'done', 'Now'),
      task('T-4', 'skipped', 'Now'),
      task('T-5', 'todo', 'Now'),
      task('T-6', 'todo', 'Next'),
      // In the backlog, and first by ID: the loop doesn't take it while a sprint is active
      task('T-0', 'todo'),
    ];
    const root = project({
      meta: { id: 'sprinted', project: 'sprinted', sprints },
      tasks,
    });
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const api = await (await fetch(`http://localhost:${port}/api/projects`)).json();
    const summary = api.projects.find((p) => p.id === 'sprinted').summary;
    // Its days to the due date by the project's day (ATM-720), negative: it is overdue by now; and when it passed
    const { days_left: daysLeft, due_end: dueEnd, ...active } = summary.active_sprint;
    assert.deepEqual(active, {
      id: 'Now',
      state: 'active',
      due: '2026-04-01',
      release: null,
      done: 1,
      total: 2,
      percent: 50,
      goal: 'Ship',
    });
    assert.ok(Number.isInteger(daysLeft) && daysLeft < 0, String(daysLeft));
    assert.match(dueEnd, /^2026-04-0[12]T\d\d:59:59Z$/);
    // The open ones with tasks (Now, Next; Empty has none), filled up to four with the latest closed, in the project's order
    assert.deepEqual(
      summary.recent_sprints.map((s) => [s.id, s.state, s.done, s.total]),
      [
        ['Old', 'closed', 1, 1],
        ['Older', 'closed', 1, 1],
        ['Now', 'active', 1, 2],
        ['Next', 'planned', 0, 1],
      ],
    );
    assert.deepEqual(
      summary.next.map((n) => n.id),
      ['T-5'],
    );
    atm(['service', 'stop'], root);
  });

  test('a project logo: served at p/<id>/logo with its type, listed in api/projects; none, outside or too large is 404', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"/>';
    const withLogo = project(
      {
        meta: { id: 'logo0001', project: 'Set', logo: 'brand/mark.svg' },
        tasks: [],
      },
      { 'brand/mark.svg': svg },
    );
    const found = project({ meta: { id: 'logo0002', project: 'Found' }, tasks: [] }, { '.github/logo.png': 'png' });
    const none = project({
      meta: { id: 'logo0003', project: 'None' },
      tasks: [],
    });
    const elsewhere = tempDir('atm-elsewhere-');
    cleanups.push(() => removeDir(elsewhere));
    fs.writeFileSync(path.join(elsewhere, 'logo.svg'), svg);
    const outside = project({
      meta: {
        id: 'logo0004',
        project: 'Outside',
        logo: path.join(elsewhere, 'logo.svg'),
      },
      tasks: [],
    });
    const big = project(
      { meta: { id: 'logo0005', project: 'Big' }, tasks: [] },
      { 'logo.png': 'x'.repeat(513 * 1024) },
    );
    for (const p of [withLogo, found, none, outside, big]) assert.equal(atm(['workspace', 'add-project'], p).code, 0);
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], withLogo).code, 0);
    const base = `http://localhost:${port}`;

    const api = await (await fetch(`${base}/api/projects`)).json();
    assert.deepEqual(Object.fromEntries(api.projects.map((p) => [p.id, p.logo])), {
      logo0001: 'p/logo0001/logo',
      logo0002: 'p/logo0002/logo',
      logo0003: null,
      logo0004: null,
      logo0005: null,
    });

    const logo = await fetch(`${base}/p/logo0001/logo`);
    assert.equal(logo.status, 200);
    assert.equal(logo.headers.get('content-type'), 'image/svg+xml');
    assert.equal(logo.headers.get('cache-control'), 'no-cache');
    assert.match(logo.headers.get('content-security-policy'), /default-src 'none'.*sandbox/);
    assert.equal(await logo.text(), svg);
    const again = await fetch(`${base}/p/logo0001/logo`, {
      headers: { 'If-None-Match': logo.headers.get('etag') },
    });
    assert.equal(again.status, 304);
    assert.equal((await fetch(`${base}/p/logo0002/logo`)).headers.get('content-type'), 'image/png');
    for (const id of ['logo0003', 'logo0004', 'logo0005']) {
      const r = await fetch(`${base}/p/${id}/logo`);
      assert.deepEqual([id, r.status, (await r.json()).error], [id, 404, 'no logo']);
    }

    // A logo added later changes the ETag of api/projects
    const etag = (await fetch(`${base}/api/projects`)).headers.get('etag');
    fs.writeFileSync(path.join(none, 'logo.svg'), svg);
    const changed = await fetch(`${base}/api/projects`, {
      headers: { 'If-None-Match': etag },
    });
    assert.equal(changed.status, 200);
    assert.equal((await changed.json()).projects.find((p) => p.id === 'logo0003').logo, 'p/logo0003/logo');
    atm(['service', 'stop'], withLogo);
  });

  test("a project's files for the document viewer: documents and files, read-only, with their checks (T-392)", async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project(
      { meta: { id: 'docs0001', project: 'Docs' }, tasks: [] },
      {
        'docs/x.md': '# The design\n\nBody.\n',
        'src/app.ts': 'export const a = `x`;\n',
        '.gitignore': 'secrets/\n',
        'secrets/creds.json': '{"token": "nope"}',
        '.env': 'TOKEN=nope',
        'certs/server.pem': 'nope',
        'big.md': 'x'.repeat(1_000_001),
      },
    );
    const png = Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), Buffer.alloc(16)]);
    fs.mkdirSync(path.join(root, 'img'));
    fs.writeFileSync(path.join(root, 'img/a.png'), png);
    git(['add', 'docs/x.md'], root);
    git(['commit', '-q', '-m', 'docs'], root);
    const head = git(['rev-parse', 'HEAD'], root).trim();
    // A folder that is a symlink to outside the project: nothing under it is read
    const elsewhere = tempDir('atm-elsewhere-');
    cleanups.push(() => removeDir(elsewhere));
    fs.writeFileSync(path.join(elsewhere, 'outside.md'), '# outside');
    fs.symlinkSync(elsewhere, path.join(root, 'linked'));
    assert.equal(atm(['workspace', 'add-project'], root).code, 0);
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const base = `http://localhost:${port}/api/v1/projects/docs0001`;
    const get = (route, file, headers = {}) => fetch(`${base}/${route}?path=${encodeURIComponent(file)}`, { headers });

    // A Markdown document as it is; tracked, at the current commit
    const doc = await get('documents', 'docs/x.md');
    assert.equal(doc.status, 200);
    const body = await doc.json();
    assert.deepEqual(
      [body.kind, body.document, body.line_offset, body.lines, body.tracked, body.commit],
      ['markdown', '# The design\n\nBody.\n', 0, 3, true, head],
    );
    // Unchanged: a 304 without reading it again; changed: a new ETag
    const again = await get('documents', 'docs/x.md', {
      'If-None-Match': doc.headers.get('etag'),
    });
    assert.equal(again.status, 304);
    // ATM-671 (audit H5): a read another site's page sends is refused before anything runs; atm's own page's is not
    for (const [headers, status] of [
      [{ 'Sec-Fetch-Site': 'cross-site' }, 403],
      [{ Origin: 'https://evil.example' }, 403],
      [{ Origin: 'null' }, 403],
      [{ 'Sec-Fetch-Site': 'same-origin' }, 200],
      [{ Origin: `http://localhost:${port}` }, 200],
      [{ Origin: 'http://localhost:5173' }, 200],
    ]) {
      assert.equal((await get('documents', 'docs/x.md', headers)).status, status, JSON.stringify(headers));
    }
    // The page itself may be opened from another site, and its assets loaded
    assert.equal(
      (
        await fetch(`http://localhost:${port}/`, {
          headers: { 'Sec-Fetch-Site': 'cross-site' },
        })
      ).status,
      200,
    );
    fs.writeFileSync(path.join(root, 'docs/x.md'), '# Changed\n');
    const changed = await get('documents', 'docs/x.md', {
      'If-None-Match': doc.headers.get('etag'),
    });
    assert.equal(changed.status, 200);

    // Code in a fence of its language, untracked
    const code = await (await get('documents', 'src/app.ts')).json();
    assert.deepEqual(
      [code.kind, code.language, code.document, code.line_offset, code.tracked],
      ['code', 'ts', '```ts\nexport const a = `x`;\n```\n', 1, false],
    );

    // A hidden file is shown (CR-3), but not git's or atm's own, an environment file or one git ignores (below)
    const hidden = await get('documents', '.gitignore');
    assert.equal(hidden.status, 200);
    assert.match((await hidden.json()).document, /secrets\//);

    // An image: a Markdown image in documents, its bytes from files, sandboxed and never sniffed
    assert.equal((await (await get('documents', 'img/a.png')).json()).document, '![a.png](a.png)\n');
    const image = await get('files', 'img/a.png');
    assert.equal(image.status, 200);
    assert.equal(image.headers.get('content-type'), 'image/png');
    assert.equal(image.headers.get('x-content-type-options'), 'nosniff');
    assert.equal(image.headers.get('cross-origin-resource-policy'), 'same-origin');
    assert.match(image.headers.get('content-security-policy'), /default-src 'none'.*sandbox/);
    assert.deepEqual(Buffer.from(await image.arrayBuffer()), png);
    assert.equal(
      (
        await get('files', 'img/a.png', {
          'If-None-Match': image.headers.get('etag'),
        })
      ).status,
      304,
    );
    // files serves images only
    assert.equal((await get('files', 'docs/x.md')).status, 403);

    // Refused, with what the viewer says: missing 404, not shown 403, too large 413, a bad path 400
    const refusals = [
      ['nothing/here.md', 404],
      ['linked/outside.md', 404],
      ['secrets/creds.json', 403],
      ['.env', 403],
      ['.agentic-task-manager/tasks.json', 403],
      ['.git/config', 403],
      ['certs/server.pem', 403],
      ['big.md', 413],
      ['../outside.md', 400],
      ['/etc/passwd', 400],
      ['docs/../docs/x.md', 400],
    ];
    for (const [file, status] of refusals) {
      const r = await get('documents', file);
      assert.deepEqual([file, r.status], [file, status]);
      const answer = await r.json();
      assert.ok(answer.error && !answer.document, file);
    }
    // No path: for documents the listing (ATM-765, the next test); for files a bad path
    assert.equal((await get('files', '')).status, 400);
    assert.equal((await fetch(`http://localhost:${port}/api/v1/projects/nope/documents?path=docs/x.md`)).status, 404);
    // Read-only, like every route
    assert.equal((await fetch(`${base}/documents?path=docs/x.md`, { method: 'POST' })).status, 405);
    atm(['service', 'stop'], root);
  });

  test("a project's documents' listing (ATM-765): its Markdown files git has, read-only, tagged, refused from other sites", async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project(
      { meta: { id: 'list0001', project: 'Listing' }, tasks: [] },
      {
        'README.md': '# Read me\n',
        'docs/design.md': '# The design\n\nBody.\n',
        'docs/notes.markdown': 'No heading here.\n',
        'src/app.ts': 'export const a = 1;\n',
        '.gitignore': 'secrets/\n',
        'secrets/hidden.md': '# Ignored\n',
      },
    );
    git(['add', 'README.md', 'docs/design.md', '.gitignore'], root);
    git(['commit', '-q', '-m', 'docs'], root);
    // A folder that is a symlink to outside the project: nothing under it is listed
    const elsewhere = tempDir('atm-elsewhere-');
    cleanups.push(() => removeDir(elsewhere));
    fs.writeFileSync(path.join(elsewhere, 'outside.md'), '# outside');
    fs.symlinkSync(elsewhere, path.join(root, 'linked'));
    assert.equal(atm(['workspace', 'add-project'], root).code, 0);
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const v1 = `http://localhost:${port}/api/v1/projects/list0001/documents`;
    const v2 = `http://localhost:${port}/api/v2/workspaces/default/projects/list0001/documents`;

    // The Markdown files git has, tracked or new; not the ignored one, nor one through the symlink, nor code
    const first = await fetch(v1);
    assert.equal(first.status, 200);
    assert.match(first.headers.get('content-type'), /application\/json/);
    const listing = await first.json();
    const shown = Object.fromEntries(listing.documents.map((d) => [d.path, [d.title, d.tracked]]));
    assert.deepEqual(shown, {
      'README.md': ['Read me', true],
      'docs/design.md': ['The design', true],
      'docs/notes.markdown': [shown['docs/notes.markdown']?.[0] ?? null, false],
    });
    assert.deepEqual([listing.submodules, listing.more], [[], 0]);
    // v2's route is the same listing
    const fromV2 = await (await fetch(v2)).json();
    assert.deepEqual(fromV2.documents, listing.documents);

    // Unchanged: a 304; a new document: the listing again
    const tag = first.headers.get('etag');
    assert.ok(tag);
    assert.equal((await fetch(v1, { headers: { 'If-None-Match': tag } })).status, 304);
    fs.writeFileSync(path.join(root, 'docs/later.md'), '# Later\n');
    const changed = await fetch(v1, { headers: { 'If-None-Match': tag } });
    assert.equal(changed.status, 200);
    assert.ok((await changed.json()).documents.some((d) => d.path === 'docs/later.md'));

    // A query names some, by title or path; one too long is refused
    const found = await (await fetch(`${v1}?q=design`)).json();
    assert.deepEqual(
      found.documents.map((d) => d.path),
      ['docs/design.md'],
    );
    assert.equal((await fetch(`${v1}?q=${'x'.repeat(201)}`)).status, 400);

    // ATM-671's rule: a read another site's page sends is refused; atm's own page's is not
    for (const [headers, status] of [
      [{ 'Sec-Fetch-Site': 'cross-site' }, 403],
      [{ Origin: 'https://evil.example' }, 403],
      [{ 'Sec-Fetch-Site': 'same-origin' }, 200],
    ]) {
      assert.equal((await fetch(v1, { headers })).status, status, JSON.stringify(headers));
    }
    // Registered projects only; read-only
    assert.equal((await fetch(`http://localhost:${port}/api/v1/projects/nope/documents`)).status, 404);
    assert.equal((await fetch(v1, { method: 'POST' })).status, 405);
    atm(['service', 'stop'], root);
  });

  test('files in a git submodule: its own ignore rules decide, and the document names its repository (T-408)', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    // The submodule's repository: a README, a file its own .gitignore ignores, a key file, a nested folder
    const lib = tempDir('atm-sublib-');
    cleanups.push(() => removeDir(lib));
    const id = ['-c', 'user.name=Test', '-c', 'user.email=test@example.com'];
    git(['init', '-q'], lib);
    fs.mkdirSync(path.join(lib, 'docs'));
    fs.writeFileSync(path.join(lib, 'README.md'), '# The library\n');
    fs.writeFileSync(path.join(lib, 'docs/guide.md'), '# Guide\n');
    fs.writeFileSync(path.join(lib, '.gitignore'), 'local.md\n');
    git(['add', '.'], lib);
    git([...id, 'commit', '-q', '-m', 'lib'], lib);
    git(['remote', 'add', 'origin', 'git@github.com:acme/lib.git'], lib);
    const root = project({ meta: { id: 'subm0001', project: 'Sub' }, tasks: [] }, { 'docs/x.md': '# Top\n' });
    git(['-c', 'protocol.file.allow=always', 'submodule', 'add', '-q', lib, 'vendor/lib'], root);
    git([...id, 'commit', '-q', '-m', 'the submodule'], root);
    const sub = path.join(root, 'vendor/lib');
    git(['remote', 'set-url', 'origin', 'git@github.com:acme/lib.git'], sub);
    const subHead = git(['rev-parse', 'HEAD'], sub);
    fs.writeFileSync(path.join(sub, 'local.md'), '# Ignored by the submodule\n');
    fs.writeFileSync(path.join(sub, 'new.md'), '# Not committed yet\n');
    fs.writeFileSync(path.join(sub, 'id_rsa'), 'nope');
    assert.equal(atm(['workspace', 'add-project'], root).code, 0);
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const get = (file) =>
      fetch(`http://localhost:${port}/api/v1/projects/subm0001/documents?path=${encodeURIComponent(file)}`);

    // A file in the submodule opens, tracked by the submodule, at its commit, in its repository
    const readme = await get('vendor/lib/README.md');
    assert.equal(readme.status, 200);
    const body = await readme.json();
    assert.equal(body.tracked, true);
    assert.deepEqual(body.submodule, {
      path: 'vendor/lib',
      commit: subHead,
      repository: 'https://github.com/acme/lib',
    });
    assert.equal((await (await get('vendor/lib/docs/guide.md')).json()).document, '# Guide\n');
    // One the submodule hasn't committed opens too, untracked
    assert.equal((await (await get('vendor/lib/new.md')).json()).tracked, false);
    // The submodule's .gitignore hides a file; a key file stays refused
    assert.equal((await get('vendor/lib/local.md')).status, 403);
    assert.equal((await get('vendor/lib/id_rsa')).status, 403);
    // A file of the project itself: no submodule
    assert.equal((await (await get('docs/x.md')).json()).submodule, null);
    atm(['service', 'stop'], root);
  });

  test('tasks and /api/projects have ETags; a poll with one gets 304 until something changes', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project();
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const url = `http://localhost:${port}/api/v1/projects/abcd1234/tasks`;
    const first = await fetch(url);
    const etag = first.headers.get('etag');
    assert.match(etag, /^"[0-9a-f]+"$/);
    const unchanged = await fetch(url, { headers: { 'If-None-Match': etag } });
    assert.equal(unchanged.status, 304);
    assert.equal(unchanged.headers.get('etag'), etag);
    const apiUrl = `http://localhost:${port}/api/projects`;
    const apiEtag = (await fetch(apiUrl)).headers.get('etag');
    assert.equal((await fetch(apiUrl, { headers: { 'If-None-Match': apiEtag } })).status, 304);
    // An atm change right away (same second): new ETags and the new content
    assert.equal(atm(['task', 'add', '--name', 'New', '--type', 'feature'], root).code, 0);
    const changed = await fetch(url, { headers: { 'If-None-Match': etag } });
    assert.equal(changed.status, 200);
    assert.notEqual(changed.headers.get('etag'), etag);
    assert.equal((await changed.json()).tasks.length, 1);
    assert.equal((await fetch(apiUrl, { headers: { 'If-None-Match': apiEtag } })).status, 200);
    // Not for the dashboard
    assert.equal((await fetch(`http://localhost:${port}/`)).headers.get('etag'), null);
    atm(['service', 'stop'], root);
  });

  test('a detached HEAD is one branch everywhere: the claim, the project card and the worktree list (T-385)', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = makeProject({
      commit: true,
      files: {
        '.agentic-task-manager/tasks.json': {
          meta: { id: 'dddd1234', project: 'Detached' },
          tasks: [{ id: 'T-1', name: 'One', type: 'feature', status: 'todo' }],
        },
      },
    });
    const linked = tempDir('atm-worktree-');
    cleanups.push(
      () => removeDir(root),
      () => removeDir(linked),
    );
    git(['checkout', '-q', '--detach'], root);
    git(['worktree', 'add', '-q', '--detach', linked], root);
    const short = git(['rev-parse', '--short=7', 'HEAD'], root).trim();
    // A claim in each worktree records the short SHA, not `HEAD`
    assert.equal(atm(['task', 'state', 'T-1', 'in_progress', '--agent', 'claude:main'], root).code, 0);
    const claims = JSON.parse(atm(['claim', 'list', '--json'], root).stdout);
    assert.deepEqual(
      claims.map((c) => c.branch),
      [short],
    );
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const api = await (await fetch(`http://localhost:${port}/api/projects`)).json();
    const [project] = api.projects;
    assert.equal(project.summary.git.branch, short);
    assert.deepEqual(
      project.worktrees.map((w) => w.branch),
      [short, short],
    );
    assert.deepEqual(
      project.summary.working.map((w) => w.branch),
      [short],
    );
    atm(['service', 'stop'], root);
  });

  test("a project's git worktrees: listed, their changed tasks in worktrees.json, their claims in claims.json", async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const task = (id) => ({ id, name: id, type: 'feature', status: 'todo' });
    const root = makeProject({
      commit: true,
      files: {
        '.agentic-task-manager/tasks.json': {
          meta: { id: 'abcd1234', project: 'Trees' },
          tasks: [task('T-1'), task('T-2')],
        },
      },
    });
    const linked = tempDir('atm-worktree-');
    cleanups.push(
      () => removeDir(root),
      () => removeDir(linked),
    );
    git(['worktree', 'add', '-q', linked, '-b', 'agent-2'], root);
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const base = `http://localhost:${port}`;
    const api = await (await fetch(`${base}/api/projects`)).json();
    assert.deepEqual(api.projects[0].worktrees, [
      { path: root, branch: 'main', main: true },
      { path: linked, branch: 'agent-2', main: false },
    ]);
    const before = await fetch(`${base}/p/abcd1234/worktrees.json`);
    const etag = before.headers.get('etag');
    assert.deepEqual((await before.json()).worktrees[1].tasks, []); // nothing differs yet

    // An agent starts T-1 in the linked worktree: only that worktree's tasks.json says so, but the main project's
    // claims.json (from the shared claims store) and worktrees.json both show it
    assert.equal(atm(['task', 'state', 'T-1', 'in_progress', '--agent', 'claude:tree'], linked).code, 0);
    const after = await fetch(`${base}/p/abcd1234/worktrees.json`, {
      headers: { 'If-None-Match': etag },
    });
    assert.equal(after.status, 200);
    const afterTrees = (await after.json()).worktrees;
    const changed = afterTrees[1].tasks;
    assert.deepEqual(
      changed.map((v) => [v.task.id, v.task.status, v.derived.kind]),
      [['T-1', 'in_progress', 'active']],
    );
    // Which copy the board shows is atm's (ATM-724): the linked one's T-1 got further, by the merge driver's ranking
    assert.deepEqual(afterTrees[1].shown, ['T-1']);
    assert.equal(afterTrees[0].shown, undefined);
    // A copy's derived values are worked out in its own worktree (§11.10 A, T-387): there T-2 now waits for T-1,
    // which is in progress there
    assert.equal(atm(['task', 'edit', 'T-2', '--add-dep', 'T-1'], linked).code, 0);
    const copiesTree = (await (await fetch(`${base}/p/abcd1234/worktrees.json`)).json()).worktrees[1];
    const copies = copiesTree.tasks;
    const t2 = copies.find((v) => v.task.id === 'T-2');
    assert.deepEqual([t2.derived.kind, t2.derived.ready, t2.derived.waiting_for], ['todo', false, ['T-1']]);
    // T-2's copy differs but got no further than main's (to do in both): main's is shown
    assert.deepEqual(copiesTree.shown, ['T-1']);
    const claims = await (await fetch(`${base}/p/abcd1234/claims.json`)).json();
    assert.deepEqual(
      claims.claims.map((c) => [c.task, c.agent, c.branch]),
      [['T-1', 'claude:tree', 'agent-2']],
    );
    // The tasks route shows each task from where it got furthest, saying so (ATM-1242): T-1 as the linked one has it
    const served = await (await fetch(`${base}/api/v1/projects/abcd1234/tasks`)).json();
    assert.deepEqual(
      served.tasks.map((v) => [v.task.id, v.task.status, v.derived.from_worktree ?? null]),
      [
        ['T-1', 'in_progress', 'agent-2'],
        ['T-2', 'todo', null],
      ],
    );

    // T-1 is blocked in the linked worktree and answered in the main one (T-204): the linked worktree's blocked copy
    // is stale until atm runs there, so it isn't listed (it would outrank the answer on the board)
    const block = ['task', 'state', 'T-1', 'blocked', '--agent', 'claude:tree', '--on', 'user', '--question', 'Which?'];
    assert.equal(atm(block, linked).code, 0);
    const blocked = (await (await fetch(`${base}/p/abcd1234/worktrees.json`)).json()).worktrees[1].tasks;
    assert.deepEqual(
      blocked.map((v) => [v.task.id, v.task.status, v.derived.waiting_on ?? null]),
      [
        ['T-1', 'blocked', 'user'],
        ['T-2', 'todo', null],
      ],
    );
    assert.equal(atm(['task', 'state', 'T-1', 'todo', '--answer', 'This one'], root).code, 0);
    const leftTree = (await (await fetch(`${base}/p/abcd1234/worktrees.json`)).json()).worktrees[1];
    assert.deepEqual(
      leftTree.tasks.map((v) => v.task.id),
      ['T-2'],
    );
    assert.deepEqual(leftTree.shown, []);
    atm(['service', 'stop'], root);
  });

  test('a registered project has its v1 tasks, claims.json and worktrees.json; no task file is served; the rest is 404 or 405', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project(TASKS, {
      '.agentic-task-manager/secret.json': { secret: true },
      '.agentic-task-manager/tasks-archive.json': { meta: {}, tasks: [] },
    });
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const get = async (p, init) => {
      const r = await fetch(`http://localhost:${port}${p}`, init);
      return [r.status, (await r.json()).error];
    };
    assert.deepEqual(await get('/api/v1/projects/ffff0000/tasks'), [404, 'unknown project']);
    assert.deepEqual(await get('/p/ffff0000/claims.json'), [404, 'unknown project']);
    assert.deepEqual(await get('/p/abcd1234/secret.json'), [404, 'not found']);
    // The task files themselves only through atm-lib: the v1 route (T-374)
    assert.deepEqual(await get('/p/abcd1234/tasks.json'), [404, 'not found']);
    assert.deepEqual(await get('/p/abcd1234/tasks-archive.json'), [404, 'not found']);
    assert.equal((await fetch(`http://localhost:${port}/api/v1/projects/abcd1234/tasks`)).status, 200);
    assert.equal((await fetch(`http://localhost:${port}/p/abcd1234/claims.json`)).status, 200);
    assert.equal((await fetch(`http://localhost:${port}/p/abcd1234/worktrees.json`)).status, 200);
    assert.deepEqual(await get('/p/abcd1234/tasks.json/x'), [404, 'not found']);
    assert.deepEqual(await get('/tasks.json'), [404, 'not found']);
    assert.deepEqual(await get('/tasks-dashboard.html'), [404, 'not found']);
    assert.deepEqual(await get('/p/'), [404, 'not found']);
    // Every path but a project's reviews, its tasks and their comments and the workspaces is read-only (ATM-572,
    // ATM-1182, ATM-1169, ATM-841): a POST, PUT or DELETE anywhere else is refused
    for (const method of ['POST', 'PUT', 'DELETE'])
      assert.deepEqual(await get('/api/projects', { method }), [
        405,
        'only GET and HEAD, and POST, PATCH, PUT or DELETE on reviews, tasks and their comments, the workspaces and the customization',
      ]);
    atm(['service', 'stop'], root);
  });

  test('review changes (ATM-572): REST routes, only from atm’s own page with its session token, as JSON; as the user', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project({ meta: { id: 'abcd1234', project: 'Serve' }, tasks: [] }, { 'a.txt': 'one\ntwo\n' });
    git(['add', '-A'], root);
    git(['commit', '-q', '-m', 'a.txt'], root);
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const origin = `http://localhost:${port}`;
    // The page carries this start's token; another start's page would carry another
    const page = await (await fetch(`${origin}/projects/abcd1234/list`)).text();
    const token = /<meta name="atm-session" content="([0-9a-f]{64})">/.exec(page)?.[1];
    assert.ok(token, 'the page has the session token');
    const reviews = `${origin}/api/v2/workspaces/default/projects/abcd1234/reviews`;
    const send = (method, url, body, headers = {}) =>
      fetch(url, {
        method,
        headers: {
          Origin: origin,
          'Content-Type': 'application/json',
          'X-Atm-Session': token,
          ...headers,
        },
        body: typeof body === 'string' ? body : JSON.stringify(body),
      });
    const refused = async (r) => [r.status, (await r.json()).error];
    const comments = () => JSON.parse(atm(['review', 'comments', 'CR-1', '--json'], root).stdout);

    // With the token, from the page's origin, as JSON, each route its resource: a review, a chain, a reply, the
    // reviewer's own text changed, the chain resolved, its tasks, a decision; as the user. The change: a.txt, edited
    fs.writeFileSync(path.join(root, 'a.txt'), 'one\nTWO\n');
    let r = await send('POST', reviews, {
      title: 'Look at a',
      change: { uncommitted: true },
    });
    assert.equal(r.status, 201, await r.clone().text());
    assert.equal((await r.json()).reference, 'CR-1');
    r = await send('POST', `${reviews}/CR-1/comments`, {
      path: 'a.txt',
      lines: [1, 1],
      body: 'Why one?',
    });
    assert.equal(r.status, 201, await r.clone().text());
    assert.equal((await r.json()).comment, 'c1');
    r = await send('POST', `${reviews}/CR-1/comments/c1/replies`, {
      body: 'Because.',
    });
    assert.equal(r.status, 201, await r.clone().text());
    assert.equal((await r.json()).comment, 'c2');
    r = await send('PATCH', `${reviews}/CR-1/comments/c1`, {
      body: 'Why line one?',
    });
    assert.equal(r.status, 200, await r.clone().text());
    r = await send('PATCH', `${reviews}/CR-1/comments/c1`, { resolved: true });
    assert.equal(r.status, 200, await r.clone().text());
    let [chain] = comments();
    assert.deepEqual(
      [chain.comments[0].body, chain.comments[0].resolved, chain.comments[0].replies[0].body],
      ['Why line one?', true, 'Because.'],
    );
    // As the person at the machine (the project's git name), whatever agent's environment started the server
    assert.equal(chain.comments[0].author, git(['config', 'user.name'], root).trim());
    r = await send('PUT', `${reviews}/CR-1/tasks`, { tasks: [] });
    assert.equal(r.status, 200, await r.clone().text());

    // Without the token, with another, from another site, or as a form: refused, nothing written
    const comment = { path: 'a.txt', lines: [2, 2], body: 'Not this one.' };
    const onComments = `${reviews}/CR-1/comments`;
    assert.deepEqual(await refused(await send('POST', onComments, comment, { 'X-Atm-Session': '' })), [
      403,
      "no session token, or not this server's",
    ]);
    assert.deepEqual(
      await refused(
        await send('POST', onComments, comment, {
          'X-Atm-Session': 'f'.repeat(64),
        }),
      ),
      [403, "no session token, or not this server's"],
    );
    assert.deepEqual(
      await refused(
        await send('POST', onComments, comment, {
          Origin: 'https://evil.example',
        }),
      ),
      [403, "a change comes from atm's own page"],
    );
    assert.deepEqual(
      await refused(
        await fetch(onComments, {
          method: 'POST',
          headers: {
            'Content-Type': 'application/x-www-form-urlencoded',
            Origin: origin,
            'X-Atm-Session': token,
          },
          body: 'body=Not+this+one',
        }),
      ),
      [415, 'the body is JSON'],
    );
    // No CORS: a preflight is never answered, so another site's page can't send the token's header
    const preflight = await fetch(onComments, {
      method: 'OPTIONS',
      headers: {
        Origin: 'https://evil.example',
        'Access-Control-Request-Method': 'POST',
      },
    });
    assert.equal(preflight.status, 405);
    assert.equal(preflight.headers.get('access-control-allow-origin'), null);
    // A resource no route has, a method a resource doesn't take, a field a request doesn't take (another author)
    assert.equal((await send('POST', `${reviews}/CR-1/votes`, {})).status, 404);
    assert.equal((await send('PUT', onComments, comment)).status, 405);
    assert.equal(
      (
        await send('POST', `${reviews}/CR-1/comments/c1/replies`, {
          body: 'x',
          author: 'claude:x',
        })
      ).status,
      400,
    );
    // Changing both a comment's text and its box at once, or a review to anything but closed
    assert.equal(
      (
        await send('PATCH', `${reviews}/CR-1/comments/c1`, {
          body: 'x',
          resolved: false,
        })
      ).status,
      400,
    );
    assert.equal(
      (
        await send('PATCH', `${reviews}/CR-1`, {
          status: 'approved',
          reason: 'x',
        })
      ).status,
      400,
    );
    [chain] = comments();
    assert.equal(chain.comments.flatMap((c) => [c, ...c.replies]).length, 2, 'nothing refused was written');
    // A decision goes through the review's rules: its author (here the user, who opened it) can't decide it, unless
    // the user overrides that, saying why (feedback received elsewhere), which the review records
    r = await send('POST', `${reviews}/CR-1/decisions`, {
      decision: 'approve',
    });
    assert.equal(r.status, 403, await r.clone().text());
    r = await send('POST', `${reviews}/CR-1/decisions`, {
      decision: 'approve',
      override_rules: { reason: ' ' },
    });
    assert.equal(r.status, 400, await r.clone().text());
    r = await send('POST', `${reviews}/CR-1/decisions`, {
      decision: 'approve',
      override_rules: { reason: 'Ana reviewed it on a call.' },
    });
    assert.equal(r.status, 201, await r.clone().text());
    assert.equal((await r.json()).status, 'approved');
    const record = comments().at(-1).comments[0];
    assert.match(record.body, /rules were overridden.*its author.*Ana reviewed it on a call\./);
    assert.equal(record.resolved, true);

    // Another review closed, as its author may
    r = await send('POST', reviews, {
      title: 'Look at a again',
      change: { uncommitted: true },
    });
    assert.equal(r.status, 201, await r.clone().text());
    r = await send('PATCH', `${reviews}/CR-2`, {
      status: 'closed',
      reason: 'Not needed.',
    });
    assert.equal(r.status, 200, await r.clone().text());
    assert.equal((await r.json()).status, 'closed');

    // ATM-612, ATM-1175: drafts, comments in the review shown to the user alone until they publish them
    r = await send('POST', reviews, {
      title: 'Drafted',
      change: { uncommitted: true },
    });
    assert.equal(r.status, 201, await r.clone().text());
    const drafts = `${reviews}/CR-3/drafts`;
    r = await send('POST', drafts, {
      path: 'a.txt',
      lines: [2, 2],
      body: 'Two?',
    });
    assert.equal(r.status, 201, await r.clone().text());
    assert.equal((await r.json()).id, 'c1');
    r = await send('POST', drafts, { body: 'Overall fine.' });
    assert.equal((await r.json()).id, 'c2');
    r = await send('PATCH', `${drafts}/c1`, { body: 'Why two?' });
    assert.equal(r.status, 200, await r.clone().text());
    // Removing one needs the token like any change
    assert.equal((await send('DELETE', `${drafts}/c2`, {}, { 'X-Atm-Session': '' })).status, 403);
    r = await send('DELETE', `${drafts}/c2`, {});
    assert.equal(r.status, 200, await r.clone().text());
    const listed = await (await fetch(drafts)).json();
    assert.deepEqual(
      listed.drafts.map((d) => [d.id, d.kind, d.path, d.body]),
      [['c1', 'comment', 'a.txt', 'Why two?']],
    );
    assert.equal(JSON.parse(atm(['review', 'comments', 'CR-3', '--json'], root).stdout).length, 0, 'not sent yet');
    // The review's page shows them, placed in the round shown as a comment is, apart from its chains
    const shownPage = await (await fetch(`${reviews}/CR-3`)).json();
    assert.deepEqual(shownPage.chains, []);
    assert.deepEqual(
      shownPage.drafts.map((d) => [d.id, d.placed, d.drifted]),
      [['c1', [2, 2], null]],
    );
    // Kept in the review's comments, marked as a draft
    const folders = path.join(root, '.agentic-task-manager', 'reviews');
    const kept = fs
      .readdirSync(folders)
      .map((f) => path.join(folders, f, 'comments.md'))
      .filter((f) => fs.existsSync(f))
      .map((f) => fs.readFileSync(f, 'utf8'))
      .filter((text) => text.includes('Why two?'));
    assert.equal(kept.length, 1, 'in its review’s folder');
    assert.match(kept[0], /\[draft\] /);
    // Publish comments: a comment with no words of its own sends them
    r = await send('POST', `${reviews}/CR-3/decisions`, {
      decision: 'comment',
    });
    assert.equal(r.status, 201, await r.clone().text());
    const [sent] = JSON.parse(atm(['review', 'comments', 'CR-3', '--json'], root).stdout);
    assert.deepEqual([sent.comments[0].body, sent.anchor.path], ['Why two?', 'a.txt']);
    assert.deepEqual((await (await fetch(drafts)).json()).drafts, []);
    atm(['service', 'stop'], root);
  });

  test('inbox (ATM-1182): an item added and moved through the task routes, only from atm’s own page with its session token, as JSON; as the user', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project({
      meta: { id: 'abcd1234', project: 'Serve' },
      tasks: [],
    });
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const origin = `http://localhost:${port}`;
    const page = await (await fetch(`${origin}/projects/abcd1234/inbox`)).text();
    const token = /<meta name="atm-session" content="([0-9a-f]{64})">/.exec(page)?.[1];
    assert.ok(token, 'the page has the session token');
    const tasks = `${origin}/api/v2/workspaces/default/projects/abcd1234/tasks`;
    const send = (method, url, body, headers = {}) =>
      fetch(url, {
        method,
        headers: {
          Origin: origin,
          'Content-Type': 'application/json',
          'X-Atm-Session': token,
          ...headers,
        },
        body: typeof body === 'string' ? body : JSON.stringify(body),
      });
    const refused = async (r) => [r.status, (await r.json()).error];
    const items = () => JSON.parse(atm(['inbox', 'list', '--state', 'all', '--json'], root).stdout).items;
    const status = (key) => `${tasks}/${key}/status`;

    // Added as the user at the machine: the inbox refuses an agent, whatever agent's environment started the server
    let r = await send('POST', tasks, { collection: 'inbox', text: 'Remember the sidebar' });
    assert.equal(r.status, 201, await r.clone().text());
    assert.equal((await r.json()).item.id, 'IN-1');
    assert.equal(items()[0].created_by, git(['config', 'user.name'], root).trim());
    // The inbox's items read as tasks see it
    r = await fetch(`${origin}/api/v1/projects/abcd1234/tasks?collection=inbox`);
    assert.equal(r.status, 200);
    assert.match(await r.text(), /Remember the sidebar/);
    // Discarded with why, then restored
    r = await send('PUT', status('IN-1'), { status: 'discarded', reason: 'Done already' });
    assert.equal(r.status, 200, await r.clone().text());
    assert.equal((await r.json()).item.state, 'discarded');
    r = await send('PUT', status('IN-1'), { status: 'created' });
    assert.equal(r.status, 200, await r.clone().text());
    assert.deepEqual(
      items().map((i) => [i.id, i.text, i.state]),
      [['IN-1', 'Remember the sidebar', 'created']],
    );

    // Without the token, with another, from another site, or as a form: refused, nothing written
    const note = { collection: 'inbox', text: 'Not this one' };
    assert.deepEqual(await refused(await send('POST', tasks, note, { 'X-Atm-Session': '' })), [
      403,
      "no session token, or not this server's",
    ]);
    assert.deepEqual(await refused(await send('POST', tasks, note, { 'X-Atm-Session': 'f'.repeat(64) })), [
      403,
      "no session token, or not this server's",
    ]);
    assert.deepEqual(await refused(await send('POST', tasks, note, { Origin: 'https://evil.example' })), [
      403,
      "a change comes from atm's own page",
    ]);
    assert.deepEqual(
      await refused(
        await fetch(tasks, {
          method: 'POST',
          headers: {
            'Content-Type': 'application/x-www-form-urlencoded',
            Origin: origin,
            'X-Atm-Session': token,
          },
          body: 'collection=inbox&text=Not+this+one',
        }),
      ),
      [415, 'the body is JSON'],
    );
    // A field a request doesn't take (another author), a list, a task of the tasks, a discard without why, an injection
    // (an agent's, never the page's), the inbox's old routes, a method a resource doesn't take, and v1's path, which
    // takes no change
    assert.equal((await send('POST', tasks, { ...note, created_by: 'claude:x' })).status, 400);
    assert.equal((await send('POST', tasks, ['x'])).status, 400);
    assert.equal((await send('POST', tasks, { collection: 'tasks', text: 'x' })).status, 400);
    assert.equal((await send('PUT', status('IN-1'), { status: 'discarded' })).status, 400);
    assert.equal((await send('PUT', status('IN-1'), { status: 'injected' })).status, 400);
    const inbox = `${origin}/api/v2/workspaces/default/projects/abcd1234/inbox`;
    assert.equal((await send('POST', inbox, { text: 'x' })).status, 405);
    assert.equal((await send('POST', `${inbox}/IN-1/decisions`, { decision: 'restored' })).status, 405);
    assert.equal((await send('DELETE', status('IN-1'), {})).status, 405);
    assert.equal((await send('POST', `${origin}/api/v1/projects/abcd1234/tasks`, note)).status, 405);
    // Too large a body
    assert.equal((await send('POST', tasks, { collection: 'inbox', text: 'x'.repeat(1_100_000) })).status, 413);
    assert.equal(items().length, 1, 'nothing refused was written');
    atm(['service', 'stop'], root);
  });

  test('a task’s conversation (ATM-1169): commented and resolved only from atm’s own page with its session token, as JSON; as the user', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project({
      meta: { id: 'abcd1234', project: 'Serve' },
      tasks: [{ id: 'T-1', name: 'One', status: 'todo' }],
    });
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const origin = `http://localhost:${port}`;
    const page = await (await fetch(`${origin}/projects/abcd1234/list`)).text();
    const token = /<meta name="atm-session" content="([0-9a-f]{64})">/.exec(page)?.[1];
    assert.ok(token, 'the page has the session token');
    const comments = `${origin}/api/v2/workspaces/default/projects/abcd1234/tasks/T-1/comments`;
    const send = (method, url, body, headers = {}) =>
      fetch(url, {
        method,
        headers: { Origin: origin, 'Content-Type': 'application/json', 'X-Atm-Session': token, ...headers },
        body: typeof body === 'string' ? body : JSON.stringify(body),
      });
    const stored = () => JSON.parse(atm(['task', 'details', 'T-1', '--json'], root).stdout);
    const conversation = () => {
      const shown = stored();
      return (Array.isArray(shown) ? shown[0] : (shown.tasks?.[0] ?? shown)).comments ?? [];
    };
    const user = git(['config', 'user.name'], root).trim();

    // Without the token, with another, from another site, or as a form: refused, nothing written
    const question = { text: 'Which **way**?', issue: true };
    assert.equal((await send('POST', comments, question, { 'X-Atm-Session': '' })).status, 403);
    assert.equal((await send('POST', comments, question, { 'X-Atm-Session': 'f'.repeat(64) })).status, 403);
    assert.equal((await send('POST', comments, question, { Origin: 'https://evil.example' })).status, 403);
    assert.equal(
      (await send('POST', comments, 'text=x', { 'Content-Type': 'application/x-www-form-urlencoded' })).status,
      415,
    );
    // A field it doesn't take (another author, another project), a list, too large a body, v1's path
    assert.equal((await send('POST', comments, { text: 'x', by: 'claude:x' })).status, 400);
    assert.equal((await send('POST', comments, { text: 'x', from_project: 'LFB' })).status, 400);
    assert.equal((await send('POST', comments, ['x'])).status, 400);
    assert.equal((await send('POST', comments, { text: 'x'.repeat(1_100_000) })).status, 413);
    assert.equal((await send('POST', `${origin}/api/v1/projects/abcd1234/tasks/T-1/comments`, question)).status, 405);
    assert.deepEqual(conversation(), [], 'nothing refused was written');

    // As the user at the machine, whatever agent's environment started the server
    let r = await send('POST', comments, question);
    assert.equal(r.status, 201, await r.clone().text());
    assert.deepEqual([(await r.json()).thread.id], ['c1']);
    r = await send('POST', `${comments}/c1/resolution`, {});
    assert.equal(r.status, 201, await r.clone().text());
    assert.equal((await r.json()).thread.open, false);
    assert.equal((await send('POST', `${comments}/c1/resolution`, {}, { 'X-Atm-Session': '' })).status, 403);
    assert.deepEqual(
      conversation().map((c) => [c.id, c.by, c.resolved ?? false]),
      [
        ['c1', user, false],
        ['c2', user, true],
      ],
    );
    atm(['service', 'stop'], root);
  });

  test('a task’s edit (ATM-1171): only from atm’s own page with its session token, as JSON; what changed is written', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project({
      meta: { id: 'abcd1234', project: 'Serve' },
      tasks: [
        { id: 'T-1', name: 'One', status: 'todo', labels: ['ui'] },
        { id: 'T-2', name: 'Two', status: 'todo' },
      ],
    });
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const origin = `http://localhost:${port}`;
    const page = await (await fetch(`${origin}/projects/abcd1234/list`)).text();
    const token = /<meta name="atm-session" content="([0-9a-f]{64})">/.exec(page)?.[1];
    assert.ok(token, 'the page has the session token');
    const task = `${origin}/api/v2/workspaces/default/projects/abcd1234/tasks/T-1`;
    const send = (method, url, body, headers = {}) =>
      fetch(url, {
        method,
        headers: { Origin: origin, 'Content-Type': 'application/json', 'X-Atm-Session': token, ...headers },
        body: typeof body === 'string' ? body : JSON.stringify(body),
      });
    const stored = () => {
      const shown = JSON.parse(atm(['task', 'details', 'T-1', '--json'], root).stdout);
      return Array.isArray(shown) ? shown[0] : (shown.tasks?.[0] ?? shown);
    };

    // Without the token, with another, from another site, or as a form: refused, nothing written
    const form = { name: 'One, better', add_labels: ['api'], add_dependencies: ['T-2'] };
    assert.equal((await send('PATCH', task, form, { 'X-Atm-Session': '' })).status, 403);
    assert.equal((await send('PATCH', task, form, { 'X-Atm-Session': 'f'.repeat(64) })).status, 403);
    assert.equal((await send('PATCH', task, form, { Origin: 'https://evil.example' })).status, 403);
    assert.equal(
      (await send('PATCH', task, 'name=x', { 'Content-Type': 'application/x-www-form-urlencoded' })).status,
      415,
    );
    // A field it doesn't take (a status, a claim, a whole list), a list, too large a body, a blank name, v1's path,
    // another method
    assert.equal((await send('PATCH', task, { status: 'done' })).status, 400);
    assert.equal((await send('PATCH', task, { labels: ['x'] })).status, 400);
    assert.equal((await send('PATCH', task, { name: 'x', claimed_by: 'claude:x' })).status, 400);
    assert.equal((await send('PATCH', task, ['x'])).status, 400);
    assert.equal((await send('PATCH', task, { description: 'x'.repeat(1_100_000) })).status, 413);
    assert.equal((await send('PATCH', task, { name: '  ' })).status, 400);
    assert.equal((await send('PATCH', task, { add_dependencies: ['T-99'] })).status, 400);
    assert.equal((await send('PATCH', `${origin}/api/v1/projects/abcd1234/tasks/T-1`, form)).status, 405);
    assert.equal((await send('DELETE', task, {})).status, 405);
    assert.deepEqual([stored().name, stored().labels], ['One', ['ui']], 'nothing refused was written');

    // Taken: the name, the labels and the dependency, and nothing else of the task
    const r = await send('PATCH', task, form);
    assert.equal(r.status, 200, await r.clone().text());
    const edited = stored();
    assert.deepEqual(
      [edited.name, edited.labels, edited.dependencies, edited.status],
      ['One, better', ['ui', 'api'], ['T-2'], 'todo'],
    );
    atm(['service', 'stop'], root);
  });

  test('workspaces (ATM-841): made, changed, a known project added and removed, deleted; only from atm’s own page with its token, as JSON', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project({
      meta: { id: 'abcd1234', project: 'Serve' },
      tasks: [],
    });
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const origin = `http://localhost:${port}`;
    const page = await (await fetch(`${origin}/projects/abcd1234/list`)).text();
    const token = /<meta name="atm-session" content="([0-9a-f]{64})">/.exec(page)?.[1];
    assert.ok(token, 'the page has the session token');
    const workspaces = `${origin}/api/v2/workspaces`;
    const send = (method, url, body, headers = {}) =>
      fetch(url, {
        method,
        headers: {
          Origin: origin,
          'Content-Type': 'application/json',
          'X-Atm-Session': token,
          ...headers,
        },
        body: JSON.stringify(body),
      });
    const listed = () => JSON.parse(atm(['workspace', 'list', '--json'], root).stdout).workspaces;
    const projectsOf = (w) =>
      JSON.parse(atm(['workspace', 'projects', w, '--json'], root).stdout).projects.map((p) => p.id);

    // Made with its look, as `atm workspace create` and `edit` would
    // (the icon one of the Lucide names atm lists, ATM-885)
    let r = await send('POST', workspaces, {
      id: 'home',
      name: 'Home',
      icon: 'house',
      color: 'green',
    });
    assert.equal(r.status, 201, await r.clone().text());
    assert.deepEqual(
      listed().find((w) => w.id === 'home'),
      { id: 'home', projects: 0, name: 'Home', icon: 'house', color: 'green' },
    );
    // Taken: a conflict; a look atm refuses (a color, an emoji for an icon): nothing left behind
    assert.equal((await send('POST', workspaces, { id: 'home' })).status, 409);
    assert.equal((await send('POST', workspaces, { id: 'odd', color: 'teal' })).status, 400);
    assert.equal((await send('POST', workspaces, { id: 'odd', icon: '🏠' })).status, 400);
    assert.equal(
      listed().some((w) => w.id === 'odd'),
      false,
    );
    // Its look and place
    r = await send('PATCH', `${workspaces}/home`, {
      color: '',
      order: { before: 'default' },
    });
    assert.equal(r.status, 200, await r.clone().text());
    assert.deepEqual((await r.json()).order, ['home', 'default']);
    assert.equal(listed()[0].color, undefined);
    // A project atm knows, by its ID in default; again, as it was; a path is never taken
    r = await send('POST', `${workspaces}/home/projects`, {
      workspace: 'default',
      project: 'abcd1234',
    });
    assert.equal(r.status, 201, await r.clone().text());
    assert.deepEqual(projectsOf('home'), ['abcd1234']);
    assert.equal(
      (
        await send('POST', `${workspaces}/home/projects`, {
          workspace: 'default',
          project: 'abcd1234',
        })
      ).status,
      200,
    );
    assert.equal((await send('POST', `${workspaces}/home/projects`, { path: root })).status, 400);
    assert.equal(
      (
        await send('POST', `${workspaces}/home/projects`, {
          workspace: 'default',
          project: root,
        })
      ).status,
      400,
    );
    // Its place in home's order (ATM-904): last, the order after answered; before itself or an unknown project, or
    // without the token, refused
    r = await send('PATCH', `${workspaces}/home/projects/abcd1234`, {
      before: null,
    });
    assert.equal(r.status, 200, await r.clone().text());
    assert.deepEqual((await r.json()).projects, ['abcd1234']);
    assert.equal(
      (
        await send('PATCH', `${workspaces}/home/projects/abcd1234`, {
          before: 'abcd1234',
        })
      ).status,
      400,
    );
    assert.equal(
      (
        await send('PATCH', `${workspaces}/home/projects/abcd1234`, {
          before: 'ffff0000',
        })
      ).status,
      404,
    );
    assert.equal(
      (await send('PATCH', `${workspaces}/home/projects/abcd1234`, { before: null }, { 'X-Atm-Session': '' })).status,
      403,
    );
    // Removed from home only
    r = await send('DELETE', `${workspaces}/home/projects/abcd1234`, {});
    assert.equal(r.status, 200, await r.clone().text());
    assert.deepEqual(projectsOf('home'), []);
    assert.deepEqual(projectsOf('default'), ['abcd1234']);
    assert.equal((await send('DELETE', `${workspaces}/home/projects/abcd1234`, {})).status, 404);

    // Without the token, from another site, as a form, too large: refused, nothing written
    const look = { name: 'Not this' };
    for (const [headers, status] of [
      [{ 'X-Atm-Session': '' }, 403],
      [{ 'X-Atm-Session': 'f'.repeat(64) }, 403],
      [{ Origin: 'https://evil.example' }, 403],
      [{ 'Content-Type': 'application/x-www-form-urlencoded' }, 415],
    ])
      assert.equal((await send('PATCH', `${workspaces}/home`, look, headers)).status, status, JSON.stringify(headers));
    assert.equal(
      (
        await send('PATCH', `${workspaces}/home`, {
          name: 'x'.repeat(1_100_000),
        })
      ).status,
      413,
    );
    assert.equal(listed()[0].name, 'Home', 'nothing refused was written');
    // No preflight; a method a resource doesn't take; an unknown workspace
    assert.equal((await fetch(workspaces, { method: 'OPTIONS' })).status, 405);
    assert.equal((await send('PUT', `${workspaces}/home`, look)).status, 405);
    assert.equal((await send('PATCH', `${workspaces}/nope`, look)).status, 404);

    // Deleted; default never
    assert.equal((await send('DELETE', `${workspaces}/default`, {})).status >= 400, true);
    r = await send('DELETE', `${workspaces}/home`, {});
    assert.equal(r.status, 200, await r.clone().text());
    assert.deepEqual(
      listed().map((w) => w.id),
      ['default'],
    );
    atm(['service', 'stop'], root);
  });

  test('asked of you (ATM-814): another registered project’s question on what this one left there; read only, with an ETag', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project({
      meta: { id: 'lfb00001', key: 'LFB', project: 'Requester' },
      tasks: [],
    });
    const other = project({
      meta: { id: 'atm00001', key: 'ATM', project: 'Other' },
      tasks: [],
    });
    // The inbox collection's items (ADR-019): a question is a comment ticked Issue, its answer a reply unticking it
    const question = { id: 'c1', at: '2026-11-24T10:00:00Z', by: 'Hakan', text: 'Which route?', issue: true };
    const answer = { ...question, id: 'c2', reply_to: 'c1', text: 'This one', issue: false };
    const item = (number, from, comments) => ({
      id: randomUUID(),
      number,
      name: `IN-${number} text`,
      description: `IN-${number} text`,
      status: 'created',
      created_at: '2026-11-24T09:00:00Z',
      created_by: 'claude:abc',
      ...(from ? { from_project: from } : {}),
      comments,
    });
    fs.writeFileSync(
      path.join(other, '.agentic-task-manager', 'inbox.json'),
      JSON.stringify({
        meta: { collection: 'inbox', format: 2, next_number: 4, key: 'ATM' },
        tasks: [item(1, 'LFB', [question]), item(2, 'LFB', [question, answer]), item(3, null, [question])],
      }),
    );
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    assert.equal(atm(['workspace', 'add-project', 'default', other], root).code, 0);
    const origin = `http://localhost:${port}`;
    const asked = `${origin}/api/v2/workspaces/default/projects/lfb00001/inbox/asked`;
    let r = await fetch(asked);
    assert.equal(r.status, 200, await r.clone().text());
    const body = await r.json();
    // Only the open item LFB left there whose question is unanswered
    assert.deepEqual(
      body.asked.map((a) => [a.project, a.project_name, a.item.id, a.item.open_questions]),
      [['atm00001', 'ATM', 'IN-1', ['r1']]],
    );
    const tag = r.headers.get('etag');
    assert.ok(tag);
    assert.equal((await fetch(asked, { headers: { 'If-None-Match': tag } })).status, 304);
    // v1's path too; the other project asks nothing of itself; it takes no change (ATM-1182: read only, as any read)
    assert.equal((await fetch(`${origin}/api/v1/projects/lfb00001/inbox/asked`)).status, 200);
    r = await fetch(`${origin}/api/v2/workspaces/default/projects/atm00001/inbox/asked`);
    assert.deepEqual((await r.json()).asked, []);
    assert.equal((await fetch(asked, { method: 'POST', headers: { Origin: origin } })).status, 405);
    atm(['service', 'stop'], root);
  });

  test('review reads (ATM-574): the list, a review’s page for each view, a round’s sides; read-only, as the user', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project({ meta: { id: 'abcd1234', project: 'Serve' }, tasks: [] }, { 'a.txt': 'one\ntwo\nthree\n' });
    git(['add', '-A'], root);
    git(['commit', '-q', '-m', 'one'], root);
    const base = git(['rev-parse', 'HEAD'], root).trim();
    fs.writeFileSync(path.join(root, 'a.txt'), 'one\nTWO\nthree\n');
    git(['commit', '-q', '-am', 'two'], root);
    assert.equal(atm(['review', 'create', '--title', 'Look at a', '--range', `${base}..HEAD`], root).code, 0);
    assert.equal(
      atm(
        [
          'review',
          'comment',
          'CR-1',
          '--file',
          'a.txt',
          '--lines',
          '2',
          '--quote',
          'TWO',
          '--body',
          'Why?',
          '--agent',
          'Ana',
        ],
        root,
      ).code,
      0,
    );
    fs.writeFileSync(path.join(root, 'a.txt'), 'one\nZWEI\nthree\nfour\n');
    git(['commit', '-q', '-am', 'three'], root);
    assert.equal(atm(['review', 'round', 'CR-1', '--range', `${base}..HEAD`], root).code, 0);
    // An uncommitted change reviewed too: its round's after side is a tree no commit has
    fs.writeFileSync(path.join(root, 'b.txt'), 'new\n');
    assert.equal(atm(['review', 'create', '--title', 'The new file', '--uncommitted'], root).code, 0);
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const origin = `http://localhost:${port}`;
    const get = async (p) => {
      const r = await fetch(`${origin}${p}`);
      return [r.status, await r.json()];
    };
    const reviews = '/api/v2/workspaces/default/projects/abcd1234/reviews';

    // The list: both, the latest activity first, each with its open chains and whether it needs the user
    let [status, list] = await get(reviews);
    assert.equal(status, 200, JSON.stringify(list));
    assert.deepEqual(
      list.reviews.map((e) => e.review.reference),
      ['CR-2', 'CR-1'],
    );
    assert.deepEqual([list.reviews[1].chains, list.reviews[1].open], [1, 1]);
    assert.equal(typeof list.you, 'string');
    // As v1 too, and searched in the comments, filtered by status; a status that isn't one refused
    assert.deepEqual(
      (await get('/api/v1/projects/abcd1234/reviews?q=why')).at(1).reviews.map((e) => e.review.reference),
      ['CR-1'],
    );
    assert.deepEqual((await get(`${reviews}?status=approved`)).at(1).reviews, []);
    assert.equal((await get(`${reviews}?status=merged`))[0], 400);

    // A review's page: the latest round's whole change, the chain found again in it by its quote
    let page;
    [status, page] = await get(`${reviews}/CR-1`);
    assert.equal(status, 200, JSON.stringify(page));
    assert.equal(page.view.round, 2);
    assert.deepEqual(
      page.view.files.map((f) => [f.path, f.status, f.before === base]),
      [['a.txt', 'modified', true]],
    );
    assert.match(page.view.files[0].patch, /\+ZWEI/);
    assert.equal(page.chains[0].drifted !== null, true, 'TWO is gone from round 2: drifted');
    // Round 1, as it was made: the chain at its own lines
    [, page] = await get(`${reviews}/CR-1?round=1`);
    assert.deepEqual([page.chains[0].placed, page.chains[0].drifted], [[2, 2], null]);
    // Round 2 against round 1: only what changed between them
    [, page] = await get(`${reviews}/CR-1?round=2&against=1`);
    assert.equal(page.view.against, 1);
    assert.match(page.view.files[0].patch, /-TWO\n\+ZWEI/);
    // Its sides read at their revisions, the before side as the round's base has it
    const at = (file, revision) => get(`/api/v1/projects/abcd1234/documents?path=${file}&at=${revision}`);
    assert.deepEqual(
      (await at('a.txt', base)).map((x, i) => (i ? x.text : x)),
      [200, 'one\ntwo\nthree\n'],
    );
    // The uncommitted round's after side: a tree, no commit
    [, page] = await get(`${reviews}/CR-2`);
    const added = page.view.files.find((f) => f.path === 'b.txt');
    assert.deepEqual([added.status, added.before], ['added', null]);
    const [treeStatus, doc] = await at('b.txt', added.after);
    assert.deepEqual([treeStatus, doc.text, doc.commit], [200, 'new\n', null]);
    // Refused: no such review, a round that isn't one, a round against itself, a revision that isn't one
    assert.equal((await get(`${reviews}/CR-9`))[0], 404);
    assert.equal((await get(`${reviews}/CR-1?round=0`))[0], 400);
    assert.equal((await get(`${reviews}/CR-1?round=9`))[0], 404);
    assert.equal((await get(`${reviews}/CR-1?round=2&against=2`))[0], 400);
    assert.equal((await at('a.txt', '--output=x'))[0], 400);
    assert.equal((await at('a.txt', 'f'.repeat(40)))[0], 404);
    // Hidden files are shown at a revision (ATM-598), but never atm's own folder or an environment file
    assert.equal((await at('.agentic-task-manager%2Ftasks.json', base))[0], 403);
    assert.equal((await at('.env', base))[0], 403);
    // The page is served at a review's address
    const served = await fetch(`${origin}/projects/abcd1234/reviews/CR-1`);
    assert.equal(served.status, 200);
    assert.match(served.headers.get('content-type'), /text\/html/);
    // Reading changed nothing: no new round, no comment
    assert.deepEqual(JSON.parse(atm(['review', 'comments', 'CR-1', '--json'], root).stdout).length, 1);
    // A review atm can't read (ATM-617: a newer atm's, a broken header) is listed as such, whatever the query
    assert.deepEqual(list.unreadable, []);
    const broken = path.join(root, '.agentic-task-manager', 'reviews', 'CR-3-abcd');
    fs.mkdirSync(broken);
    fs.writeFileSync(path.join(broken, 'review.md'), 'no header\n');
    for (const query of ['', '?status=approved']) {
      [status, list] = await get(`${reviews}${query}`);
      assert.equal(status, 200, JSON.stringify(list));
      assert.deepEqual(
        list.unreadable.map((u) => [u.folder, u.reference]),
        [['CR-3-abcd', 'CR-3']],
        query,
      );
      assert.ok(list.unreadable[0].problem, JSON.stringify(list.unreadable));
    }
    atm(['service', 'stop'], root);
  });

  test('v2 (ADR-003 §5): the workspaces, each one’s projects, search and project routes; v1 is the default workspace', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project(TASKS);
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const json = async (p) => {
      const r = await fetch(`http://localhost:${port}${p}`);
      return [r.status, await r.json()];
    };
    const same = ({ generated_at, ...rest }) => rest;

    let [status, body] = await json('/api/v2/workspaces');
    assert.equal(status, 200);
    assert.deepEqual(same(body), {
      workspaces: [{ id: 'default', projects: 1 }],
      recent: 'default',
    });

    // A second workspace listing the same project (the `atm workspace` commands come with T-493)
    const folder = path.join(atmHome, 'workspaces');
    fs.copyFileSync(path.join(folder, 'default.conf'), path.join(folder, 'work.conf'));
    [, body] = await json('/api/v2/workspaces');
    assert.deepEqual(
      body.workspaces.map((w) => w.id),
      ['default', 'work'],
    );

    // v1 is the default workspace's v2
    assert.deepEqual(
      same((await json('/api/v2/workspaces/default/projects'))[1]),
      same((await json('/api/projects'))[1]),
    );

    // Opening a workspace's list records it as the last opened
    [status, body] = await json('/api/v2/workspaces/work/projects');
    assert.equal(status, 200);
    assert.deepEqual(
      body.projects.map((p) => [p.id, p.missing]),
      [['abcd1234', false]],
    );
    assert.equal((await json('/api/v2/workspaces'))[1].recent, 'work');
    assert.match(fs.readFileSync(path.join(atmHome, 'recent.conf'), 'utf8'), /^recent\.0 = work$/m);

    // A project's routes answer as v1's do
    const pairs = [
      ['/api/v1/projects/abcd1234/tasks', '/api/v2/workspaces/work/projects/abcd1234/tasks'],
      ['/p/abcd1234/claims.json', '/api/v2/workspaces/work/projects/abcd1234/claims'],
      ['/p/abcd1234/worktrees.json', '/api/v2/workspaces/work/projects/abcd1234/worktrees'],
      ['/api/search?q=serve', '/api/v2/workspaces/work/search?q=serve'],
    ];
    for (const [v1, v2] of pairs) {
      const [a, b] = [await json(v1), await json(v2)];
      assert.equal(b[0], 200, v2);
      assert.deepEqual(same(b[1]), same(a[1]), v2);
    }

    const error = async (p) => {
      const [s, b] = await json(p);
      return [s, b.error];
    };
    assert.deepEqual(await error('/api/v2/workspaces/nope/projects'), [404, 'unknown workspace']);
    assert.deepEqual(await error('/api/v2/workspaces/..%2Fx/projects'), [404, 'unknown workspace']);
    assert.deepEqual(await error('/api/v2/workspaces/work/projects/ffff0000/tasks'), [404, 'unknown project']);
    assert.deepEqual(await error('/api/v2/workspaces/work/projects/abcd1234/tasks.json'), [404, 'not found']);
    assert.deepEqual(await error('/api/v2/workspaces/work/projects/abcd1234/logo'), [404, 'no logo']);
    assert.deepEqual(await error('/api/v2/workspaces/work'), [404, 'not found']);
    atm(['service', 'stop'], root);
  });

  test("the dashboard's pages (T-429): the same page, with its CSP, at each of its paths; nothing else under them", async () => {
    const atm = atmIn(home());
    const root = project(TASKS);
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const home_ = await fetch(`http://localhost:${port}/`);
    const body = await home_.text();
    const policy = home_.headers.get('content-security-policy');
    const pages = [
      '/projects',
      '/projects/abcd1234',
      '/projects/abcd1234/list',
      '/projects/any-id/',
      '/board',
      '/progress',
      // The sidebar overhaul's (ATM-751): All's List, the app's new tab, a project's Inbox and Documents
      '/list',
      '/new',
      '/projects/abcd1234/inbox',
      '/projects/abcd1234/documents',
      // In a workspace (ADR-003 §5, T-457)
      '/w/work',
      '/w/work/board',
      '/w/work/new',
      '/w/work/projects/abcd1234/list',
    ];
    for (const p of [...pages, '/agents?task=T-1', '/projects/abcd1234/kanban?doc=docs/x.md:L3&about']) {
      const r = await fetch(`http://localhost:${port}${p}`);
      assert.equal(r.status, 200, p);
      assert.equal(r.headers.get('content-type'), 'text/html; charset=utf-8', p);
      assert.equal(r.headers.get('content-security-policy'), policy, p);
      assert.equal(await r.text(), body, p);
    }
    // SvelteKit's check for a new deployment (when the tab regains focus) gets the page's own version: no 404
    const version = await fetch(`http://localhost:${port}/_app/version.json`);
    assert.equal(version.status, 200);
    const whoami = await (await fetch(`http://localhost:${port}/__atm/whoami`)).json();
    assert.deepEqual(await version.json(), { version: whoami.version });
    // A project's files are never served under its page's path, nor anything deeper than a tab
    for (const p of [
      '/projects/abcd1234/tasks.json',
      '/projects/abcd1234/list/x',
      '/projects/abcd1234/List',
      '/boards',
      '/board/x',
      '/w',
      '/w/work/tasks.json',
    ]) {
      const r = await fetch(`http://localhost:${port}${p}`);
      assert.notEqual(r.headers.get('content-type'), 'text/html; charset=utf-8', p);
      assert.equal(r.status, 404, p);
    }
    atm(['service', 'stop'], root);
  });

  test('security headers: the page has the CSP the e2e suite runs under; every response is nosniff, same-origin (T-226)', async () => {
    const atm = atmIn(home());
    const root = project(TASKS);
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const page = await fetch(`http://localhost:${port}/`);
    const body = Buffer.from(await page.arrayBuffer());
    const policy = page.headers.get('content-security-policy');
    assert.equal(policy, pageCsp(body, `http://localhost:${port}`));
    // The page's own scripts by hash, the CompMD runtime by its path, which may compile WebAssembly, and the frames'
    // folder CompMD's cspFor names (ATM-1029); never 'self', 'unsafe-eval' or 'unsafe-inline', never the packs
    // (docs/compmd-rendering-design.md §2)
    const bundle = `http://localhost:${port}/assets/compmd/[^/]+/compmd/`;
    assert.match(
      policy,
      new RegExp(
        `script-src 'sha256-[^']+' 'sha256-[^']+' 'wasm-unsafe-eval' http://localhost:${port}/assets/compmd/[^/]+/compmd\\.js ${bundle}frames/;`,
      ),
    );
    assert.match(policy, new RegExp(`; frame-src ${bundle}(;|$)`));
    assert.doesNotMatch(policy, /packs/);
    // Opened as 127.0.0.1, the page names that origin: a source with a path needs the origin the browser uses
    const numeric = await fetch(`http://127.0.0.1:${port}/`);
    assert.match(
      numeric.headers.get('content-security-policy'),
      new RegExp(`; frame-src http://127\\.0\\.0\\.1:${port}/assets/compmd/[^/]+/compmd/(;|$)`),
    );
    for (const p of ['/', '/api/projects', '/api/v1/projects/abcd1234/tasks', '/p/abcd1234/claims.json', '/nope']) {
      const r = await fetch(`http://localhost:${port}${p}`);
      assert.equal(r.headers.get('x-content-type-options'), 'nosniff', p);
      assert.equal(r.headers.get('cross-origin-resource-policy'), 'same-origin', p);
    }
    atm(['service', 'stop'], root);
  });

  test('/assets/ serves the CompMD runtime atm embeds, read-only: plain names, .js, .wasm and .html (T-284)', async () => {
    // What the build made and atm embedded (crates/atm-api/build.rs leaves out symlinks and other kinds of files)
    const [version] = fs.readdirSync(path.join(REPO, 'dashboard/dist/assets/compmd'));
    const folder = path.join(REPO, 'dashboard/dist/assets/compmd', version);
    const atmHome = home();
    const root = project();
    const port = ports();
    const run = (args) =>
      spawnSync(ATM, args, {
        cwd: root,
        encoding: 'utf8',
        env: { ...baseEnv(), ATM_HOME: atmHome },
      });
    assert.equal(run(['service', '--port', String(port)]).status, 0);
    try {
      const base = `http://localhost:${port}/assets/compmd/${version}/`;
      const js = await fetch(base + 'compmd.js');
      assert.equal(js.status, 200);
      assert.equal(js.headers.get('content-type'), 'text/javascript; charset=utf-8');
      assert.equal(js.headers.get('x-content-type-options'), 'nosniff');
      assert.equal(await js.text(), fs.readFileSync(path.join(folder, 'compmd.js'), 'utf8'));
      const wasm = await fetch(base + 'compmd_wasm_bg.wasm');
      assert.equal(wasm.status, 200);
      assert.equal(wasm.headers.get('content-type'), 'application/wasm');
      // CompMD's sandbox (T-285): its frames have an opaque origin, so every asset is readable cross-origin
      assert.equal(js.headers.get('access-control-allow-origin'), '*');
      assert.equal(js.headers.get('content-security-policy'), null);
      // The headers a host sends (ADR-006): the page's files, as the app's atm: scheme sends them too; CompMD 0.7.0's
      // bundle by its serving contract, as compmd-host's `respond` sends it (the app's plugin uses the same), its
      // frames under the hash its manifest names
      const table = JSON.parse(fs.readFileSync(path.join(REPO, 'tests/scripts/compmd-host-headers.json'), 'utf8'));
      const manifest = JSON.parse(fs.readFileSync(path.join(folder, 'compmd/manifest.json'), 'utf8'));
      const hash = manifest.frames.hash;
      const mermaid = manifest.packs.find((p) => p.pack === '@comp-markdown/mermaid').version;
      const rows = { ...table.files, ...table.bundle };
      for (const [file, headers] of Object.entries(rows)) {
        const r = await fetch(base + file.replace('{hash}', hash).replace('{mermaid}', mermaid));
        assert.equal(r.status, 200, file);
        for (const [name, value] of Object.entries(headers))
          assert.equal(r.headers.get(name), value, `${file}: ${name}`);
      }
      // HEAD as for every other asset (ATM-672, audit H12): the contract's GET, its body left out
      const frame = base + `compmd/frames/${hash}/strict.html`;
      const head = await fetch(frame, { method: 'HEAD' });
      assert.equal(head.status, 200);
      assert.equal(await head.text(), '');
      assert.equal(head.headers.get('x-content-type-options'), 'nosniff');
      // The contract's refusals: nothing but the hash's frames and the packs, never the manifest
      assert.equal((await fetch(base + 'compmd/manifest.json')).status, 404);
      assert.equal((await fetch(base + 'compmd/frames/0000000000000000/strict.html')).status, 404);
      assert.equal((await fetch(base + 'compmd/packs/@comp-markdown/mermaid@9.9.9/dist/mermaid.js')).status, 404);
      // Unchanged since it was last fetched: a 304, as for the other files the dashboard asks for again
      const again = await fetch(base + 'compmd.js', {
        headers: { 'If-None-Match': js.headers.get('etag') },
      });
      assert.equal(again.status, 304);
      assert.equal((await fetch(base + 'compmd.js', { method: 'HEAD' })).status, 200);
      assert.equal((await fetch(base + 'compmd.js', { method: 'POST' })).status, 405);
      // Never outside the folder, never through a symlink, never another kind of file (raw paths: fetch would tidy them)
      const host = `localhost:${port}`;
      for (const [p, why] of [
        [`/assets/compmd/${version}/missing.js`, 'missing'],
        [`/assets/compmd/${version}/linked.js`, 'a symlinked file'],
        [`/assets/compmd/${version}/linked-dir/secret.js`, 'through a symlinked folder'],
        [`/assets/compmd/${version}/notes.txt`, 'not .js, .wasm or .html'],
        [`/assets/compmd/${version}/compmd/frames/${hash}/../../manifest.json`, 'out of the bundle’s contract'],
        ['/assets/compmd/../../templates/tasks-dashboard.html', '..'],
        ['/assets/compmd/%2e%2e/%2e%2e/scripts/atm.py', 'percent-encoded ..'],
        [`/assets/compmd/${version}/.hidden.js`, 'a hidden file'],
        [`/assets//compmd/${version}/compmd.js`, 'an empty segment'],
        ['/assets/', 'the folder'],
      ]) {
        const refused = await rawGet(port, p, host);
        assert.equal(refused.status, 404, why);
        // One policy for every /assets/ answer, a refusal too (ATM-672, audit H12)
        assert.equal(refused.headers['x-content-type-options'], 'nosniff', why);
        assert.equal(refused.headers['cross-origin-resource-policy'], 'cross-origin', why);
      }
      // Every answer under /assets/: never sniffed, readable from anywhere (CompMD's frames have an opaque origin)
      for (const file of [...Object.keys(rows), 'compmd/manifest.json']) {
        const r = await fetch(base + file.replace('{hash}', hash));
        assert.equal(r.headers.get('x-content-type-options'), 'nosniff', file);
        assert.equal(r.headers.get('cross-origin-resource-policy'), 'cross-origin', file);
        assert.equal(r.headers.get('access-control-allow-origin'), '*', file);
      }
    } finally {
      run(['service', 'stop']);
    }
  });

  /** `atm args...` in the background, so several can run at once; resolves to { code, stdout } */
  const atmAsync = (args, cwd, atmHome) =>
    new Promise((resolve) => {
      const child = spawn(ATM, args, {
        cwd,
        env: { ...baseEnv(), ATM_HOME: atmHome },
      });
      let stdout = '';
      child.stdout.on('data', (d) => (stdout += d));
      // `close`, not `exit`: all of stdout is read by then
      child.on('close', (code) => resolve({ code, stdout }));
    });

  // The record names the stand-in, started when the record says: the server atm recorded (ATM-673, audit C14), so
  // stop may signal it
  test('stop ends a server that ignores SIGTERM, and forgets it only once it is gone (T-390)', async () => {
    const atmHome = home();
    const port = ports();
    // A stand-in for a server that outlives the polite request: it answers whoami as this folder's, and ignores SIGTERM
    const script =
      "const http = require('http'); process.on('SIGTERM', () => {});" +
      `http.createServer((q, r) => { r.setHeader('content-type', 'application/json');` +
      ` r.end(JSON.stringify({ atm: true, pid: process.pid, port: ${port}, home: ${JSON.stringify(homeId(atmHome))} })); })` +
      `.listen(${port}, () => console.log('ready'));`;
    const stubborn = spawn(process.execPath, ['-e', script], {
      stdio: ['ignore', 'pipe', 'inherit'],
    });
    cleanups.push(() => alive(stubborn.pid) && process.kill(stubborn.pid, 'SIGKILL'));
    await new Promise((resolve) => stubborn.stdout.once('data', resolve));
    fs.writeFileSync(
      path.join(atmHome, 'server.json'),
      JSON.stringify({
        pid: stubborn.pid,
        port,
        version: '0.0.1',
        build: 'x',
        started_at: new Date().toISOString(),
      }),
    );
    const root = project();
    // Not spawnSync: the stand-in is this process's child, which Node reaps only while its event loop runs (a real
    // server is detached, and the system reaps it)
    const stopped = await atmAsync(['service', 'stop', '--port', String(port)], root, atmHome);
    assert.equal(stopped.code, 0);
    assert.match(stopped.stdout, new RegExp(`stopped \\(pid ${stubborn.pid}\\)`));
    assert.equal(alive(stubborn.pid), false);
    assert.equal(fs.existsSync(path.join(atmHome, 'server.json')), false);
  });

  // ATM-673 (audit C6): anyone on the machine may answer whoami on a local port, naming any pid; stop signals only a
  // process that is `atm _serve`, or the one its record names
  test('stop signals only an atm server: a stand-in answering as this folder’s, naming itself or another process, keeps running', async () => {
    const atmHome = home();
    const port = ports();
    // Another process, which the stand-in names as the server on the second port
    const victim = spawn(process.execPath, ['-e', 'setInterval(() => {}, 1000)'], { stdio: 'ignore' });
    cleanups.push(() => alive(victim.pid) && process.kill(victim.pid, 'SIGKILL'));
    const standIn = (on, pid) =>
      "const http = require('http');" +
      `http.createServer((q, r) => { r.setHeader('content-type', 'application/json');` +
      ` r.end(JSON.stringify({ atm: true, pid: ${pid}, port: ${on}, home: ${JSON.stringify(homeId(atmHome))} })); })` +
      `.listen(${on}, () => console.log('ready'));`;
    const itself = spawn(process.execPath, ['-e', standIn(port, 'process.pid')], {
      stdio: ['ignore', 'pipe', 'inherit'],
    });
    const other = spawn(process.execPath, ['-e', standIn(port + 1, victim.pid)], {
      stdio: ['ignore', 'pipe', 'inherit'],
    });
    for (const p of [itself, other]) {
      cleanups.push(() => alive(p.pid) && process.kill(p.pid, 'SIGKILL'));
      await new Promise((resolve) => p.stdout.once('data', resolve));
    }
    // The record names the first stand-in's pid, but a server that started an hour ago (audit C14: an earlier server's
    // record, its pid another process's since); the second answers without a record, a stray
    const earlier = new Date(Date.now() - 3600_000).toISOString();
    fs.writeFileSync(
      path.join(atmHome, 'server.json'),
      JSON.stringify({
        pid: itself.pid,
        port,
        version: '0.0.1',
        build: 'x',
        started_at: earlier,
      }),
    );
    const root = project();
    const stopped = await atmAsync(['service', 'stop', '--port', String(port)], root, atmHome);
    assert.notEqual(stopped.code, 0);
    // Neither process was signaled, and the record of the one still running is kept
    assert.equal(alive(itself.pid), true);
    assert.equal(alive(victim.pid), true);
    assert.equal(alive(other.pid), true);
    assert.equal(fs.existsSync(path.join(atmHome, 'server.json')), true);
  });

  // ATM-673 (audit C10): the state folder is its owner's only, however it got there, and so are the files atm keeps in it
  test(
    'an existing state folder another user could read is made its owner’s only; its server record too',
    { skip: process.platform === 'win32' },
    () => {
      const atmHome = home();
      fs.mkdirSync(atmHome, { recursive: true });
      fs.chmodSync(atmHome, 0o755);
      const root = project();
      const port = ports();
      const atm = atmIn(atmHome);
      assert.equal(atm(['service', '--port', String(port)], root).code, 0);
      try {
        assert.equal(fs.statSync(atmHome).mode & 0o777, 0o700);
        assert.equal(fs.statSync(path.join(atmHome, 'server.json')).mode & 0o777, 0o600);
      } finally {
        atm(['service', 'stop', '--port', String(port)], root);
      }
    },
  );

  test('two `atm serve start` at once start one server (T-390)', async () => {
    const atmHome = home();
    const root = project();
    const port = ports();
    const both = await Promise.all([
      atmAsync(['service', 'start', '--port', String(port)], root, atmHome),
      atmAsync(['service', 'start', '--port', String(port)], root, atmHome),
    ]);
    assert.deepEqual(
      both.map((r) => r.code),
      [0, 0],
    );
    assert.deepEqual(both.map((r) => /started|already running/.exec(r.stdout)?.[0]).sort(), [
      'already running',
      'started',
    ]);
    const status = JSON.parse(atmIn(atmHome)(['service', 'status', '--json', '--port', String(port)], root).stdout);
    assert.equal(status.running, true);
    assert.deepEqual(status.unrecorded, []);
    atmIn(atmHome)(['service', 'stop', '--port', String(port)], root);
  });

  test('a server whose record was overwritten is reported by status and stopped by stop (T-390)', async () => {
    const atmHome = home();
    const root = project();
    const port = ports();
    const atm = atmIn(atmHome);
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const { pid } = record(atmHome);
    // Another server's record took its place (as a start from another copy of atm did), and that one is gone
    fs.writeFileSync(
      path.join(atmHome, 'server.json'),
      JSON.stringify({
        pid: 999999,
        port: port + 5,
        version: '0.0.1',
        build: 'x',
        started_at: new Date().toISOString(),
      }),
    );
    const status = JSON.parse(atm(['service', 'status', '--json', '--port', String(port)], root).stdout);
    assert.equal(status.running, false);
    assert.deepEqual(
      status.unrecorded.map((s) => s.pid),
      [pid],
    );
    assert.match(atm(['service', 'status', '--port', String(port)], root).stdout, /without a record: pid \d+/);
    const stopped = atm(['service', 'stop', '--port', String(port)], root);
    assert.match(stopped.stdout, new RegExp(`didn't name \\(pid ${pid}, port ${port}\\)`));
    assert.equal(alive(pid), false);
  });

  test('[::1] on the port is the server too, so nobody else can answer for localhost; a taken [::1] moves it on (T-227, F10)', async () => {
    const atm = atmIn(home());
    const root = project(TASKS);
    const port = ports();
    // Another process already listens on [::1]:port (skipped where IPv6 is missing)
    const squatter = net.createServer();
    const v6 = await new Promise((resolve) => {
      squatter.once('error', () => resolve(false));
      squatter.listen(port, '::1', () => resolve(true));
    });
    try {
      assert.equal(atm(['service', '--port', String(port)], root).code, 0);
      const status = JSON.parse(atm(['service', 'status', '--json'], root).stdout);
      if (v6) assert.notEqual(status.port, port, 'moved past the taken [::1] port');
      if (v6) {
        // [::1] on the server's own port answers as atm, and can't be taken by anyone else
        const res = await new Promise((resolve, reject) => {
          const req = http.request(
            {
              host: '::1',
              port: status.port,
              path: '/__atm/whoami',
              headers: { Host: `localhost:${status.port}` },
            },
            (r2) => {
              let body = '';
              r2.on('data', (c) => (body += c));
              r2.on('end', () => resolve({ status: r2.statusCode, body }));
            },
          );
          req.on('error', reject);
          req.end();
        });
        assert.equal(res.status, 200);
        assert.equal(JSON.parse(res.body).atm, true);
        const second = net.createServer();
        const taken = await new Promise((resolve) => {
          second.once('error', (e) => resolve(e.code));
          second.listen(status.port, '::1', () => resolve('listening'));
        });
        second.close();
        assert.equal(taken, 'EADDRINUSE');
      }
      atm(['service', 'stop'], root);
    } finally {
      squatter.close();
    }
  });

  test('one project with unreadable (deeply nested) JSON is listed as missing; the others are fine (T-227, F18)', async () => {
    const atm = atmIn(home());
    const good = project(TASKS);
    const bad = project({
      meta: { id: 'bad00000', project: 'Bad' },
      tasks: [],
    });
    const port = ports();
    assert.equal(atm(['workspace', 'add-project'], bad).code, 0);
    fs.writeFileSync(path.join(bad, '.agentic-task-manager/tasks.json'), '['.repeat(100000) + ']'.repeat(100000));
    assert.equal(atm(['service', '--port', String(port)], good).code, 0);
    const r = await fetch(`http://localhost:${port}/api/projects`);
    assert.equal(r.status, 200);
    const projects = Object.fromEntries((await r.json()).projects.map((p) => [p.id, p]));
    assert.equal(projects.abcd1234.missing, false);
    assert.equal(projects.bad00000.missing, true);
    atm(['service', 'stop'], good);
  });

  test('two projects with the same meta.id both stay reachable; ATM_HOME is private (T-227, F18)', async () => {
    const atmHome = path.join(tempDir('atm-parent-'), 'home');
    const atm = atmIn(atmHome);
    // Stopped and removed when the tests end even if this one fails, so its server can't answer a later run's port
    cleanups.push(() => {
      const r = record(atmHome);
      if (r && alive(r.pid)) process.kill(r.pid, 'SIGTERM');
      removeDir(path.dirname(atmHome));
    });
    const first = project(TASKS);
    const second = project({
      meta: { id: 'abcd1234', project: 'Copy' },
      tasks: [{ id: 'T-1', name: 'x', phase: 0, type: 'feature', status: 'todo' }],
    });
    assert.equal(atm(['workspace', 'add-project'], first).code, 0);
    assert.equal(atm(['workspace', 'add-project'], second).code, 0);
    // Owner-only where files have modes (Windows has none: the folder is in the user's own profile there)
    if (process.platform !== 'win32') assert.equal(fs.statSync(atmHome).mode & 0o777, 0o700);
    const listed = JSON.parse(atm(['workspace', 'projects', '--json'], first).stdout);
    const ids = listed.projects.map((p) => p.id);
    assert.equal(new Set(ids).size, 2, ids.join(', '));
    assert.ok(ids.includes('abcd1234'));
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], first).code, 0);
    for (const id of ids) {
      assert.equal((await fetch(`http://localhost:${port}/api/v1/projects/${id}/tasks`)).status, 200, id);
    }
    atm(['service', 'stop'], first);
    removeDir(path.dirname(atmHome));
  });

  test('a task file that is a symlink is never read, wherever it points: the project is refused (T-224, F8)', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project(TASKS);
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const v1 = `http://localhost:${port}/api/v1/projects/abcd1234/tasks`;
    assert.equal((await fetch(v1)).status, 200);
    // Linked after the server started (atm itself refuses such a folder): an archive pointing at a private file
    const secret = path.join(atmHome, 'id_rsa.json');
    fs.writeFileSync(secret, '{"tasks": [], "secret": "PRIVATE KEY"}');
    fs.symlinkSync(secret, path.join(root, '.agentic-task-manager/tasks-archive.json'));
    for (const url of [`${v1}?archived=true`, v1, `http://localhost:${port}/p/abcd1234/tasks-archive.json`]) {
      const r = await fetch(url);
      assert.equal(r.status, 404, url);
      assert.doesNotMatch(await r.text(), /PRIVATE KEY/, url);
    }
    atm(['service', 'stop'], root);
  });

  test('a request for another Host is refused (DNS rebinding)', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project();
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    assert.equal((await rawGet(port, '/', `127.0.0.1:${port}`)).status, 200);
    const refused = await rawGet(port, '/api/v1/projects/abcd1234/tasks', `evil.example:${port}`);
    assert.equal(refused.status, 403);
    assert.deepEqual(JSON.parse(refused.body), {
      error: 'unexpected Host header',
    });
    assert.equal((await rawGet(port, '/', `localhost.evil.example:${port}`)).status, 403);
    atm(['service', 'stop'], root);
  });

  // ATM-1030: an SSH tunnel's local end is another port than the server's (`ssh -L 9000:127.0.0.1:<port>`); here a
  // TCP forwarder plays it. The page, the API and a change from that page all work through it; a rebinding name, or a
  // change from the server's own port's page sent through it, is still refused
  test('through a tunnel on another port: the page, reads and its changes work; another name or origin is refused', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project({ meta: { id: 'abcd1234', project: 'Serve' }, tasks: [] });
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const forwarder = net.createServer((client) => {
      const server = net.connect(port, '127.0.0.1');
      client.pipe(server).pipe(client);
      const close = () => {
        client.destroy();
        server.destroy();
      };
      client.on('error', close);
      server.on('error', close);
    });
    await new Promise((resolve) => forwarder.listen(0, '127.0.0.1', resolve));
    const local = forwarder.address().port;
    try {
      assert.notEqual(local, port);
      const origin = `http://localhost:${local}`;
      const r = await fetch(`${origin}/projects/abcd1234/inbox`);
      assert.equal(r.status, 200);
      assert.match(r.headers.get('content-security-policy'), new RegExp(`http://localhost:${local}`));
      const token = /<meta name="atm-session" content="([0-9a-f]{64})">/.exec(await r.text())?.[1];
      assert.ok(token, 'the page has the session token');
      const tasks = `${origin}/api/v2/workspaces/default/projects/abcd1234/tasks`;
      assert.equal((await fetch(tasks)).status, 200);
      const add = (from) =>
        fetch(tasks, {
          method: 'POST',
          headers: { Origin: from, 'Content-Type': 'application/json', 'X-Atm-Session': token },
          body: JSON.stringify({ collection: 'inbox', text: 'Through the tunnel' }),
        });
      let added = await add(origin);
      assert.equal(added.status, 201, await added.clone().text());
      for (const other of [`http://localhost:${port}`, 'http://localhost:5173', `http://127.0.0.1:${local}`]) {
        added = await add(other);
        assert.deepEqual(
          [added.status, (await added.json()).error],
          [403, "a change comes from atm's own page"],
          other,
        );
      }
      assert.equal((await rawGet(local, '/', `evil.example:${local}`)).status, 403);
      const status = JSON.parse(atm(['service', 'status', '--json'], root).stdout);
      assert.equal(status.tunnel, `ssh -N -L ${port}:127.0.0.1:${port} <this machine>`);
    } finally {
      forwarder.close();
      atm(['service', 'stop'], root);
    }
  });

  test('api/search: every word, in any field or the project name, case-insensitive, read-only, capped (T-258)', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const task = (id, extra = {}) => ({
      id,
      name: `Task ${id}`,
      phase: 0,
      type: 'feature',
      status: 'todo',
      ...extra,
    });
    const shop = project({
      meta: { id: 'aaaa1111', project: 'Shop' },
      tasks: [
        task('T-1', { name: 'Checkout page' }),
        task('T-2', { description: 'Pay with a CARD' }),
        task('T-3', { type: 'bugfix', labels: ['payments'] }),
        task('T-4', {
          notes: [
            {
              at: '2026-01-01T00:00:00Z',
              kind: 'note',
              text: 'Ask about refunds',
            },
          ],
        }),
      ],
    });
    const blog = project({
      meta: { id: 'bbbb2222', project: 'Blog' },
      tasks: Array.from({ length: 205 }, (_, i) => task(`B-${i + 1}`, { name: 'Write a post' })),
    });
    for (const p of [shop, blog]) assert.equal(atm(['workspace', 'add-project'], p).code, 0);
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], shop).code, 0);
    // Stamped as every JSON answer is (ATM-672, audit H13); the projects' lists beside the stamp
    const search = async (q, extra = '') => {
      const { generated_at: stamp, ...found } = await (
        await fetch(`http://localhost:${port}/api/search?q=${encodeURIComponent(q)}${extra}`)
      ).json();
      assert.equal(typeof stamp, 'string', q);
      return found;
    };

    assert.deepEqual(await search('checkout'), { aaaa1111: ['T-1'] });
    assert.deepEqual(await search('card'), { aaaa1111: ['T-2'] });
    assert.deepEqual(await search('BUGFIX payments'), { aaaa1111: ['T-3'] });
    assert.deepEqual(await search('refunds'), { aaaa1111: ['T-4'] });
    assert.deepEqual(await search('t-1'), { aaaa1111: ['T-1'] });
    // Every word must appear; the project's name counts for all its tasks
    assert.deepEqual(await search('checkout refunds'), {});
    assert.deepEqual(await search('shop card'), { aaaa1111: ['T-2'] });
    assert.deepEqual((await search('shop')).aaaa1111, ['T-1', 'T-2', 'T-3', 'T-4']);
    // At most 200 per project; an empty query finds nothing; other parameters are ignored
    assert.equal((await search('post')).bbbb2222.length, 200);
    assert.deepEqual(await search('  '), {});
    assert.deepEqual(await search('checkout', '&x=1&project=bbbb2222'), {
      aaaa1111: ['T-1'],
    });
    // Only the first 200 characters of the query count
    assert.deepEqual(await search('checkout' + ' '.repeat(192) + 'nothing-like-this'), { aaaa1111: ['T-1'] });

    // The same checks as every route: another Host is refused, and nothing but GET and HEAD
    const refused = await rawGet(port, '/api/search?q=checkout', `evil.example:${port}`);
    assert.equal(refused.status, 403);
    assert.equal(
      (
        await fetch(`http://localhost:${port}/api/search?q=x`, {
          method: 'POST',
        })
      ).status,
      405,
    );
    atm(['service', 'stop'], shop);
  });

  test('api/v1/projects/<id>/tasks: the tasks with what atm derives, filtered, conditional (T-364)', async () => {
    const atm = atmIn(home());
    const task = (id, extra = {}) => ({
      id,
      name: `Task ${id}`,
      type: 'feature',
      status: 'todo',
      ...extra,
    });
    const root = project({
      meta: {
        id: 'cccc3333',
        project: 'Shop',
        sprints: [{ id: 'One', state: 'active' }],
      },
      tasks: [
        task('T-1', { status: 'done', sprint: 'One', pr: { number: 2 } }),
        task('T-2', { dependencies: ['T-1'], sprint: 'One' }),
        task('T-3', { dependencies: ['T-2'] }),
      ],
    });
    assert.equal(atm(['workspace', 'add-project'], root).code, 0);
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const url = (query = '') => `http://localhost:${port}/api/v1/projects/cccc3333/tasks${query}`;

    const response = await fetch(url());
    assert.equal(response.status, 200);
    const body = await response.json();
    // The project's meta and its task data's size come in the same snapshot
    assert.equal(body.meta.project, 'Shop');
    assert.ok(body.bytes > 0);
    assert.deepEqual(
      body.tasks.map((v) => [v.task.id, v.derived.kind, v.derived.ready, v.derived.waiting_for, v.derived.stage]),
      [
        ['T-1', 'done', false, [], 'in_pr'],
        ['T-2', 'todo', true, [], undefined],
        ['T-3', 'todo', false, ['T-2'], undefined],
      ],
    );
    // Filters as query parameters, as atm list takes them
    const ids = async (query) => (await (await fetch(url(query))).json()).tasks.map((v) => v.task.id);
    assert.deepEqual(await ids('?sprint=One'), ['T-1', 'T-2']);
    assert.deepEqual(await ids('?ready=true'), ['T-2']);
    assert.deepEqual(await ids('?status=done&status=todo&backlog=1'), ['T-3']);
    assert.equal((await fetch(url('?sprint=Nope'))).status, 400);
    // Unchanged files: 304, as for every conditional route
    const again = await fetch(url(), {
      headers: { 'If-None-Match': response.headers.get('etag') },
    });
    assert.equal(again.status, 304);
    // An unknown project; another Host
    assert.equal((await fetch(`http://localhost:${port}/api/v1/projects/nope/tasks`)).status, 404);
    assert.equal((await rawGet(port, '/api/v1/projects/cccc3333/tasks', `evil.example:${port}`)).status, 403);
    atm(['service', 'stop'], root);
  });

  test('another project’s task done: ready here, in the tasks and the overview, without a restart (T-553)', async () => {
    const atm = atmIn(home());
    const keyed = (id, name, key, taskName) => {
      const root = project({
        meta: { id, project: name },
        tasks: [{ id: 'T-1', name: taskName, type: 'feature', status: 'todo' }],
      });
      assert.equal(atm(['db', 'migrate'], root).code, 0);
      assert.equal(atm(['project', 'key', 'set', key], root).code, 0);
      assert.equal(atm(['workspace', 'add-project'], root).code, 0);
      return root;
    };
    const b = keyed('bbbb5530', 'Tool', 'ATM', 'the API');
    const a = keyed('aaaa5530', 'Blog', 'LFB', 'a post about it');
    const edit = atm(['task', 'edit', 'LFB-1', '--add-dep', 'ATM-1'], a);
    assert.equal(edit.code, 0, edit.stderr);
    const ref = JSON.parse(fs.readFileSync(path.join(a, '.agentic-task-manager/tasks.json'), 'utf8')).tasks[0]
      .dependencies[0];
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], a).code, 0);
    const post = async () =>
      (await (await fetch(`http://localhost:${port}/api/v1/projects/aaaa5530/tasks`)).json()).tasks[0].derived;
    const next = async () =>
      (await (await fetch(`http://localhost:${port}/api/projects`)).json()).projects
        .find((p) => p.id === 'aaaa5530')
        .summary.next.map((t) => t.key);

    // Read once while ATM-1 is open: LFB-1 waits for it
    let derived = await post();
    assert.equal(derived.ready, false);
    assert.deepEqual(derived.waiting_for, [ref]);
    assert.deepEqual(await next(), []);

    // Done in its own project: the same server says LFB-1 is ready, in its tasks and on the overview
    assert.equal(atm(['task', 'state', 'ATM-1', 'in_progress'], b).code, 0);
    assert.equal(atm(['task', 'state', 'ATM-1', 'done'], b).code, 0);
    derived = await post();
    assert.equal(derived.ready, true, JSON.stringify(derived));
    assert.deepEqual(derived.waiting_for, []);
    assert.equal(derived.foreign[ref].kind, 'done');
    assert.deepEqual(await next(), ['LFB-1']);
    atm(['service', 'stop'], a);
  });

  test('a poll with its ETag sees a change in a project its tasks name, and still gets a 304 for anything else (T-554)', async () => {
    const atm = atmIn(home());
    const keyed = (id, name, key) => {
      const root = project({
        meta: { id, project: name },
        tasks: [
          {
            id: 'T-1',
            name: `${name}'s first`,
            type: 'feature',
            status: 'todo',
          },
        ],
      });
      assert.equal(atm(['db', 'migrate'], root).code, 0);
      assert.equal(atm(['project', 'key', 'set', key], root).code, 0);
      assert.equal(atm(['workspace', 'add-project'], root).code, 0);
      return root;
    };
    const b = keyed('bbbb5540', 'Tool', 'ATM');
    const c = keyed('cccc5540', 'Client', 'CLI');
    const a = keyed('aaaa5540', 'Blog', 'LFB');
    assert.equal(atm(['task', 'edit', 'LFB-1', '--add-dep', 'ATM-1'], a).code, 0);
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], a).code, 0);
    const base = `http://localhost:${port}`;
    // A poll as the page makes it: with the ETag of its last answer
    const poll = async (url, tag) => {
      const response = await fetch(`${base}${url}`, tag ? { headers: { 'if-none-match': tag } } : {});
      return {
        status: response.status,
        tag: response.headers.get('etag'),
        body: response.status === 200 ? await response.json() : null,
      };
    };
    const tasks = '/api/v1/projects/aaaa5540/tasks';
    const overview = '/api/projects';

    let t = await poll(tasks);
    let o = await poll(overview);
    assert.equal(t.status, 200);
    assert.equal(t.body.tasks[0].derived.ready, false);
    // Nothing changed: 304s
    assert.equal((await poll(tasks, t.tag)).status, 304);
    assert.equal((await poll(overview, o.tag)).status, 304);

    // A change in a project LFB names: a 200 with the new values, on the tasks and on the overview
    assert.equal(atm(['task', 'state', 'ATM-1', 'in_progress'], b).code, 0);
    assert.equal(atm(['task', 'state', 'ATM-1', 'done'], b).code, 0);
    let again = await poll(tasks, t.tag);
    assert.equal(again.status, 200);
    assert.equal(again.body.tasks[0].derived.ready, true);
    t = again;
    const overviewAgain = await poll(overview, o.tag);
    assert.equal(overviewAgain.status, 200);
    o = overviewAgain;

    // A change in a project LFB doesn't name: still a 304 for its tasks (the overview lists it, so it changes there)
    assert.equal(atm(['task', 'note', 'CLI-1', 'unrelated'], c).code, 0);
    assert.equal((await poll(tasks, t.tag)).status, 304);

    // A new reference changes LFB's own data, then a change in the project it now names is seen too
    assert.equal(atm(['task', 'edit', 'LFB-1', '--add-related', 'CLI-1'], a).code, 0);
    t = await poll(tasks, t.tag);
    assert.equal(t.status, 200);
    assert.equal((await poll(tasks, t.tag)).status, 304);
    assert.equal(atm(['task', 'note', 'CLI-1', 'now it matters'], c).code, 0);
    assert.equal((await poll(tasks, t.tag)).status, 200);
    atm(['service', 'stop'], a);
  });

  test('api/v1/projects/<id>/tasks reads a malformed task file as far as it can, and says what is wrong (T-377)', async () => {
    const atm = atmIn(home());
    const task = (id, extra = {}) => ({
      id,
      name: `Task ${id}`,
      type: 'feature',
      status: 'todo',
      ...extra,
    });
    const root = project({
      meta: { id: 'dddd4444', project: 'Broken', priorities: [] },
      tasks: [task('T-1'), 'not a task', task('T-2', { dependencies: 'T-1' })],
    });
    assert.equal(atm(['workspace', 'add-project'], root).code, 0);
    // Every atm command still refuses it
    assert.notEqual(atm(['task', 'list'], root).code, 0);
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const response = await fetch(`http://localhost:${port}/api/v1/projects/dddd4444/tasks`);
    assert.equal(response.status, 200);
    const body = await response.json();
    assert.deepEqual(
      body.tasks.map((v) => [v.task.id, v.derived.ready, v.derived.problems]),
      [
        ['T-1', true, undefined],
        ['T-2', false, ["its dependencies aren't a list of task IDs (shown with the IDs that can be read)"]],
      ],
    );
    assert.equal(body.problems.length, 2); // the entry left out, and the priorities
    assert.match(body.problems.join('\n'), /isn't a task/);
    assert.match(body.problems.join('\n'), /meta\.priorities/);
    // The vocabulary as atm resolved it (ATM-718): the priorities it couldn't use are the defaults, the rest the
    // project's; the dashboard shows this and the problems, never meta again
    assert.deepEqual(
      body.vocabulary.priorities.map((p) => p.id),
      ['P0', 'P1', 'P2', 'P3'],
    );
    assert.equal(body.vocabulary.default_priority, 'P2');
    assert.deepEqual(
      body.vocabulary.statuses.map((s) => `${s.id}:${s.kind}`),
      ['todo:todo', 'in_progress:active', 'in_review:review', 'blocked:blocked', 'done:done', 'skipped:skipped'],
    );
    atm(['service', 'stop'], root);
  });

  test('a busy port moves the server to the next free one', async () => {
    const atm = atmIn(home());
    const root = project();
    const port = ports();
    const blocker = net.createServer();
    await new Promise((resolve) => blocker.listen(port, '127.0.0.1', resolve));
    try {
      const started = atm(['service', '--port', String(port)], root);
      assert.equal(portOf(started.stdout), port + 1, started.stdout + started.stderr);
    } finally {
      blocker.close();
      atm(['service', 'stop'], root);
    }
  });

  test('a stale record (process gone) is cleaned up, and start works', () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project();
    const port = ports();
    const stale = {
      pid: 999999,
      port,
      version: '0.0.0',
      build: 'x',
      started_at: 'x',
    };
    fs.writeFileSync(path.join(atmHome, 'server.json'), JSON.stringify(stale));
    assert.match(atm(['service', 'status'], root).stdout, /^Dashboard server is not running\.\n/);
    assert.equal(record(atmHome), null);
    fs.writeFileSync(path.join(atmHome, 'server.json'), JSON.stringify(stale));
    assert.match(atm(['service', '--port', String(port)], root).stdout, /Dashboard server started/);
    assert.notEqual(record(atmHome).pid, 999999);
    atm(['service', 'stop'], root);
  });

  test('stop never kills a process that is not the recorded server', () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project();
    const port = ports();
    const sleeper = spawn('sleep', ['30'], { stdio: 'ignore' });
    cleanups.push(() => sleeper.kill());
    const fake = {
      pid: sleeper.pid,
      port,
      version: '0.0.0',
      build: 'x',
      started_at: 'x',
    };
    fs.writeFileSync(path.join(atmHome, 'server.json'), JSON.stringify(fake));
    assert.match(atm(['service', 'stop'], root).stdout, /not running \(removed a stale record for pid \d+\)/);
    assert.equal(alive(sleeper.pid), true);

    // Another user's (another ATM_HOME's) real server, wrongly recorded as ours
    const otherHome = home();
    atmIn(otherHome)(['service', '--port', String(port + 1)], root);
    const theirs = record(otherHome);
    fs.writeFileSync(path.join(atmHome, 'server.json'), JSON.stringify({ ...theirs, pid: sleeper.pid }));
    assert.match(atm(['service', 'stop'], root).stdout, /removed a stale record/);
    assert.equal(alive(theirs.pid), true);
    atmIn(otherHome)(['service', 'stop'], root);
    assert.equal(alive(theirs.pid), false);
  });

  test('a record naming another atm folder’s live server is not ours, and stop leaves that server (T-501)', async () => {
    // As on a machine where the state folder moved from ~/.agentic-task-manager with the record, while an older atm
    // still runs its server for the old folder: the record names that server, its own pid and port
    const atmHome = home();
    const otherHome = home();
    const root = project();
    const port = ports();
    atmIn(otherHome)(['service', '--port', String(port)], root);
    const theirs = record(otherHome);
    fs.writeFileSync(path.join(atmHome, 'server.json'), JSON.stringify(theirs));
    const atm = atmIn(atmHome);
    const status = JSON.parse(atm(['service', 'status', '--json', '--port', String(port)], root).stdout);
    assert.equal(status.running, false);
    assert.deepEqual(status.unrecorded, []);
    // Only the platform's state folder looks for an older atm's server (on ~/.agentic-task-manager); never one set
    // with ATM_HOME, as here, so a test or another setup never reports the user's own servers
    assert.deepEqual(status.older_atms, []);
    assert.equal(fs.existsSync(path.join(atmHome, 'server.json')), false, 'the record went');
    fs.writeFileSync(path.join(atmHome, 'server.json'), JSON.stringify(theirs));
    assert.match(atm(['service', 'stop', '--port', String(port)], root).stdout, /removed a stale record/);
    assert.equal(alive(theirs.pid), true, 'another folder’s server is never stopped');
    atmIn(otherHome)(['service', 'stop'], root);
    assert.equal(alive(theirs.pid), false);
  });

  test('keeps serving after the directory it was started from is deleted', async () => {
    const atm = atmIn(home());
    const root = project(TASKS, { 'sub/x.txt': 'x' });
    const port = ports();
    atm(['service', '--port', String(port)], path.join(root, 'sub'));
    removeDir(path.join(root, 'sub'));
    assert.equal((await fetch(`http://localhost:${port}/api/v1/projects/abcd1234/tasks`)).status, 200);
    atm(['service', 'stop'], root);
  });

  /** Another install's atm, as a stand-in: `service --port P` starts a server that answers as an atm server of
   * `version` and `build` (whoami, the page's build tag), records itself in ATM_HOME as atm does, and stops on
   * SIGTERM; anything else does nothing. */
  function pluginAt(version, build = 'old-build') {
    const server = `
      const fs = require('fs'), http = require('http'), path = require('path');
      const { PORT, VERSION, BUILD, HOME_ID, ATM_HOME } = process.env;
      const record = path.join(ATM_HOME, 'server.json');
      const port = Number(PORT);
      http.createServer((q, s) => {
        if (q.url === '/__atm/whoami') {
          s.setHeader('content-type', 'application/json');
          s.end(JSON.stringify({ atm: true, pid: process.pid, port, version: VERSION, build: BUILD, home: HOME_ID }));
        } else s.end('<meta name="atm-dashboard-build" content="' + BUILD + '">');
      }).listen(port, () => fs.writeFileSync(record, JSON.stringify({ pid: process.pid, port, version: VERSION,
        build: BUILD, plugin_root: '/another/install', home: HOME_ID, started_at: new Date().toISOString() })));
      process.on('SIGTERM', () => {
        try { if (JSON.parse(fs.readFileSync(record, 'utf8')).pid === process.pid) fs.rmSync(record); } catch {}
        process.exit(0);
      });`;
    // Starts the server detached and waits for its record, so the run is over once the server is up
    const launcher = `
      const { spawn } = require('child_process'), fs = require('fs'), path = require('path');
      const record = path.join(process.env.ATM_HOME, 'server.json');
      fs.rmSync(record, { force: true });
      spawn(process.execPath, ['-e', process.env.SERVER], { detached: true, stdio: 'ignore' }).unref();
      const start = Date.now();
      const wait = setInterval(() => {
        if (fs.existsSync(record)) { clearInterval(wait); process.exit(0); }
        if (Date.now() - start > 10000) { console.error('the stand-in server did not start'); process.exit(1); }
      }, 20);`;
    return (args, cwd, atmHome) => {
      if (args[0] !== 'service' || args[1] !== '--port') return { status: 0, stdout: '', stderr: '' };
      return spawnSync(process.execPath, ['-e', launcher], {
        cwd,
        encoding: 'utf8',
        env: {
          ...baseEnv(),
          ATM_HOME: atmHome,
          SERVER: server,
          PORT: args[2],
          VERSION: version,
          BUILD: build,
          HOME_ID: homeId(atmHome),
        },
      });
    };
  }

  /** That a run of another install's atm worked, with its stderr (and the server's log) when it didn't */
  const succeeded = (r) => assert.equal(r.status, 0, r.stderr);

  const whoami = async (port) => (await fetch(`http://localhost:${port}/__atm/whoami`)).json();
  /** The build in the <meta> of the page the server serves. */
  const pageBuild = async (port) =>
    /name="atm-dashboard-build" content="([^"]*)"/.exec(await (await fetch(`http://localhost:${port}/`)).text())?.[1];

  test("the page's build is the build whoami reports, so a current page never offers a reload", async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project();
    const port = ports();
    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    assert.equal(await pageBuild(port), PLUGIN_BUILD);
    assert.equal((await whoami(port)).build, await pageBuild(port));
    atm(['service', 'stop'], root);
  });

  test("another install of the same version doesn't take the server over, so they don't restart it in turn", async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project();
    const port = ports();
    const other = pluginAt(PLUGIN_VERSION, 'other-build');
    succeeded(other(['service', '--port', String(port)], root, atmHome));
    const pid = record(atmHome).pid;
    assert.equal(atm(['service', '--refresh'], root).stdout, '');
    assert.equal(atm(['project', 'status'], root).code, 0);
    assert.equal(record(atmHome).pid, pid, 'left alone');
    assert.equal(other(['service', '--refresh'], root, atmHome).stdout, '');
    assert.equal(record(atmHome).pid, pid);
    assert.equal((await whoami(port)).build, await pageBuild(port));
    atm(['service', 'stop'], root);
  });

  test('serve --refresh restarts a server with an older dashboard, on the same port', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project();
    const port = ports();
    succeeded(pluginAt('0.0.1')(['service', '--port', String(port)], root, atmHome));
    const old = await whoami(port);
    assert.equal(old.version, '0.0.1');
    const refreshed = atm(['service', '--refresh'], root);
    assert.equal(refreshed.code, 0, refreshed.stderr);
    assert.equal(
      refreshed.stdout,
      `Dashboard server restarted with dashboard ${PLUGIN_VERSION}: http://localhost:${port}/\n`,
    );
    const now = await whoami(port);
    assert.deepEqual([now.version, now.build, now.port], [PLUGIN_VERSION, PLUGIN_BUILD, port]);
    assert.notEqual(now.pid, old.pid);
    assert.equal(alive(old.pid), false);
    atm(['service', 'stop'], root);
  });

  test('serve --refresh leaves a current or newer server alone, and starts none', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project();
    const port = ports();
    assert.equal(atm(['service', '--refresh'], root).stdout, '');
    assert.equal(record(atmHome), null, 'nothing started');

    assert.equal(atm(['service', '--port', String(port)], root).code, 0);
    const current = record(atmHome).pid;
    assert.equal(atm(['service', '--refresh'], root).stdout, '');
    assert.equal(record(atmHome).pid, current);
    atm(['service', 'stop'], root);

    // A newer plugin's server (another session already updated) is never downgraded
    succeeded(pluginAt('99.0.0')(['service', '--port', String(port + 1)], root, atmHome));
    const newer = record(atmHome).pid;
    assert.equal(atm(['service', '--refresh'], root).stdout, '');
    assert.equal(atm(['project', 'status'], root).code, 0);
    assert.equal(record(atmHome).pid, newer);
    atm(['service', 'stop'], root);
  });

  test('any atm command, and the PostToolUse hook, bring an outdated server along', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project();
    const port = ports();
    const older = pluginAt('0.0.1');
    succeeded(older(['service', '--port', String(port)], root, atmHome));
    const status = atm(['project', 'status'], root);
    assert.equal(status.code, 0, status.stderr);
    assert.doesNotMatch(status.stdout, /restarted/, 'the command prints only its own output');
    assert.equal((await whoami(port)).version, PLUGIN_VERSION);
    atm(['service', 'stop'], root);

    succeeded(older(['service', '--port', String(port + 1)], root, atmHome));
    const hook = atm(['claim', 'heartbeat', '--auto'], root);
    assert.equal(hook.stdout + hook.stderr, '');
    assert.equal((await whoami(port + 1)).version, PLUGIN_VERSION);
    atm(['service', 'stop'], root);
  });

  /** A stand-in for a 0.10.0-0.14.0 per-project server: answers whoami with `folder` and its own pid. */
  async function oldServer(folder) {
    const port = ports();
    const script = `require('http').createServer((q, s) => s.end(JSON.stringify({ atm: true, folder: ${JSON.stringify(
      folder,
    )}, pid: process.pid }))).listen(${port}, '127.0.0.1')`;
    const child = spawn(process.execPath, ['-e', script], { stdio: 'ignore' });
    cleanups.push(() => child.kill());
    for (let i = 0; i < 100 && !(await fetch(`http://localhost:${port}/__atm/whoami`).catch(() => null)); i++) {
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    return { pid: child.pid, port };
  }

  // Not on Windows: there no record counts as the user's own (no file owners, migrate.rs `owned_by_user`), so an old
  // server is never contacted, only its record removed
  const unixOwners = process.platform === 'win32' && 'Windows has no file owners: an old server is never contacted';
  test("migrate stops a project's old per-project server, and only that project's", { skip: unixOwners }, async () => {
    const atm = atmIn(home());
    const root = project();
    const taskDir = path.join(root, '.agentic-task-manager');
    const mine = await oldServer(taskDir);
    fs.writeFileSync(path.join(taskDir, '.server.json'), JSON.stringify({ ...mine, folder: taskDir }));
    fs.writeFileSync(path.join(taskDir, 'tasks-dashboard.html'), 'old copy');
    const r = atm(['db', 'migrate'], root);
    assert.match(r.stdout, new RegExp(`stopped its old dashboard server \\(pid ${mine.pid}\\)`));
    for (let i = 0; i < 50 && alive(mine.pid); i++) await new Promise((resolve) => setTimeout(resolve, 50));
    assert.equal(alive(mine.pid), false);
    assert.equal(fs.existsSync(path.join(taskDir, '.server.json')), false);
    assert.equal(fs.existsSync(path.join(taskDir, 'tasks-dashboard.html')), false);

    // A record pointing at another project's server: the record goes, the server stays
    const theirs = await oldServer('/somewhere/else/.agentic-task-manager');
    fs.writeFileSync(path.join(taskDir, '.server.json'), JSON.stringify({ ...theirs, folder: taskDir }));
    assert.doesNotMatch(atm(['db', 'migrate'], root).stdout, /stopped/);
    assert.equal(alive(theirs.pid), true);
    assert.equal(fs.existsSync(path.join(taskDir, '.server.json')), false);
  });

  test('migrates an old docs/tasks.json before serving', () => {
    const atm = atmIn(home());
    const root = makeProject({
      commit: true,
      files: { 'docs/tasks.json': TASKS },
    });
    cleanups.push(() => removeDir(root));
    const r = atm(['service', '--port', String(ports())], root);
    assert.match(r.stdout, /Moved docs\/tasks.json to .agentic-task-manager\/tasks.json/);
    assert.match(r.stdout, /\/projects\/abcd1234/);
    atm(['service', 'stop'], root);
  });

  test('--dir shows another project: start, status and stop from elsewhere', async () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = project();
    const elsewhere = makeProject({});
    cleanups.push(() => removeDir(elsewhere));
    const port = ports();
    const started = atm(['service', '--dir', root, '--port', String(port)], elsewhere);
    assert.equal(started.code, 0, started.stderr);
    assert.match(started.stdout, new RegExp(`started: http://localhost:${port}/projects/abcd1234`));
    assert.match(atm(['service', 'status', '--dir', root], elsewhere).stdout, new RegExp(`localhost:${port}/`));
    assert.match(atm(['service', 'stop', '--dir', root], elsewhere).stdout, /Dashboard server stopped/);
    assert.equal(record(atmHome), null);
    assert.equal(atm(['service', 'status', '--dir', path.join(root, 'nope')], elsewhere).code, 2);
  });

  test('--all starts the server for the overview, from anywhere', async () => {
    const atm = atmIn(home());
    const elsewhere = makeProject({});
    cleanups.push(() => removeDir(elsewhere));
    const port = ports();
    const started = atm(['service', '--all', '--port', String(port)], elsewhere);
    assert.equal(started.code, 0, started.stderr);
    assert.equal(started.stdout, `Dashboard server started: http://localhost:${port}/\n`);
    assert.deepEqual((await (await fetch(`http://localhost:${port}/api/projects`)).json()).projects, []);
    atm(['service', 'stop'], elsewhere);
  });

  test('a project that opted out is not listed; the overview is shown', () => {
    const atm = atmIn(home());
    const root = project({
      meta: { id: 'abcd1234', dashboard: { listed: false } },
      tasks: [],
    });
    const port = ports();
    const started = atm(['service', '--port', String(port)], root);
    assert.match(started.stdout, /isn't listed on the dashboard/);
    assert.match(started.stdout, new RegExp(`started: http://localhost:${port}/\n`));
    atm(['service', 'stop'], root);
  });

  test('without a task file: an error, nothing started', () => {
    const atmHome = home();
    const atm = atmIn(atmHome);
    const root = makeProject({ git: true });
    cleanups.push(() => removeDir(root));
    const r = atm(['service'], root);
    assert.equal(r.code, 1);
    assert.match(r.stderr, /no tasks.json to serve/);
    assert.equal(record(atmHome), null);
    assert.equal(atm(['service', 'restart'], root).code, 2);
  });
});

// A project on sidedb and on files, served. The page's long poll (ATM-1213): a wait for the project's changes is
// answered as soon as another process changes it, by sidedb's change feed or the files' watcher, long before the
// server would answer it anyway. The page's search (ATM-1214), below
describe('a wait for changes and a search (ATM-1213, ATM-1214)', () => {
  for (const [store, config] of [
    ['sidedb', 'store = sidedb\nvcs = git\nreviews = folder\n'],
    ['files', 'vcs = git\nreviews = folder\n'],
  ]) {
    test(`on ${store}: answered when another atm adds a task`, async () => {
      const atm = atmIn(home());
      const root = makeProject({
        files: {
          '.agentic-task-manager/config': config,
          'meta.json': { project: 'Live', key: 'LIV', review: 'none' },
        },
        git: true,
      });
      cleanups.push(() => removeDir(root));
      const init = atm(['db', 'init', '--meta-file', 'meta.json'], root);
      assert.equal(init.code, 0, init.stderr);
      const port = ports();
      const started = atm(['service', '--port', String(port)], root);
      assert.equal(started.code, 0, started.stderr);
      try {
        const listed = await (await fetch(`http://localhost:${port}/api/projects`)).json();
        const id = listed.projects[0].id;
        const asked = Date.now();
        const waiting = fetch(`http://localhost:${port}/api/v2/workspaces/default/changes?project=${id}`);
        // The request reaches the server, which subscribes, before the other process writes
        await new Promise((resolve) => setTimeout(resolve, 1000));
        const added = atm(['task', 'add', '--name', 'From elsewhere', '--type', 'feature'], root);
        assert.equal(added.code, 0, added.stderr);
        const answer = await waiting;
        assert.equal(answer.status, 204);
        assert.ok(Date.now() - asked < 20_000, `answered after ${Date.now() - asked} ms`);
        // The page reads again and has it
        const tasks = await (await fetch(`http://localhost:${port}/api/v1/projects/${id}/tasks`)).json();
        assert.deepEqual(
          tasks.tasks.map((view) => view.task.name),
          ['From elsewhere'],
        );
        // A project the workspace doesn't list is refused at once
        const unknown = await fetch(`http://localhost:${port}/api/v2/workspaces/default/changes?project=zzzz9999`);
        assert.equal(unknown.status, 404);
      } finally {
        atm(['service', 'stop'], root);
      }
    });

    // The page's search (ATM-1214): the tasks route's ?search=, from sidedb's full-text index on sidedb and by the same
    // syntax in memory on files, the same tasks found on both; a text that isn't a search is a 400 with its words
    test(`on ${store}: the tasks route answers a search and a page and says whether an archive is kept, the tally route counts them, the task route reads one, the graph route draws them, the work route their agents' work, the history route their times, the clashes route none, the sync route how syncing went`, async () => {
      const atm = atmIn(home());
      const root = makeProject({
        files: {
          '.agentic-task-manager/config': config,
          'meta.json': { project: 'Found', key: 'FND', review: 'none' },
        },
        git: true,
      });
      cleanups.push(() => removeDir(root));
      assert.equal(atm(['db', 'init', '--meta-file', 'meta.json'], root).code, 0);
      for (const [name, description] of [
        ['Parse the config', 'Read it'],
        ['Docs', 'Explain the config file'],
        ['Configure CI', 'Pipelines'],
      ]) {
        const added = atm(['task', 'add', '--name', name, '--type', 'feature', '--description', description], root);
        assert.equal(added.code, 0, added.stderr);
      }
      const linked = atm(['task', 'edit', 'FND-3', '--add-dep', 'FND-1'], root);
      assert.equal(linked.code, 0, linked.stderr);
      const started = atm(['task', 'state', 'FND-2', 'in_progress'], root);
      assert.equal(started.code, 0, started.stderr);
      const port = ports();
      assert.equal(atm(['service', '--port', String(port)], root).code, 0);
      try {
        const listed = await (await fetch(`http://localhost:${port}/api/projects`)).json();
        const url = (search) =>
          `http://localhost:${port}/api/v1/projects/${listed.projects[0].id}/tasks?search=${encodeURIComponent(search)}`;
        const found = async (search) => {
          const answer = await fetch(url(search));
          assert.equal(answer.status, 200, search);
          return (await answer.json()).tasks.map((view) => view.task.key);
        };
        assert.deepEqual(await found('config'), ['FND-1', 'FND-2']);
        assert.deepEqual(await found('config*'), ['FND-1', 'FND-2', 'FND-3']);
        assert.deepEqual(await found('config NOT file'), ['FND-1']);
        assert.deepEqual(await found('missing'), []);
        // Whether it keeps an archive, for the page's archive views (ATM-1216): sidedb keeps none
        const all = await (await fetch(url('config'))).json();
        assert.equal(all.archive, store === 'sidedb' ? 'not_needed' : 'kept');
        // How its syncing has gone, for the sync line (ATM-1215): on sidedb a replica with no remote, never synced and
        // never failed; none on files
        const synced = await fetch(`http://localhost:${port}/api/v1/projects/${listed.projects[0].id}/sync`);
        assert.equal(synced.status, 200);
        const { sync } = await synced.json();
        if (store === 'sidedb') assert.deepEqual([sync.state, sync.last_failure], ['never_synced', null]);
        else assert.equal(sync, null);
        // A page of the tasks and their total (ATM-1220): the same on both stores; a page out of range is a 400
        const tasksUrl = `http://localhost:${port}/api/v1/projects/${listed.projects[0].id}/tasks`;
        const paged = async (query) => {
          const body = await (await fetch(`${tasksUrl}?${query}`)).json();
          return [body.tasks.map((view) => view.task.key), body.total];
        };
        assert.deepEqual(await paged('sort=key&limit=2'), [['FND-1', 'FND-2'], 3]);
        assert.deepEqual(await paged('sort=key&offset=2&limit=2'), [['FND-3'], 3]);
        assert.deepEqual(await paged('search=config&sort=key&limit=1'), [['FND-1'], 2]);
        // A page of none (ATM-1218): the project's facts and the total, no task
        assert.deepEqual(await paged('limit=0'), [[], 3]);
        assert.equal((await fetch(`${tasksUrl}?limit=1001`)).status, 400);
        // The tally (ATM-1221): the same on both stores, of the tasks by default and of the inbox when named
        const tallyUrl = `http://localhost:${port}/api/v1/projects/${listed.projects[0].id}/tally`;
        const tally = await (await fetch(tallyUrl)).json();
        assert.equal(tally.working.tasks, 3);
        assert.deepEqual(
          tally.working.sprints.map((s) => [s.sprint, s.tasks]),
          [[null, 3]],
        );
        assert.deepEqual(tally.archived.sprints, []);
        assert.equal((await (await fetch(`${tallyUrl}?collection=inbox`)).json()).working.tasks, 0);
        assert.equal((await fetch(`${tallyUrl}?collection=nope`)).status, 400);
        // The page's filters (ATM-1234): the same on both stores, each group any of its values, the groups together;
        // the tally's facets count each group's values among the tasks the other groups keep
        assert.deepEqual(await paged('sort=key&status=todo&status=in_progress'), [['FND-1', 'FND-2', 'FND-3'], 3]);
        assert.deepEqual(await paged('sort=key&type=bug&type=feature&status=todo'), [['FND-1', 'FND-3'], 2]);
        assert.deepEqual(await paged('sort=key&type=bug'), [[], 0]);
        const faceted = (await (await fetch(`${tallyUrl}?status=todo&type=feature`)).json()).working.facets;
        assert.deepEqual(faceted.status, {
          tasks: 3,
          values: [
            { value: 'in_progress', tasks: 1 },
            { value: 'todo', tasks: 2 },
          ],
          none: 0,
        });
        assert.deepEqual(faceted.type, { tasks: 2, values: [{ value: 'feature', tasks: 2 }], none: 0 });
        assert.equal((await fetch(`${tallyUrl}?sprint=Nope`)).status, 400);
        // A list or a board column a page at a time (ATM-1237): the same on both stores, its orders, the tasks with no
        // label, and its kinds before the cut; the tally's matching and each facet's none
        assert.deepEqual(await paged('sort=ready_first&limit=2'), [['FND-1', 'FND-2'], 3]);
        assert.deepEqual(await paged('sort=recently_started&limit=1'), [['FND-2'], 3]);
        assert.deepEqual(await paged('sort=key&label=%3Anone'), [['FND-1', 'FND-2', 'FND-3'], 3]);
        const kinds = (await (await fetch(`${tasksUrl}?limit=1`)).json()).kinds;
        assert.deepEqual([kinds.todo, kinds.active], [2, 1]);
        // The page from sidedb's index on sidedb (ATM-1252), the same as in memory on files: by priority (none is the
        // default, P2), a label or none, a priority, ready and blocked (FND-3 waits on FND-1)
        const edited = atm(['task', 'edit', 'FND-3', '--add-label', 'ui', '--priority', 'P0'], root);
        assert.equal(edited.code, 0, edited.stderr);
        assert.deepEqual(await paged('sort=priority'), [['FND-3', 'FND-1', 'FND-2'], 3]);
        assert.deepEqual(await paged('sort=key&label=ui'), [['FND-3'], 1]);
        assert.deepEqual(await paged('sort=key&label=ui&label=%3Anone'), [['FND-1', 'FND-2', 'FND-3'], 3]);
        assert.deepEqual(await paged('sort=key&priority=P2'), [['FND-1', 'FND-2'], 2]);
        assert.deepEqual(await paged('sort=ready_first&ready=true'), [['FND-1'], 1]);
        assert.deepEqual(await paged('sort=key&blocked=true'), [['FND-3'], 1]);
        assert.deepEqual(await paged('sort=priority&offset=1&limit=1'), [['FND-1'], 3]);
        const counted = (await (await fetch(`${tallyUrl}?status=todo`)).json()).working.facets;
        // FND-3 given a label above: only FND-1 of the two to do has no label
        assert.deepEqual([counted.matching, counted.label.none, counted.sprint.none], [2, 1, 2]);
        // One task's view by its key, with the tasks it links (ATM-1222, ATM-1239): the same on both stores; a key
        // of no task a 404
        const task = async (key) => (await fetch(`${tasksUrl}/${key}`)).json();
        const three = await task('FND-3');
        assert.equal(three.task.name, 'Configure CI');
        assert.deepEqual(
          three.derived.linked.map((l) => [l.key, l.name, l.archived]),
          [['FND-1', 'Parse the config', false]],
        );
        assert.deepEqual(
          (await task('FND-1')).derived.linked.map((l) => l.key),
          ['FND-3'],
        );
        assert.equal((await fetch(`${tasksUrl}/FND-9`)).status, 404);
        // A page's views carry them too (ATM-1239), so a card shows its dependencies with no other task loaded
        const listed3 = (await (await fetch(`${tasksUrl}?sort=key&limit=3`)).json()).tasks;
        assert.deepEqual(
          listed3.map((v) => (v.derived.linked ?? []).map((l) => l.key)),
          [['FND-3'], [], ['FND-1']],
        );
        // The graph (ATM-1224): the same on both stores, each task's node and its edges, nothing of its text
        const graphUrl = `http://localhost:${port}/api/v1/projects/${listed.projects[0].id}/graph`;
        const graph = await (await fetch(graphUrl)).json();
        const node = (key) => graph.working.find((n) => n.key === key);
        assert.deepEqual(
          graph.working.map((n) => n.key),
          ['FND-1', 'FND-2', 'FND-3'],
        );
        assert.deepEqual(node('FND-3').dependencies, [node('FND-1').id]);
        assert.equal(node('FND-1').description, undefined);
        assert.deepEqual(graph.archived, []);
        // The agents' work (ATM-1231): the same on both stores, only the task started, its node with its work going
        // on now, nothing of its text
        const workUrl = `http://localhost:${port}/api/v1/projects/${listed.projects[0].id}/work`;
        const work = await (await fetch(workUrl)).json();
        assert.deepEqual(
          work.working.map((n) => [n.key, n.work.live, n.work.spans.length]),
          [['FND-2', true, 1]],
        );
        assert.equal(work.working[0].description, undefined);
        assert.deepEqual(work.archived, []);
        // The clashes (ATM-1219): none on either store (one replica); a settlement without the session token is refused,
        // and with it a clash of no such name is the store's refusal: none kept on files, a name that is none on sidedb
        const origin = `http://localhost:${port}`;
        const id = listed.projects[0].id;
        // The history (ATM-1232): the same on both stores, each task's node with its times, nothing of its text
        const history = await (await fetch(`${origin}/api/v1/projects/${id}/history`)).json();
        assert.deepEqual(
          history.working.map((n) => [n.key, Boolean(n.created_at), Boolean(n.started_at)]),
          [
            ['FND-1', true, false],
            ['FND-2', true, true],
            ['FND-3', true, false],
          ],
        );
        assert.equal(history.working[0].description, undefined);
        assert.deepEqual(history.archived, []);
        const clashes = await (await fetch(`${origin}/api/v1/projects/${id}/clashes`)).json();
        assert.deepEqual(clashes, { clashes: [] });
        const page = await (await fetch(`${origin}/projects/${id}/list`)).text();
        const token = /<meta name="atm-session" content="([0-9a-f]{64})">/.exec(page)?.[1];
        const settle = (session) =>
          fetch(`${origin}/api/v2/workspaces/default/projects/${id}/settlements`, {
            method: 'POST',
            headers: { Origin: origin, 'Content-Type': 'application/json', 'X-Atm-Session': session },
            body: JSON.stringify({ clash: 'nonsense' }),
          });
        assert.equal((await settle('')).status, 403);
        assert.equal((await settle(token)).status, store === 'sidedb' ? 400 : 404);
        const refused = await fetch(url('name:config'));
        assert.equal(refused.status, 400);
        assert.match((await refused.json()).error, /:/);
      } finally {
        atm(['service', 'stop'], root);
      }
    });
  }
});

// A page's views on sidedb, worked out from the page's tasks and those they name alone (ATM-1255), are the files'
// views, worked out from the whole list: readiness, what a task waits for, the tasks pointing at it, those it links,
// its sprint
describe('a page from its tasks alone (ATM-1255)', () => {
  test('the same views on sidedb as on files', async () => {
    const shown = {};
    for (const [store, config] of [
      ['sidedb', 'store = sidedb\nvcs = git\nreviews = folder\n'],
      ['files', 'vcs = git\nreviews = folder\n'],
    ]) {
      const atm = atmIn(home());
      const root = makeProject({
        files: {
          '.agentic-task-manager/config': config,
          'meta.json': { project: 'Page', key: 'PGE', review: 'none', sprints: [{ id: 'S1', state: 'active' }] },
        },
        git: true,
      });
      cleanups.push(() => removeDir(root));
      assert.equal(atm(['db', 'init', '--meta-file', 'meta.json'], root).code, 0);
      for (const name of ['One', 'Two', 'Three', 'Four', 'Five']) {
        const added = atm(['task', 'add', '--name', name, '--type', 'feature', '--sprint', 'S1'], root);
        assert.equal(added.code, 0, added.stderr);
      }
      for (const edit of [
        ['PGE-2', '--add-dep', 'PGE-1'],
        ['PGE-3', '--add-dep', 'PGE-2', '--add-related', 'PGE-1'],
        ['PGE-5', '--add-dep', 'PGE-4'],
      ]) {
        const edited = atm(['task', 'edit', ...edit], root);
        assert.equal(edited.code, 0, edited.stderr);
      }
      assert.equal(atm(['task', 'state', 'PGE-1', 'in_progress'], root).code, 0);
      assert.equal(atm(['task', 'state', 'PGE-4', 'in_progress'], root).code, 0);
      assert.equal(atm(['task', 'state', 'PGE-4', 'done', '--note', 'Done'], root).code, 0);
      const port = ports();
      assert.equal(atm(['service', '--port', String(port)], root).code, 0);
      try {
        const listed = await (await fetch(`http://localhost:${port}/api/projects`)).json();
        const tasksUrl = `http://localhost:${port}/api/v1/projects/${listed.projects[0].id}/tasks`;
        const views = async (query) => {
          const body = await (await fetch(`${tasksUrl}?${query}`)).json();
          const all = await (await fetch(`${tasksUrl}?sort=key`)).json();
          const keyOf = new Map(all.tasks.map((v) => [v.task.id, v.task.key]));
          const keys = (ids) => (ids ?? []).map((id) => keyOf.get(id) ?? id);
          return [
            body.total,
            body.tasks.map((v) => ({
              key: v.task.key,
              ready: v.derived.ready,
              waiting_for: keys(v.derived.waiting_for),
              required_by: keys(v.derived.required_by),
              related_by: keys(v.derived.related_by),
              linked: (v.derived.linked ?? []).map((l) => l.key),
              sprint: v.derived.sprint,
            })),
          ];
        };
        // The sprints and releases on routes of their own (ATM-1256), the tasks route without them
        const plan = async (route) => {
          const answer = await fetch(tasksUrl.replace(/tasks$/, route));
          assert.equal(answer.status, 200, route);
          assert.match(answer.headers.get('etag') ?? '', /^"[0-9a-f]{16}"$/, route);
          const { generated_at, ...body } = await answer.json();
          assert.equal(typeof generated_at, 'string');
          return body;
        };
        const page = await (await fetch(`${tasksUrl}?limit=0`)).json();
        shown[store] = {
          key: await views('sort=key&limit=5'),
          board: await views('sort=ready_first&status=todo&limit=2'),
          cut: await views('sort=key&offset=2&limit=2&sprint=S1'),
          sprints: await plan('sprints'),
          releases: await plan('releases'),
          inTasks: ['sprints', 'releases'].filter((part) => part in page),
        };
      } finally {
        atm(['service', 'stop'], root);
      }
    }
    assert.deepEqual(shown.sidedb, shown.files);
    // What the files say, so the comparison compares something
    const [, byKey] = shown.files.key;
    const of = (key) => byKey.find((v) => v.key === key);
    assert.deepEqual(of('PGE-1').required_by, ['PGE-2']);
    assert.deepEqual(of('PGE-1').related_by, ['PGE-3']);
    assert.deepEqual(of('PGE-2').waiting_for, ['PGE-1']);
    assert.deepEqual([of('PGE-5').ready, of('PGE-5').sprint], [true, 'S1']);
    assert.deepEqual(of('PGE-3').linked, ['PGE-2', 'PGE-1']);
    assert.deepEqual(shown.files.board, [3, [{ ...of('PGE-5') }, { ...of('PGE-2') }]]);
    assert.deepEqual(
      shown.files.sprints.sprints.map((s) => [s.id, s.total, s.done]),
      [['S1', 5, 1]],
    );
    assert.deepEqual(shown.files.releases, { releases: [] });
    assert.deepEqual(shown.files.inTasks, []);
  });
});
