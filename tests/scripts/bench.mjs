// How atm and the dashboard cope with large task files (docs/v4/atm-cli.md §7, data-model.md §5): generates 1k- and
// 10k-task files with realistic fields and times
//   --cli        an atm status change (start, then done) and the merge driver on three versions (needs python3)
//   --dashboard  the dashboard's first load and a reload that changes one task, served by atm's own server (needs the
//                build and Playwright's Chromium, as for the e2e tests)
// Prints a table. With --check it fails when a timing is far over its limit: the limits are generous, to catch large
// regressions on slow CI runners, not to measure precisely.
//
// Usage: node tests/scripts/bench.mjs [--cli] [--dashboard] [--check] [--sizes 1000,10000] [--atm <path>]
//        (no --cli or --dashboard: both). `pnpm run bench` in dashboard/ runs both; `cargo make bench` the CLI's as CI
//        checks it, `cargo make bench-profile` the profile on a release atm.
//        node tests/scripts/bench.mjs --profile [--sizes N] [--store files|sidedb]
//        instead: where a status change and an edit spend their time (atm's ATM_TIMINGS), on 10k tasks unless --sizes
//        says, on the task files and on sidedb unless --store names one.
//        node tests/scripts/bench.mjs --page [--check] [--sizes N]
//        instead: a page of the board on 5k tasks unless --sizes says, served on files and on sidedb, its time and
//        whether sidedb read every task for it (ATM-1257); with --check it fails when it did, or the pages differ.
//        node tests/scripts/bench.mjs --stores [--check] [--sizes 1000,10000,50000] [--atm <path>]
//        instead: the same tasks on the task files and on sidedb, each with a remote (ATM-1090): the conversion, a
//        status change, the list, a search, a task in full, an edit, a change shared through git, and the bytes each
//        store takes. Its numbers are in docs/sidedb-benchmark.md, from a release atm (`--atm target/release/atm`).
//        With --check it fails when a timing at 10,000 tasks is far over its limit (STORE_LIMITS), as CI runs it.
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { performance } from 'node:perf_hooks';
import { PRIORITIES, TYPES, at, generate, words } from './fixtures/large-project.mjs';
import { ATM as BUILT, REPO, baseEnv, makeProject, removeDir, tempDir } from './helpers.mjs';

const args = process.argv.slice(2);
const wantCli = args.includes('--cli') || !args.includes('--dashboard');
const wantDashboard = args.includes('--dashboard') || !args.includes('--cli');
const check = args.includes('--check');
/** The atm measured: --atm's (a release build, say), else the suite's */
const ATM = args.includes('--atm') ? path.resolve(args[args.indexOf('--atm') + 1]) : BUILT;
const sizes = (args.includes('--sizes') ? args[args.indexOf('--sizes') + 1] : '1000,10000').split(',').map(Number);

// Seconds; generous on purpose (shared CI runners are slow and noisy)
const LIMITS = {
  1000: { write: 2, merge: 3, load: 10, reload: 5 },
  10000: { write: 8, merge: 20, load: 60, reload: 30 },
};

// Seconds at 10,000 tasks on each store, for --stores --check on the debug build (docs/lean-commands-design.md §3.9):
// about five times a developer machine's, as LIMITS are
const STORE_LIMITS = {
  files: { write: 10, list: 8, search: 12, details: 4, edit: 10, share: 10 },
  sidedb: { convert: 90, write: 1, list: 10, search: 20, details: 1, edit: 1, share: 8 },
};

const json = (data) => JSON.stringify(data, null, 2) + '\n';
const seconds = (ms) => (ms / 1000).toFixed(2);
const median = (xs) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)];

function timeAtm(argv, cwd, env = {}) {
  const t = performance.now();
  const r = spawnSync(ATM, argv, {
    cwd,
    encoding: 'utf8',
    env: { ...baseEnv(), ATM_AGENT: 'bench', ...env },
    // A list of 50,000 tasks
    maxBuffer: 1024 * 1024 * 1024,
  });
  const elapsed = performance.now() - t;
  if (r.status !== 0) throw new Error(`atm ${argv.join(' ')} failed (${r.status}): ${r.stderr}`);
  return elapsed;
}

