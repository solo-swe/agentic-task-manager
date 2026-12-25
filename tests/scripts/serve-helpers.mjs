// What the `atm service` tests share: a user folder per test with its own server, ports from a test range, and the
// cleanup of everything they started.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { after } from 'node:test';
import { removeDir, runAtm, tempDir } from './helpers.mjs';

// A different range per run: ports of the previous run can still be in TIME_WAIT, and the server deliberately doesn't
// use SO_REUSEADDR (on macOS it would let it share a port another server is listening on).
// Below 32768, where Linux starts handing out ports to outgoing connections (32768–60999; macOS from 49152): the
// suite's own connections, from the files running in parallel, could hold a test's port for a moment, so atm served
// on the next one and the test's request to the port it asked for was refused (T-276; CI run 40470063094).
const EPHEMERAL_PORTS = 32768;
let nextPort = 20000 + (process.pid % 240) * 50;
/** A block of ports for one test, so tests never collide even if a stop fails. */
export const ports = () => {
  nextPort += 10;
  assert.ok(nextPort <= EPHEMERAL_PORTS, `test ports reached ${nextPort}: keep them below ${EPHEMERAL_PORTS} (T-276)`);
  return nextPort - 10;
};

export const record = (home) => {
  try {
    return JSON.parse(fs.readFileSync(path.join(home, 'server.json'), 'utf8'));
  } catch {
    return null;
  }
};
/** Running, and not a zombie (an exited process nobody reaped yet, as happens in containers without an init). */
export const alive = (pid) => {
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

export const cleanups = [];
after(() => cleanups.forEach((fn) => fn()));

/** A user folder (ATM_HOME); its server is killed and the folder removed when the tests end. */
export function home() {
  const dir = tempDir('atm-home-');
  cleanups.push(() => {
    const r = record(dir);
    if (r && alive(r.pid)) process.kill(r.pid, 'SIGTERM');
    removeDir(dir);
  });
  return dir;
}

export const atmIn = (atmHome) => (args, cwd) => runAtm(args, cwd, { ATM_HOME: atmHome });
