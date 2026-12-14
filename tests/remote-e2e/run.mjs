#!/usr/bin/env node
// Remote projects end to end against Docker machines (README.md, ATM-1049). Never run by CI: no workflow, no
// `cargo make ci` or `pnpm run verify` step calls it.
//
//   node tests/remote-e2e/run.mjs [--out <folder for the screenshots>] [--keep]
//
// It makes the run's own SSH key, ssh config and known hosts in a fresh temporary folder (never the user's ~/.ssh),
// starts compose.yaml's containers, seeds the machines, and goes through the steps: the CLI's in the client
// container, the app's through WebKitWebDriver there. Each step prints what was expected and what happened; the
// screenshots go to --out. `--keep` leaves the containers running afterwards.

import { execFileSync, spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const out = resolve(args.includes('--out') ? args[args.indexOf('--out') + 1] : join(here, 'out'));
const keep = args.includes('--keep');
const runDir = mkdtempSync(join(tmpdir(), 'atm-remote-e2e-'));
const env = { ...process.env, RUN_DIR: runDir };
const results = [];

/** The run's own key, ssh config and known hosts, in `runDir`: the client's ~/.ssh, the machines' authorized key. */
function prepare() {
  const ssh = join(runDir, 'ssh');
  mkdirSync(ssh, { mode: 0o700 });
  execFileSync('ssh-keygen', ['-q', '-t', 'ed25519', '-N', '', '-C', 'atm-remote-e2e', '-f', join(ssh, 'id_ed25519')]);
  copyFileSync(join(ssh, 'id_ed25519.pub'), join(runDir, 'authorized_keys'));
  chmodSync(join(runDir, 'authorized_keys'), 0o644);
  writeFileSync(
    join(ssh, 'config'),
    [
      'Host alt-ssh',
      '  HostName alt',
      '  Port 2222',
      'Host *',
      '  User ubuntu',
      '  IdentityFile ~/.ssh/id_ed25519',
      '  IdentitiesOnly yes',
      '  IdentityAgent none',
      '  UserKnownHostsFile ~/.ssh/known_hosts',
      '',
    ].join('\n'),
    { mode: 0o600 },
  );
  writeFileSync(join(ssh, 'known_hosts'), '', { mode: 0o600 });
  mkdirSync(out, { recursive: true });
}

/** `docker compose …` in this folder, with the run's folder; its output, or a throw with it. */
function compose(...rest) {
  const run = spawnSync('docker', ['compose', ...rest], { cwd: here, env, encoding: 'utf8' });
  if (run.status !== 0) throw new Error(`docker compose ${rest.join(' ')}: ${run.stderr || run.stdout}`);
  return run.stdout;
}

/** A command as `ubuntu` in `service`: its exit status and what it printed. `tty` runs it on a terminal (`script`)
 * with `input` typed there, as a user answering a question would. */
function inside(service, command, { input = '', tty = false } = {}) {
  const argv = tty ? ['script', '-qec', command.map(quote).join(' '), '/dev/null'] : command;
  const run = spawnSync('docker', ['compose', 'exec', '-T', '-u', 'ubuntu', service, ...argv], {
    cwd: here,
    env,
    input,
    encoding: 'utf8',
  });
  return { status: run.status, text: `${run.stdout}${run.stderr}`.trim() };
}

const quote = (word) => (/^[\w./:@=-]+$/.test(word) ? word : `'${word.replaceAll("'", `'\\''`)}'`);
const atm = (...command) => inside('client', ['atm', ...command]);
const atmOn = (machine, ...command) => inside(machine, ['atm', ...command]);

/** Record a step: what was expected, whether it held, and what happened. */
function step(title, expected, ok, happened, screenshot) {
  results.push({ title, expected, ok, happened, screenshot });
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${title}\n      expected: ${expected}\n      happened: ${happened}`);
}

/** Wait for `check` to hold, up to `seconds`. */
async function until(check, seconds = 30) {
  const end = Date.now() + seconds * 1000;
  for (;;) {
    const value = await check();
    if (value || Date.now() > end) return value;
    await new Promise((r) => setTimeout(r, 500));
  }
}

// ---- WebDriver, to the client's WebKitWebDriver, which starts the app (TAURI_WEBVIEW_AUTOMATION, start.sh) ----

const DRIVER = 'http://127.0.0.1:4444';
let session = null;