function benchCli(n) {
  const data = generate(n);
  const root = tempDir('atm-bench-');
  try {
    const dir = path.join(root, '.agentic-task-manager');
    fs.mkdirSync(dir);
    fs.writeFileSync(path.join(dir, 'tasks.json'), json(data));
    const size = fs.statSync(path.join(dir, 'tasks.json')).size;
    // A status change rewrites the whole file under the lock: start a task, then finish it (three rounds)
    const todo = data.tasks.filter((t) => t.status === 'todo').slice(0, 3);
    const writes = [];
    for (const t of todo) {
      // Each round's task depends on the previous one, which the round before finished
      writes.push(
        timeAtm(['task', 'state', t.id, 'in_progress'], root),
        timeAtm(['task', 'state', t.id, 'done'], root),
      );
    }
    // The merge driver parses three versions: each side finished a different task
    const ours = structuredClone(data);
    const theirs = structuredClone(data);
    ours.tasks[n - 1].status = 'in_progress';
    theirs.tasks[n - 2].priority = 'P0';
    for (const [name, value] of [
      ['base.json', data],
      ['ours.json', ours],
      ['theirs.json', theirs],
    ])
      fs.writeFileSync(path.join(root, name), json(value));
    const merge = timeAtm(['db', 'merge-driver', 'base.json', 'ours.json', 'theirs.json'], root);
    return { size, write: median(writes), merge };
  } finally {
    removeDir(root);
  }
}

/** `atm _serve` for the projects listed in the state folder `home`, once it answers: its process, its address and what
 * it said on stderr so far */
