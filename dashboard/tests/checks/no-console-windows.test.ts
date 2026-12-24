// @vitest-environment node
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const root = fileURLToPath(new URL('../../..', import.meta.url));

const STARTING_PROCESSES: Record<string, string> = {
  'crates/atm-fs/src/git/system.rs': 'git, with no window',
  'crates/atm-fs/src/processes/start.rs':
    'a detached process (the claim’s watcher, the server, the browser’s opener), detached from any console',
};

const NO_CONSOLE_FLAGS = /creation_flags\([^;]*\b(0x0800_0000|0x0000_0008)\b/;

function isIntegrationTest(path: string): boolean {
  return /^(crates\/[^/]+|app\/src-tauri)\/tests\//.test(path) || /(^|\/)integration_tests(\.rs|\/)/.test(path);
}

function rustFiles(folder: string): string[] {
  return readdirSync(join(root, folder), { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith('.rs'))
    .map((entry) => relative(root, join(entry.parentPath, entry.name)).replaceAll('\\', '/'))
    .filter((path) => !isIntegrationTest(path));
}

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
