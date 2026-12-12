// @vitest-environment node
// The machine's git is the runtime's (ATM-987): the runtime makes it once (`Git::system()` in atm-lib's
// `runtime.rs`), and every layer below runs the git it is given, so a unit test, on a runtime of memory parts, starts
// no git. One that did started a process from a test thread, and the child held what the process had open (the
// server's start lock) until it ran git: on macOS, where that takes longest, another test then found the lock held.
// Integration tests run the machine's git on purpose and are left out; unit tests are not.
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const root = fileURLToPath(new URL('../../..', import.meta.url));

/** Where the machine's git may be named, and why */
const ALLOWED: Record<string, string> = {
  'crates/atm-lib/src/runtime.rs': 'the runtime is made of the machine’s parts there, its git one of them',
};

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

function folders(): string[] {
  const crates = readdirSync(join(root, 'crates'), { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => `crates/${entry.name}`);
  return [...crates, 'app/src-tauri/src'];
}

describe('the machine’s git', () => {
  it('is named only by the runtime, outside integration tests', () => {
    const naming = folders()
      .flatMap(rustFiles)
      .filter((path) => readFileSync(join(root, path), 'utf8').includes('Git::system('));
    expect(naming.sort()).toEqual(Object.keys(ALLOWED).sort());
  });

  it('a crate’s integration tests are told apart from its unit tests', () => {
    expect(isIntegrationTest('crates/atm-db/tests/server_lock.rs')).toBe(true);
    expect(isIntegrationTest('crates/atm-vcs/src/integration_tests/files.rs')).toBe(true);
    expect(isIntegrationTest('crates/atm-vcs/src/integration_tests.rs')).toBe(true);
    expect(isIntegrationTest('crates/atm-vcs/src/handle/tests.rs')).toBe(false);
    expect(isIntegrationTest('crates/atm-review/src/folder/tests/folders.rs')).toBe(false);
  });
});