async function serve(home, env = {}) {
  let said = '';
  const server = spawn(ATM, ['_serve', home, '8965'], {
    env: { ...baseEnv(), ATM_STATE_DIR: home, ...env },
    stdio: ['ignore', 'ignore', 'pipe'],
  });
  server.stderr.on('data', (chunk) => (said += chunk));
  const record = path.join(home, 'server.json');
  for (let waited = 0; !fs.existsSync(record); waited += 100) {
    if (waited > 30_000) {
      server.kill();
      throw new Error(`atm _serve never started: ${said}`);
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  await new Promise((resolve) => setTimeout(resolve, 100));
  const origin = `http://localhost:${JSON.parse(fs.readFileSync(record, 'utf8')).port}`;
  return { server, origin, said: () => said };
}

async function benchDashboard(n) {
  const require = createRequire(path.join(REPO, 'dashboard/package.json'));
  const { chromium } = require('@playwright/test');
  const data = generate(n);
  data.meta.review = 'none';
  const home = tempDir('atm-bench-dashboard-home-');
  const root = makeProject({ files: { '.agentic-task-manager/tasks.json': data } });
  const env = { ATM_STATE_DIR: home };
  let served = null;
  let browser = null;
  try {
    timeAtm(['workspace', 'add-project', 'default', root], root, env);
    // The real server, its project read once before the clock starts: what is measured is the page
    served = await serve(home);
    const { id } = (await (await fetch(`${served.origin}/api/projects`)).json()).projects[0];
    await fetch(`${served.origin}/api/v1/projects/${id}/tasks`);
    browser = await chromium.launch();
    const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
    // What went wrong, when the board never shows: the requests that failed, and the page's errors
    const failed = new Set();
    const errors = new Set();
    page.on('response', (r) => r.status() >= 400 && failed.add(`${r.status()} ${new URL(r.url()).pathname}`));
    page.on('pageerror', (e) => errors.add(e.message));
    page.on('console', (m) => m.type() === 'error' && errors.add(m.text()));
    // The Kanban board: the tab people keep open while agents work
    const t = performance.now();
    await page.goto(`${served.origin}/projects/${id}/kanban`);
    try {
      await page.locator('.kanban-card').first().waitFor({ timeout: 120_000 });
    } catch (e) {
      const shown = (await page.locator('body').innerText()).slice(0, 500);
      throw new Error(
        `${n} tasks: no Kanban card. Failed: ${[...failed].join(', ') || 'none'}. ` +
          `Errors: ${[...errors].join(' | ') || 'none'}. ` +
          `The page shows: ${shown}`,
        { cause: e },
      );
    }
    const load = performance.now() - t;

    const target = data.tasks.find((x) => x.status === 'todo');
    timeAtm(['task', 'state', target.id, 'in_progress'], root, env);
    const reload = await page.evaluate(async (id) => {
      const start = performance.now();
      document.querySelector('#reload-btn').click();
      const frame = () => new Promise((r) => requestAnimationFrame(r));
      while (!document.querySelector(`.kanban-column[data-status="in_progress"] .kanban-card[data-id="${id}"]`))
        await frame();
      await frame();
      return performance.now() - start;
    }, target.id);
    return { load, reload };
  } finally {
    await browser?.close();
    served?.server.kill();
    removeDir(root);
    removeDir(home);
  }
}

/**
 * Where a status change spends its time on `n` tasks (ATM-986): a start, then a done, with atm's `ATM_TIMINGS` on, its
 * timing lines printed for each. For finding a regression the benchmark caught; `cargo make bench-profile` runs it on
 * a release atm.
 */
function profileCli(n, store) {
  const data = generate(n);
  const root = makeProject({ files: { '.agentic-task-manager/tasks.json': data }, git: true });
  const remote = tempDir('atm-bench-profile-remote-');
  try {
    gitIn(remote, ['init', '-q', '--bare', '-b', 'main', remote]);
    gitIn(root, ['remote', 'add', 'origin', remote]);
    gitIn(root, ['add', '-A']);
    gitIn(root, ['commit', '-q', '-m', 'tasks']);
    gitIn(root, ['push', '-q', 'origin', 'main']);
    if (store === 'sidedb') {
      timeAtm(['db', 'convert', '--to', 'sidedb'], root);
      gitIn(root, ['push', '-q', 'origin', 'main']);
    }
    const target = data.tasks.find((t) => t.status === 'todo');
    const steps = [
      ['task', 'state', target.id, 'in_progress'],
      ['task', 'state', target.id, 'done'],
      ['task', 'edit', target.id, '--priority', 'P0'],
    ];
    for (const argv of steps) {
      const t = performance.now();
      const r = spawnSync(ATM, argv, {
        cwd: root,
        encoding: 'utf8',
        env: { ...baseEnv(), ATM_AGENT: 'bench', ATM_TIMINGS: '1' },
      });
      const took = performance.now() - t;
      if (r.status !== 0) throw new Error(`atm ${argv.join(' ')} failed (${r.status}): ${r.stderr}`);
      console.log(`${n} tasks on ${store}: atm ${argv.slice(0, 2).join(' ')} ${argv[3]}: ${seconds(took)} s`);
      for (const line of r.stderr.split('\n').filter((l) => l.startsWith('atm timing: ')))
        console.log(`  ${line.slice('atm timing: '.length)}`);
    }
  } finally {
    removeDir(root);
    removeDir(remote);
  }
}

/** How many tasks one `atm task add --json-file` adds: its file stays under the 1 MiB an option file may be */
const BATCH = 1000;

/**
 * A project of `n` tasks for the page benchmark (ATM-1257), on `store` (`files` or `sidedb`), listed in the state
 * folder `home`: five sprints, the first active; each task in one of them, depending on the one before, a third of
 * them with a label. Added by `atm task add --json-file`, a batch at a time. The sidedb one has a linked git worktree
 * (ATM-1475: its working copies share one task list, so no request reads every task to compare them).
 */
function pageProject(n, store, home) {
  const tasks = Array.from({ length: n }, (_, i) => ({
    id: `b${i}`,
    name: `Task ${i}: ${words(5, i)}`,
    type: TYPES[i % TYPES.length],
    priority: PRIORITIES[i % PRIORITIES.length],
    labels: i % 3 ? [] : ['area-' + (i % 5)],
    sprint: `S${1 + (i % 5)}`,
    // The one before by its name in the batch, or by its key when an earlier batch added it
    dependencies: i === 0 ? [] : i % BATCH ? [`b${i - 1}`] : [`BNC-${i}`],
  }));
  const batches = Array.from({ length: Math.ceil(n / BATCH) }, (_, b) => tasks.slice(b * BATCH, (b + 1) * BATCH));
  const root = makeProject({
    files: {
      ...(store === 'sidedb'
        ? { '.agentic-task-manager/config': 'store = sidedb\nvcs = git\nreviews = folder\n' }
        : {}),
      'meta.json': {
        project: `Page ${store}`,
        key: 'BNC',
        review: 'none',
        sprints: [1, 2, 3, 4, 5].map((s) => ({ id: `S${s}`, state: s === 1 ? 'active' : 'planned' })),
      },
      ...Object.fromEntries(batches.map((batch, b) => [`new-tasks-${b}.json`, batch])),
    },
    git: true,
  });
  timeAtm(['db', 'init', '--meta-file', 'meta.json'], root);
  batches.forEach((_, b) => timeAtm(['task', 'add', '--json-file', `new-tasks-${b}.json`], root));
  if (store === 'sidedb') {
    gitIn(root, ['commit', '-q', '--allow-empty', '-m', 'start']);
    gitIn(root, ['worktree', 'add', '-q', '-b', 'linked', path.join(root, '.claude', 'worktrees', 'linked')]);
  }
  timeAtm(['workspace', 'add-project', 'default', root], root, { ATM_STATE_DIR: home });
  return root;
}

/**
 * A page of a project of `n` tasks as the dashboard's board asks for it (ATM-1257: the To Do column's first 50, ready
 * first), the project's load (a page of none), its graph and its tally, on the JSON store and on sidedb, served by
 * `atm _serve` with ATM_TIMINGS on: each one's time, and whether the sidedb store read every item for it, which it never
 * should.
 */
async function benchPage(n) {
  const home = tempDir('atm-bench-page-home-');
  const roots = [];
  let served = null;
  try {
    for (const store of ['files', 'sidedb']) roots.push(pageProject(n, store, home));
    served = await serve(home, { ATM_TIMINGS: '1' });
    const { origin } = served;
    const listed = await (await fetch(`${origin}/api/projects`)).json();
    const results = {};
    for (const store of ['files', 'sidedb']) {
      const { id } = listed.projects.find((p) => p.name === `Page ${store}`);
      const timed = async (query, route = 'tasks') => {
        const before = served.said().length;
        const t = performance.now();
        const answer = await fetch(`${origin}/api/v1/projects/${id}/${route}?${query}`);
        if (!answer.ok) throw new Error(`${store}: ${route}?${query}: HTTP ${answer.status}`);
        const body = await answer.json();
        const ms = performance.now() - t;
        // Each full read the request made, by its time
        const reads = [
          ...served
            .said()
            .slice(before)
            .matchAll(/atm timing: store: every item read ([\d.]+) ms/g),
        ].map((m) => Number(m[1]));
        return { ms, body, reads, everyItem: reads.length > 0 };
      };
      const board = 'sort=ready_first&status=todo&limit=50';
      const first = await timed(board);
      const again = [];
      for (let i = 0; i < 5; i++) again.push(await timed(board));
      const load = await timed('limit=0');
      const graph = await timed('', 'graph');
      const tally = await timed('', 'tally');
      const detail = await timed('', `tasks/${first.body.tasks[0].task.key}`);
      results[store] = {
        first: first.ms,
        page: median(again.map((r) => r.ms)),
        load: load.ms,
        graph: graph.ms,
        tally: tally.ms,
        detail: detail.ms,
        everyItem: [first, ...again, load, graph, tally, detail].some((r) => r.everyItem),
        // A page's full reads after the first: how many, and their time together
        reads: again.at(-1).reads,
        keys: first.body.tasks.map((v) => v.task.key),
        total: first.body.total,
      };
    }
    return results;
  } finally {
    served?.server.kill();
    for (const root of roots) removeDir(root);
    removeDir(home);
  }
}

if (args.includes('--page')) {
  let wrong = false;
  for (const n of args.includes('--sizes') ? sizes : [5000]) {
    const { files, sidedb } = await benchPage(n);
    for (const [store, r] of Object.entries({ files, sidedb }))
      console.log(
        `${n} tasks on ${store}: the board's page ${seconds(r.first)} s first, ${seconds(r.page)} s after; ` +
          `the project's load ${seconds(r.load)} s; the graph ${seconds(r.graph)} s, the tally ` +
          `${seconds(r.tally)} s, a task's details ${seconds(r.detail)} s; every task read: ` +
          (r.reads.length
            ? `${r.reads.length} times a page, ${seconds(r.reads.reduce((a, b) => a + b, 0))} s of it`
            : 'no'),
      );
    if (sidedb.everyItem) {
      console.error(
        `bench: ${n} tasks: the sidedb store read every task for a page, the graph, the tally or a task's details`,
      );
      wrong = true;
    }
    if (JSON.stringify([sidedb.keys, sidedb.total]) !== JSON.stringify([files.keys, files.total])) {
      console.error(`bench: ${n} tasks: the page differs: ${files.keys.join(' ')} on files, ${sidedb.keys.join(' ')}`);
      wrong = true;
    }
  }
  process.exit(check && wrong ? 1 : 0);
}

if (args.includes('--profile')) {
  const stores = args.includes('--store') ? [args[args.indexOf('--store') + 1]] : ['files', 'sidedb'];
  for (const n of args.includes('--sizes') ? sizes : [10000]) for (const store of stores) profileCli(n, store);
  process.exit(0);
}

/** The bytes of the files under `dir`, its folders' too */
function bytesUnder(dir) {
  if (!fs.existsSync(dir)) return 0;
  return fs.readdirSync(dir, { withFileTypes: true }).reduce((sum, e) => {
    const full = path.join(dir, e.name);
    return sum + (e.isDirectory() ? bytesUnder(full) : fs.statSync(full).size);
  }, 0);
}

function gitIn(root, argv) {
  const r = spawnSync('git', argv, { cwd: root, encoding: 'utf8' });
  if (r.status !== 0) throw new Error(`git ${argv.join(' ')}: ${r.stderr}`);
}

/**
 * The same `n` tasks on the task files and on sidedb (ATM-1090, docs/sidedb-benchmark.md), each project with a bare
 * remote: the sidedb one converted from the files (`atm db convert`, timed). On each: a status change (start, then
 * done, three rounds), the whole list, a search for one task's number, one task in full, and a change shared through git (the files: a
 * commit of tasks.json and a push; sidedb: `atm sync`), and the bytes the clone (its git and task folders) and the
 * remote's objects take.
 */
function benchStores(n) {
  const data = generate(n);
  const dir = tempDir('atm-bench-stores-');
  const results = {};
  try {
    for (const store of ['files', 'sidedb']) {
      const remote = path.join(dir, `${store}-remote.git`);
      gitIn(dir, ['init', '-q', '--bare', '-b', 'main', remote]);
      const root = makeProject({ files: { '.agentic-task-manager/tasks.json': data }, git: true });
      gitIn(root, ['remote', 'add', 'origin', remote]);
      gitIn(root, ['add', '-A']);
      gitIn(root, ['commit', '-q', '-m', 'tasks']);
      gitIn(root, ['push', '-q', 'origin', 'main']);
      const row = {};
      if (store === 'sidedb') {
        row.convert = timeAtm(['db', 'convert', '--to', 'sidedb'], root);
        gitIn(root, ['push', '-q', 'origin', 'main']);
      }
      const todo = data.tasks.filter((t) => t.status === 'todo').slice(0, 3);
      const writes = [];
      for (const t of todo) {
        writes.push(
          timeAtm(['task', 'state', t.id, 'in_progress'], root),
          timeAtm(['task', 'state', t.id, 'done'], root),
        );
      }
      row.write = median(writes);
      row.list = median([0, 1, 2].map(() => timeAtm(['task', 'list', '--json'], root)));
      const rare = String(Math.floor(n / 2));
      row.search = median([0, 1, 2].map(() => timeAtm(['task', 'list', '--search', rare, '--json'], root)));
      row.details = median([0, 1, 2].map(() => timeAtm(['task', 'details', todo[0].id, '--json'], root)));
      row.edit = median(['P0', 'P1', 'P2'].map((p) => timeAtm(['task', 'edit', todo[1].id, '--priority', p], root)));
      // A change shared: one note, then what carries it to the remote
      const shares = [];
      for (let i = 0; i < 3; i++) {
        const t = performance.now();
        timeAtm(['task', 'note', todo[0].id, `shared ${i}`], root);
        if (store === 'files') {
          gitIn(root, ['commit', '-q', '-m', `note ${i}`, '--', '.agentic-task-manager/tasks.json']);
          gitIn(root, ['push', '-q', 'origin', 'main']);
        } else {
          timeAtm(['sync'], root);
        }
        shares.push(performance.now() - t);
      }
      row.share = median(shares);
      // The clone's git folder and task folder together: where a store keeps its data in the git folder is its own
      const git = bytesUnder(path.join(root, '.git'));
      row.objects = bytesUnder(path.join(root, '.git', 'objects'));
      row.store = git - row.objects;
      row.folder = bytesUnder(path.join(root, '.agentic-task-manager'));
      row.local = git + row.folder;
      row.remote = bytesUnder(path.join(remote, 'objects'));
      results[store] = row;
      removeDir(root);
    }
    return results;
  } finally {
    removeDir(dir);
  }
}

if (args.includes('--stores')) {
  const mb = (b) => `${(b / 1e6).toFixed(1)} MB`;
  let over = false;
  console.log(
    'tasks   store   convert  write    list     search   details  edit     share    here      remote    ' +
      'objects   rest      folder',
  );
  for (const n of args.includes('--sizes') ? sizes : [1000, 10000, 50000]) {
    for (const [store, r] of Object.entries(benchStores(n))) {
      for (const [key, limit] of Object.entries(n === 10000 ? STORE_LIMITS[store] : {})) {
        if (check && r[key] / 1000 > limit) {
          console.error(`bench: ${n} tasks on ${store}: ${key} took ${seconds(r[key])} s, over the ${limit} s limit`);
          over = true;
        }
      }
      const col = (v, w) => String(v ?? '–').padEnd(w);
      const s = (ms) => (ms === undefined ? undefined : `${seconds(ms)} s`);
      console.log(
        col(n, 8) +
          col(store, 8) +
          col(s(r.convert), 9) +
          col(s(r.write), 9) +
          col(s(r.list), 9) +
          col(s(r.search), 9) +
          col(s(r.details), 9) +
          col(s(r.edit), 9) +
          col(s(r.share), 9) +
          col(mb(r.local), 10) +
          col(mb(r.remote), 10) +
          col(mb(r.objects), 10) +
          col(mb(r.store), 10) +
          mb(r.folder),
      );
    }
  }
  process.exit(over ? 1 : 0);
}

const rows = [];
let failed = false;
for (const n of sizes) {
  const limits = LIMITS[n] ?? LIMITS[10000];
  const row = { tasks: n };
  if (wantCli) Object.assign(row, benchCli(n));
  if (wantDashboard) Object.assign(row, await benchDashboard(n));
  rows.push(row);
  for (const key of ['write', 'merge', 'load', 'reload']) {
    if (row[key] !== undefined && check && row[key] / 1000 > limits[key]) {
      console.error(`bench: ${n} tasks: ${key} took ${seconds(row[key])} s, over the ${limits[key]} s limit`);
      failed = true;
    }
  }
}

console.log('tasks    file      atm write  merge   dashboard load  reload');
for (const r of rows) {
  const col = (v, w) => String(v ?? '–').padEnd(w);
  console.log(
    col(r.tasks, 9) +
      col(r.size !== undefined ? `${(r.size / 1e6).toFixed(1)} MB` : undefined, 10) +
      col(r.write !== undefined ? `${seconds(r.write)} s` : undefined, 11) +
      col(r.merge !== undefined ? `${seconds(r.merge)} s` : undefined, 8) +
      col(r.load !== undefined ? `${seconds(r.load)} s` : undefined, 16) +
      col(r.reload !== undefined ? `${seconds(r.reload)} s` : undefined, 8),
  );
}
if (failed) process.exit(1);
