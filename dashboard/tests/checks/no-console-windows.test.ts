// @vitest-environment node
// On Windows, a console program (git, atm itself) started by a program with no console of its own (the dashboard's
// server, which runs detached, and the app) gets a window of its own unless the start says otherwise: a refresh of the
// dashboard ran git several times and flashed a window for each (ATM-990). So every place atm starts a process tells
// Windows how: with no window (`CREATE_NO_WINDOW`) or detached from any console (`DETACHED_PROCESS`). CI can't see
// a window, as its tests run in a console the child shares; this check is what keeps it so.
// Integration tests start git in the test's own console on purpose and are left out.
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const root = fileURLToPath(new URL('../../..', import.meta.url));

/** Where atm starts a process, and how it keeps Windows from giving it a window */
const STARTING_PROCESSES: Record<string, string> = {
  'crates/atm-fs/src/git/system.rs': 'git, with no window',
  'crates/atm-fs/src/processes/start.rs':
    'a detached process (the claim’s watcher, the server, the browser’s opener), detached from any console',
};

/** `CREATE_NO_WINDOW` or `DETACHED_PROCESS`, in the flags a `creation_flags` call is given */
const NO_CONSOLE_FLAGS = /creation_flags\([^;]*\b(0x0800_0000|0x0000_0008)\b/;

/** An integration test (a crate's `tests/`, or an `integration_tests` module), left out */
function isIntegrationTest(path: string): boolean {
  return /^(crates\/[^/]+|app\/src-tauri)\/tests\//.test(path) || /(^|\/)integration_tests(\.rs|\/)/.test(path);
}

function rustFiles(folder: string): string[] {
  return readdirSync(join(root, folder), { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith('.rs'))
    .map((entry) => relative(root, join(entry.parentPath, entry.name)).replaceAll('\\', '/'))
    .filter((path) => !isIntegrationTest(path));
}

/** Every Rust file outside integration tests: each crate's and the app's */
function sources(): string[] {
  const crates = readdirSync(join(root, 'crates'), { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => `crates/${entry.name}`);
  return [...crates, 'app/src-tauri/src'].flatMap(rustFiles);
}

const text = (path: string): string => readFileSync(join(root, path), 'utf8');

describe('atm starts no process that opens a console window on Windows', () => {
  it('processes are started only where it is known how', () => {
    const starting = sources()
      .filter((path) => /\bCommand::new\(/.test(text(path)))
      .sort();
    expect(starting).toEqual(Object.keys(STARTING_PROCESSES).sort());
  });

  it.each(Object.keys(STARTING_PROCESSES))('%s tells Windows to give its process no console window', (path) => {
    expect(text(path)).toMatch(NO_CONSOLE_FLAGS);
  });

  it('the flags are read from a creation_flags call only', () => {
    expect('creation_flags(&mut command, 0x0800_0000);').toMatch(NO_CONSOLE_FLAGS);
    expect('creation_flags(\n    &mut command,\n    0x0000_0008 | 0x0000_0200,\n);').toMatch(NO_CONSOLE_FLAGS);
    expect('creation_flags(&mut command, 0x0000_0200);').not.toMatch(NO_CONSOLE_FLAGS);
    expect('let flags = 0x0800_0000;').not.toMatch(NO_CONSOLE_FLAGS);
  });
});
