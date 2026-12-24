import { execFileSync, spawn, type ChildProcess } from 'node:child_process';
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  watch,
  writeFileSync,
  type FSWatcher,
} from 'node:fs';
import { request } from 'node:http';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import type { Plugin } from 'vite';

const ATM =
  process.env.ATM_DEV_BIN ||
  fileURLToPath(new URL(`../../target/debug/${process.platform === 'win32' ? 'atm.exe' : 'atm'}`, import.meta.url));
const API_PATHS = /^\/(api\/|p\/|__atm\/|assets\/)/;
const FIRST_PORT = 8865;
const RESTART_AFTER_MS = 300;

interface Api {
  home: string;
  port: () => number | null;
  restart: () => void;
  stop: () => void;
}

function listMissing(home: string, projects: string[]) {
  if (!projects.length) return;
  const file = path.join(home, 'workspaces', 'default.conf');
  const text = existsSync(file) ? readFileSync(file, 'utf8') : '';
  const taken = [...text.matchAll(/^workspace\.projects\.(\d+)/gm)].map((found) => Number(found[1]));
  let next = taken.length ? Math.max(...taken) + 1 : 0;
  mkdirSync(path.dirname(file), { recursive: true });
  const stamp = new Date().toISOString().replace(/\.\d+Z$/, 'Z');
  const lines: string[] = [];
  for (const project of projects) {
    const id = `missing-${path.basename(project).replace(/[^A-Za-z0-9._-]/g, '-')}`.slice(0, 64);
    const key = `workspace.projects.${next++}`;
    lines.push(
      `${key} = ${id}`,
      `${key}.name = ${path.basename(project)}`,
      `${key}.path = ${project}`,
      `${key}.added_at = ${stamp}`,
      `${key}.seen_at = ${stamp}`,
    );
  }
  writeFileSync(file, text + lines.map((line) => `${line}\n`).join(''));
}

function startApi(dirs: string[], log: (line: string) => void): Api {
  const home = mkdtempSync(path.join(tmpdir(), 'atm-dev-home-'));
  const env = { ...process.env, ATM_STATE_DIR: home };
  const missing: string[] = [];
  for (const dir of dirs) {
    const project = path.dirname(dir);
    if (!existsSync(path.join(dir, 'tasks.json'))) {
      missing.push(project);
      continue;
    }
    try {
      execFileSync(ATM, ['workspace', 'add-project', 'default', project], { env, stdio: 'pipe' });
    } catch (e) {
      log(`  atm: can't list ${dir}: ${String((e as { stderr?: Buffer }).stderr ?? e).trim()}`);
    }
  }
  listMissing(home, missing);
  const record = path.join(home, 'server.json');
  let child: ChildProcess | null = null;
  let port: number | null = null;
  const launch = () => {
    rmSync(record, { force: true });
    port = null;
    child = spawn(ATM, ['_serve', home, String(FIRST_PORT)], { env, stdio: ['ignore', 'ignore', 'inherit'] });
  };
  launch();
  return {
    home,
    port: () => {
      if (port === null && existsSync(record)) {
        try {
          port = JSON.parse(readFileSync(record, 'utf8')).port ?? null;
        } catch {}
      }
      return port;
    },
    restart: () => {
      const old = child;
      if (old && old.exitCode === null) {
        old.once('exit', launch);
        old.kill('SIGTERM');
      } else {
        launch();
      }
    },
    stop: () => {
      child?.kill('SIGTERM');
      rmSync(home, { recursive: true, force: true });
    },
  };
}

function restartOnRebuild(api: Api, log: (line: string) => void): FSWatcher | null {
  let timer: ReturnType<typeof setTimeout> | null = null;
  try {
    return watch(path.dirname(ATM), (_event, name) => {
      if (name !== path.basename(ATM)) return;
      if (timer) clearTimeout(timer);
      timer = setTimeout(() => {
        log('  atm: atm was rebuilt, restarting the REST API');
        api.restart();
      }, RESTART_AFTER_MS);
    });
  } catch {
    return null;
  }
}

/** Where the dev page asks for the API's session token (lib/api/review-changes.ts, in development only) */
export const SESSION_ROUTE = '/__dev/atm-session';

function sessionToken(port: number): Promise<string | null> {
  return new Promise((resolve) => {
    const asked = request(
      { host: '127.0.0.1', port, path: '/projects', headers: { host: `localhost:${port}` } },
      (answer) => {
        let page = '';
        answer.setEncoding('utf8');
        answer.on('data', (chunk: string) => (page += chunk));
        answer.on('end', () => resolve(/<meta name="atm-session" content="([0-9a-f]+)">/.exec(page)?.[1] ?? null));
      },
    );
    asked.on('error', () => resolve(null));
    asked.end();
  });
}

export function devApi(defaultDir: string): Plugin {
  const dirs = (process.env.ATM_DEV_DATA || defaultDir).split(path.delimiter).filter(Boolean);
  return {
    name: 'atm-dev-api',
    apply: 'serve',
    configureServer(server) {
      const log = (line: string) => server.config.logger.info(line);
      const api = startApi(dirs, log);
      const watcher = restartOnRebuild(api, log);
      if (!existsSync(ATM)) log(`  atm: ${ATM} isn't built: run \`cargo build\` (the REST API is this checkout's atm)`);
      log(`  atm: the REST API (this checkout's atm) for ${dirs.join(', ')}, on ATM_STATE_DIR ${api.home}`);
      const stop = () => {
        watcher?.close();
        api.stop();
      };
      server.httpServer?.once('close', stop);
      process.once('exit', stop);
      server.middlewares.use((req, res, next) => {
        const asksToken = req.url === SESSION_ROUTE && req.method === 'GET';
        if (!asksToken && !API_PATHS.test(req.url ?? '')) return next();
        const port = api.port();
        if (port === null) {
          res.statusCode = 503;
          res.setHeader('Content-Type', 'application/json');
          res.end(JSON.stringify({ error: 'the atm API is starting' }));
          return;
        }
        if (asksToken) {
          void sessionToken(port).then((token) => {
            res.setHeader('Content-Type', 'application/json');
            res.setHeader('Cache-Control', 'no-store');
            res.end(JSON.stringify({ token }));
          });
          return;
        }
        const headers = { ...req.headers, host: `localhost:${port}` };
        if (req.headers.origin && req.headers.origin === `http://${req.headers.host}`)
          headers.origin = `http://localhost:${port}`;
        const forwarded = request({ host: '127.0.0.1', port, path: req.url, method: req.method, headers }, (answer) => {
          res.writeHead(answer.statusCode ?? 502, answer.headers);
          answer.pipe(res);
        });
        forwarded.on('error', (e) => {
          res.statusCode = 502;
          res.end(JSON.stringify({ error: `the atm API: ${e.message}` }));
        });
        req.pipe(forwarded);
      });
    },
  };
}