async function wd(method, path, body) {
  const response = await fetch(`${DRIVER}${path}`, {
    method,
    headers: { 'content-type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const reply = await response.json();
  if (!response.ok) throw new Error(`${method} ${path}: ${JSON.stringify(reply.value)}`);
  return reply.value;
}

async function openApp() {
  const value = await wd('POST', '/session', {
    capabilities: {
      alwaysMatch: { 'webkitgtk:browserOptions': { binary: '/usr/local/bin/atm-app', args: ['--automation'] } },
    },
  });
  session = value.sessionId;
  await until(() => run('return document.readyState === "complete" && !!document.querySelector("#app, main")'), 60);
}

async function closeApp() {
  if (session) await wd('DELETE', `/session/${session}`).catch(() => {});
  session = null;
}

/** Run `script` in the app's page, `args` given to it. */
const run = (script, ...rest) => wd('POST', `/session/${session}/execute/sync`, { script, args: rest });

/** Click the first element `selector` matches whose text includes `text` (any, without one); whether there was one. */
const click = (selector, text = '') =>
  run(
    `const [s, t] = arguments; const e = [...document.querySelectorAll(s)].find(e => e.textContent.includes(t));
     if (e) e.click(); return !!e;`,
    selector,
    text,
  );

/** The first element `selector` matches, once there is one (WebDriver's reference to it), or null. */
const element = (selector, seconds = 20) =>
  until(
    () =>
      wd('POST', `/session/${session}/element`, { using: 'css selector', value: selector }).then(
        (e) => e,
        () => null,
      ),
    seconds,
  );

/** Click the element `selector` matches as a user would (WebDriver's click); whether there was one. */
async function press(selector) {
  const e = await element(selector);
  if (!e) return false;
  await wd('POST', `/session/${session}/element/${Object.values(e)[0]}/click`, {});
  return true;
}

/** Type `text` into the element `selector` matches; whether there was one. */
async function type(selector, text) {
  const e = await element(selector);
  if (!e) return false;
  await wd('POST', `/session/${session}/element/${Object.values(e)[0]}/value`, { text });
  return true;
}

/** Whether `selector` matches an element within `seconds` (its text including `text`, with one). */
const seen = (selector, text = '', seconds = 20) =>
  until(
    () =>
      run(
        `const [s, t] = arguments; return [...document.querySelectorAll(s)].some(e => e.textContent.includes(t))`,
        selector,
        text,
      ),
    seconds,
  );

/** Whether `selector` matches nothing within `seconds`. */
const gone = (selector, seconds = 20) =>
  until(() => run('return !document.querySelector(arguments[0])', selector), seconds);

/** The text of the elements `selector` matches. */
const texts = (selector) =>
  run(`return [...document.querySelectorAll(arguments[0])].map(e => e.textContent.trim())`, selector);

/** Navigate the app to `path` (the dashboard's address), as its links do. */
async function go(path) {
  // A link clicked, as the app's own are: its router takes it in the page (the app serves only its root page)
  await run(
    `const a = document.createElement('a'); a.href = arguments[0]; document.body.append(a); a.click(); a.remove()`,
    path,
  );
  const [bare] = path.split('?');
  await until(() => run('return location.pathname === arguments[0]', bare), 10);
}

async function shot(name) {
  const png = await wd('GET', `/session/${session}/screenshot`);
  writeFileSync(join(out, `${name}.png`), Buffer.from(png, 'base64'));
  return `${name}.png`;
}

// ---- The steps ----

function seed() {
  const seeded = [
    ['box', ['default:alpha', 'default:beta', 'team:gamma']],
    ['alt', ['default:delta']],
    ['gone', ['default:omega']],
  ].map(([machine, projects]) => {
    const r = inside(machine, ['remote-e2e-seed', ...projects]);
    if (r.status !== 0) throw new Error(`seeding ${machine}: ${r.text}`);
    return `${machine}: ${projects.join(', ')}`;
  });
  step('Seed the machines', 'each machine has its projects', true, seeded.join('; '));
}

/** Wait for `machine` to take connections: atm service there, then sshd, which start.sh starts after it (a call
 * before sshd listens is lost before any host key is checked). */
const machineUp = (machine) =>
  until(
    () => atmOn(machine, 'service', 'status').status === 0 && inside(machine, ['pgrep', '-x', 'sshd']).status === 0,
    30,
  );

function hostKeys(machine) {
  const r = inside(machine, ['sh', '-c', 'for k in /etc/ssh/ssh_host_*_key.pub; do ssh-keygen -lf "$k"; done']);
  return r.text;
}

function cli() {
  let r = atm('machine', 'list');
  step('No machine yet', 'machine list says there is none', r.status === 0, r.text);

  r = atm('machine', 'add', 'box');
  step(
    'Adding a machine without a terminal',
    'refused: the new host key can’t be confirmed, nothing added',
    r.status !== 0 && /isn't a terminal/.test(r.text),
    r.text,
  );

  r = inside('client', ['atm', 'machine', 'add', 'box'], { tty: true, input: 'n\n' });
  step('Declining the host key', 'nothing added', r.status !== 0 && /wasn't confirmed/.test(r.text), r.text);

  r = inside('client', ['atm', 'machine', 'add', 'box'], { tty: true, input: 'y\n' });
  const shown = r.text.match(/SHA256:[\w+/=]+/)?.[0];
  const keys = hostKeys('box');
  step(
    'Adding box, confirming its host key',
    'the fingerprint shown is one of box’s host keys, and box is added',
    r.status === 0 && !!shown && keys.includes(shown),
    `${r.text}\n(box’s host keys: ${keys})`,
  );

  r = atm('machine', 'add', 'alt', '--port', '2222');
  step(
    'A machine on port 2222, given as --port',
    'refused, saying to add a Host entry to ~/.ssh/config',
    r.status !== 0 && /Host entry/.test(r.text),
    r.text,
  );

  r = inside('client', ['atm', 'machine', 'add', 'alt-ssh', '--name', 'alt'], { tty: true, input: 'y\n' });
  step('Adding alt through its Host entry (port 2222)', 'added', r.status === 0, r.text);

  r = atm('machine', 'list');
  step(
    'Listing the machines',
    'box and alt',
    r.status === 0 && ['box', 'alt'].every((m) => r.text.includes(m)),
    r.text,
  );

  r = atm('machine', 'projects', 'box');
  step(
    'box’s projects',
    'alpha and beta in its default workspace, gamma in team, each with its ID there',
    r.status === 0 && /alpha/.test(r.text) && /beta/.test(r.text) && /team[\s\S]*gamma/.test(r.text),
    r.text,
  );
  const alphaId = r.text.match(/(\w+)\s+alpha\s/)?.[1] ?? 'alpha';

  r = atm('workspace', 'add-project', '--machine', 'box', 'alpha');
  step(
    'Adding one of box’s projects by its name',
    'alpha@box in the default workspace (ATM-1056: a project named by its name there)',
    r.status === 0 && /Added/.test(r.text),
    r.text,
  );

  r = atm('workspace', 'add-project', '--machine', 'box', alphaId);
  step(
    'The same project by its ID',
    'already in the default workspace, nothing added twice',
    r.status === 0 && /Already in/.test(r.text),
    r.text,
  );

  atm('workspace', 'create', 'remote-team');
  r = atm('workspace', 'add-project', '--machine', 'box', '--all', '--server-workspace', 'team', 'remote-team');
  step('Adding box’s whole team workspace', 'gamma@box in remote-team', r.status === 0, r.text);

  r = atm('workspace', 'add-project', '--machine', 'alt', '--all');
  step(
    'Adding all of alt’s projects, by the name given it',
    'all of alt’s default workspace in ours (ATM-1056: a machine named by its name)',
    r.status === 0 && /Added/.test(r.text),
    r.text,
  );

  r = atm('workspace', 'add-project', '--machine', 'alt-ssh', '--all');
  step(
    'The same, by its ID (alt-ssh)',
    'already in ours, nothing added twice',
    r.status === 0 && /Already in/.test(r.text),
    r.text,
  );

  r = atm('workspace', 'projects', 'default');
  step(
    'The default workspace',
    'alpha on box, and all of alt’s default workspace',
    r.status === 0 && /alpha/.test(r.text) && /alt/.test(r.text),
    r.text,
  );

  r = atm('workspace', 'projects', 'remote-team');
  step('The remote-team workspace', 'all of box’s team workspace', r.status === 0 && /team/.test(r.text), r.text);
}

const ROW = '#app-sidebar-projects .app-sidebar-row';

/** The page ID (`<id>@<machine>`, the id the machine's workspace gives it) of the sidebar's row `label`
 * (`alpha @ box`), once there is one, or null. */
const pageOf = (label) =>
  until(
    () =>
      run(
        `const [s, l] = arguments; return [...document.querySelectorAll(s)].find(e => e.textContent.includes(l))?.dataset.row ?? null`,
        ROW,
        label,
      ),
    30,
  );

/** The app's steps, in one session (it keeps its connections across them). */
async function app() {
  const alpha = await pageOf('alpha @ box');
  const delta = await pageOf('delta @ alt');
  let ok = !!alpha && !!delta;
  step(
    'The app lists the machines’ projects with the workspace’s own',
    'alpha @ box and delta @ alt in the sidebar, marked with their machines',
    ok,
    (await texts(ROW)).join(' | '),
    await shot('01-sidebar'),
  );

  // Adding gone from the app: its host key confirmed in the window
  await go('/workspaces');
  await press('#workspaces-add-machine');
  await type('#add-machine-host', 'gone');
  await press('#add-machine-connect');
  ok = await seen('#add-machine-fingerprint', 'SHA256:', 60);
  const fingerprint = ok ? (await texts('#add-machine-fingerprint'))[0] : '';
  const keys = hostKeys('gone');
  step(
    'Adding gone in the app: its new host key',
    'the dialog shows a fingerprint of one of gone’s host keys, to confirm',
    ok && keys.includes(fingerprint.split(' ').at(-1)),
    `${fingerprint || (await texts('#add-machine-panel')).join(' ')}\n(gone’s host keys: ${keys})`,
    await shot('02-add-machine-fingerprint'),
  );
  await press('#add-machine-trust');
  ok = await seen('#add-machine-added', 'is added', 60);
  step(
    'Trusting it',
    'gone is added',
    ok,
    (await texts('#add-machine-panel')).join(' '),
    await shot('03-add-machine-added'),
  );
  await press('#add-machine-done');

  await go('/workspaces?w=default');
  await press('#workspace-add');
  await press('#workspace-machines [data-machine="gone"]');
  ok = await seen('#machine-projects label', 'omega', 30);
  const picker = await shot('04-machine-projects');
  await click('#machine-projects label', 'omega');
  await press('#machine-projects-add');
  const omega = await pageOf('omega @ gone');
  ok = ok && !!omega;
  step(
    'Adding gone’s omega to the default workspace',
    'omega @ gone in the sidebar',
    ok,
    (await texts(ROW)).join(' | '),
    picker,
  );

  // ATM-1053: the Workspaces screen lists the workspace's remote projects by machine, and counts them
  await go('/workspaces?w=default');
  ok =
    (await seen('.workspace-machine-group h3', 'On box', 20)) &&
    (await seen('.workspace-machine-group', 'All projects of its default workspace', 5)) &&
    (await seen('.workspace-machine-group', 'omega', 5));
  const groups = (await texts('.workspace-machine-group h3')).join(' | ');
  const count = (await texts('#workspace-project-count')).join('');
  step(
    'The default workspace on the Workspaces screen',
    'its remote projects after its own, by machine (alpha on box, all of alt’s default workspace, omega on gone), counted',
    ok && Number(count) >= 3,
    `groups: ${groups}; count: ${count}; entries: ${(await texts('.workspace-machine-group .workspace-project-name')).join(', ')}`,
    await shot('19-workspace-remote-projects'),
  );

  // A remote project's pages, through its machine
  await go(`/projects/${alpha}/kanban`);
  ok = await seen('#kanban .kanban-card', 'Sketch the alpha plan', 30);
  step(
    'alpha @ box’s board',
    'its three tasks, read from box, the title marked with box',
    ok,
    `${await run('return document.title')}: ${(await texts('#kanban .kanban-card')).length} cards`,
    await shot('05-remote-board'),
  );

  await go(`/projects/${alpha}/tasks/ALPHA-1`);
  ok = await seen('body', 'Write the plan', 30);
  step(
    'A task’s details',
    'ALPHA-1 with its description',
    ok,
    String(await run('return location.pathname')),
    await shot('06-remote-task'),
  );

  await go(`/projects/${alpha}/documents/docs/notes.md`);
  ok = await seen('body', 'Notes kept on box', 30);
  step(
    'A document',
    'docs/notes.md as box has it',
    ok,
    String(await run('return location.pathname')),
    await shot('07-remote-document'),
  );

  await go(`/projects/${alpha}/reviews/CR-1`);
  ok = await seen('body', 'The alpha plan', 30);
  step(
    'A review',
    'CR-1, the alpha plan, with its diff',
    ok,
    String(await run('return location.pathname')),
    await shot('08-remote-review'),
  );

  // A write from here reaching there: a comment on the review
  await click('button', 'Comment on the review');
  await type('#review-comment-body', 'Looks right from the client.');
  await click('.review-composer button', 'Comment');
  let there = await until(() => {
    const r = inside('box', ['sh', '-c', 'cd ~/work/alpha && atm review comments CR-1']);
    return /Looks right from the client/.test(r.text) && r.text;
  }, 30);
  step(
    'A comment written here',
    'on box’s CR-1 (atm review comments there)',
    !!there,
    there || inside('box', ['sh', '-c', 'cd ~/work/alpha && atm review comments CR-1']).text,
    await shot('09-remote-comment'),
  );

  // A change there showing here
  await go(`/projects/${alpha}/kanban`);
  await seen('#kanban .kanban-card', 'Sketch the alpha plan', 30);
  inside('box', ['sh', '-c', 'cd ~/work/alpha && atm task add --name "Made on box" --type feature']);
  ok = await seen('#kanban .kanban-card', 'Made on box', 30);
  step(
    'A task added on box',
    'shows on the board here without a reload',
    ok,
    `${(await texts('#kanban .kanban-card')).length} cards`,
    await shot('10-change-from-there'),
  );

  // The connection's states: gone stopped, then started again
  await go(`/projects/${omega}/kanban`);
  await seen('#kanban .kanban-card', 'Sketch the omega plan', 30);
  compose('stop', 'gone');
  ok = (await seen('#remote-status', 'offline', 60)) && (await seen('#app-main.remote-down', '', 5));
  step(
    'gone stopped',
    'omega’s page says gone is offline and read-only, dimmed, its last answer kept, with Retry now',
    ok && (await seen('#kanban .kanban-card', 'omega', 2)) && (await seen('#remote-retry', '', 2)),
    (await texts('#remote-status')).join(' '),
    await shot('11-machine-offline'),
  );

  // ATM-1055: while gone is away, the banner counts down to the next retry rather than staying at "0 s"
  const words = () => run(`return document.querySelector('.remote-status-words')?.textContent ?? ''`);
  const banner = [await words()];
  for (let i = 0; i < 4; i += 1) {
    await new Promise((r) => setTimeout(r, 1500));
    banner.push(await words());
  }
  const countdownShot = await shot('20-offline-countdown');
  step(
    'The banner while gone is away',
    'the seconds to the next retry count down, then retrying…; never frozen at “retrying in 0 s”',
    !banner.some((w) => /retrying in 0 s/.test(w)) &&
      (new Set(banner).size > 1 || banner.every((w) => /retrying…|waiting for the network/.test(w))),
    banner.join(' → '),
    countdownShot,
  );

  await go('/board');
  await click('#board-scope [data-scope="all"]');
  ok = await seen('[data-absent="gone"]', 'offline', 10);
  step(
    'All projects’ board while gone is away',
    'omega left out, said so',
    ok,
    (await texts('[data-absent]')).join(' '),
    await shot('12-board-absent'),
  );

  compose('start', 'gone');
  await machineUp('gone');
  await go(`/projects/${omega}/kanban`);
  await press('#remote-retry');
  ok = await gone('#remote-status', 60);
  step(
    'gone started, Retry now',
    'connected again: the banner goes, the page is live',
    ok,
    (await texts('#remote-status')).join(' ') || 'no banner',
    await shot('13-machine-back'),
  );

  // A write in flight when the connection drops: gone paused, a comment sent (it waits for an answer that can't
  // come), then gone killed while still paused, so the request never reaches atm there (unpausing first lets it
  // through: the first run's write completed before the stop)
  await go(`/projects/${omega}/reviews/CR-1`);
  await seen('body', 'The omega plan', 30);
  compose('pause', 'gone');
  await click('button', 'Comment on the review');
  await type('#review-comment-body', 'Sent as gone went away.');
  await click('.review-composer button', 'Comment');
  await new Promise((r) => setTimeout(r, 3000));
  const killed = spawnSync('docker', ['compose', 'kill', 'gone'], { cwd: here, env, encoding: 'utf8' });
  if (killed.status !== 0) {
    compose('unpause', 'gone');
    compose('kill', 'gone');
  }
  const told = () => run(`return [...document.querySelectorAll('#remote-status, .review-composer, [role="alert"], .toast')]
    .map(e => e.textContent.trim()).filter(Boolean).join(' | ')`);
  const said = (await until(async () => {
    const now = await told();
    return /may not have been/i.test(now) && now;
  }, 30)) || (await told());
  step(
    'A comment in flight when gone drops',
    'it says the comment may not have been made, and reloads the page (docs/remote-projects-design.md §5.2)',
    /may not have been/i.test(said),
    said,
    await shot('14-write-in-flight'),
  );
  compose('start', 'gone');
  await machineUp('gone');
  there =inside('gone', ['sh', '-c', 'cd ~/work/omega && atm review comments CR-1']).text;
  step(
    'What reached gone',
    'the comment there once, or not at all',
    !/Sent as gone went away[\s\S]*Sent as gone went away/.test(there),
    there,
  );

  // The machines on the Workspaces screen; rename and remove
  await go('/workspaces?machine=alt-ssh');
  ok = await seen('#machine-line', 'alt', 30);
  step(
    'alt on the Workspaces screen',
    'its route, user and host, atm’s version there, the workspaces using it',
    ok,
    `${(await texts('#machine-line')).join(' ')} | ${(await texts('#machine-uses li')).join(', ')}`,
    await shot('15-machine-detail'),
  );

  await press('#machine-rename');
  await run(`const e = document.querySelector('#machine-name'); e.select?.()`);
  await type('#machine-name', 'Alt box');
  ok = await seen('#machine-detail .workspace-title-name', 'Alt box', 10);
  step(
    'Renaming alt',
    'Alt box, here and in the sidebar',
    ok && (await seen(ROW, 'Alt box', 10)),
    (await texts(ROW)).join(' | '),
    await shot('16-machine-renamed'),
  );

  const before = inside('alt', [
    'sh',
    '-c',
    'atm workspace projects default && cd ~/work/delta && atm task list && git log --oneline',
  ]).text;
  await press('#machine-remove');
  ok = await seen('#machine-removed', 'Nothing on', 30);
  const after = inside('alt', [
    'sh',
    '-c',
    'atm workspace projects default && cd ~/work/delta && atm task list && git log --oneline',
  ]).text;
  step(
    'Removing alt',
    'alt and delta @ alt leave the app; nothing on alt changes',
    ok && (await gone(`${ROW}[data-row="${delta}"]`, 10)) && before === after,
    `${(await texts('#machine-removed')).join(' ')}\n(on alt, before and after the same: ${before === after})`,
    await shot('17-machine-removed'),
  );
  return omega;
}

/** A host key changed: gone's made again; atm refuses it, in the app and the CLI. */
async function changedKey(omega) {
  spawnSync('docker', ['compose', 'exec', '-T', 'gone', 'sh', '-c', 'rm -f /etc/ssh/ssh_host_*'], { cwd: here, env });
  compose('restart', 'gone');
  await machineUp('gone');
  const r = atm('machine', 'projects', 'gone');
  step(
    'gone’s host key changed: the CLI',
    'refused, saying the key changed',
    r.status !== 0 && /changed/i.test(r.text),
    r.text,
  );
  await go(`/projects/${omega}/kanban`);
  const ok = await seen('#remote-status', 'changed', 60);
  step(
    'gone’s host key changed: the app',
    'omega’s page says the host key changed and what to do',
    ok,
    (await texts('#remote-status')).join(' '),
    await shot('18-host-key-changed'),
  );
}

async function main() {
  prepare();
  console.log(`run folder ${runDir}, screenshots to ${out}`);
  try {
    compose('up', '-d', '--build', '--wait');
    for (const machine of ['box', 'alt', 'gone']) await machineUp(machine);
    seed();
    cli();
    if (!args.includes('--cli-only')) {
      await openApp();
      try {
        await changedKey(await app());
      } catch (error) {
        step(
          'The run went on',
          'every step reached',
          false,
          String(error.stack ?? error),
          session && (await shot('99-stopped').catch(() => undefined)),
        );
      } finally {
        await closeApp();
      }
    }
  } finally {
    writeFileSync(join(runDir, 'results.json'), `${JSON.stringify(results, null, 2)}\n`);
    console.log(
      `\n${results.filter((r) => r.ok).length} of ${results.length} steps as expected; ${join(runDir, 'results.json')}`,
    );
    if (!keep) {
      compose('down', '--volumes');
      rmSync(runDir, { recursive: true, force: true });
    }
  }
}

await main();
