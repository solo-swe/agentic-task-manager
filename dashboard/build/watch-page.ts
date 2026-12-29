import { spawn } from 'node:child_process';
import { watch } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { DIST, writeDevFallback } from './finish-page.ts';

const DASHBOARD = fileURLToPath(new URL('..', import.meta.url));
const SOURCES = ['src', '../crates/atm-common/schema', '../docs/help.md'].map((p) =>
  fileURLToPath(new URL(`../${p}`, import.meta.url)),
);
const SETTLE_MS = 300;

let building = false;
let again = false;
let timer: ReturnType<typeof setTimeout> | undefined;

function build() {
  if (building) {
    again = true;
    return;
  }
  building = true;
  const started = Date.now();
  const run = spawn('pnpm', ['run', '--silent', 'build:page'], {
    cwd: DASHBOARD,
    stdio: ['ignore', 'ignore', 'inherit'],
  });
  run.on('exit', (code) => {
    building = false;
    if (code === 0) writeDevFallback(DIST);
    console.log(
      code === 0 ? `watch:page: built in ${Date.now() - started} ms` : `watch:page: the build failed (${code})`,
    );
    if (again) {
      again = false;
      build();
    }
  });
}

function changed() {
  clearTimeout(timer);
  timer = setTimeout(build, SETTLE_MS);
}

for (const source of SOURCES) watch(source, { recursive: true }, changed);
console.log('watch:page: watching the dashboard; a change builds the page again');
build();
