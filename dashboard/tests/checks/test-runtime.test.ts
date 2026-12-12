// @vitest-environment node
// Unit tests run on the test runtime (ATM-987): atm-lib's `MemoryRuntime`, of fakes (a scripted git, fake processes,
// a fixed clock, an empty environment, a state folder of the test's own). The real runtime is built only where atm
// starts, and the machine's git, clock and environment only by the real runtime, so no unit test calls git, starts a
// process, reads the time or reads the user's configuration, home or state folder. One that did started git from a test thread, and the child held what the process had open
// (the server's start lock) until it ran git: another test then found the lock held, on macOS and then on Linux.
// Integration tests run the real thing on purpose and are left out; unit tests and their helpers are not.
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const root = fileURLToPath(new URL('../../..', import.meta.url));

/** Where the machine's git may be made, and why */
const MAKING_GIT: Record<string, string> = {
  'crates/atm-lib/src/runtime.rs': 'the real runtime is made of the machine’s parts there, its git one of them',
};

/** Where the system's clock may be named, and why */
const NAMING_SYSTEM_CLOCK: Record<string, string> = {
  'crates/atm-common/src/clock/system.rs': 'the adapter itself',
  'crates/atm-common/src/clock.rs': 'its module, which exports it',
  'crates/atm-common/src/lib.rs': 'the crate, which exports it',
  'crates/atm-lib/src/runtime.rs': 'the real runtime is made of the machine’s parts there, its clock one of them',
};

/** Where the process's environment may be named, and why */
const NAMING_SYSTEM_ENVIRONMENT: Record<string, string> = {
  'crates/atm-common/src/environment/system.rs': 'the adapter itself',
  'crates/atm-common/src/environment.rs': 'its module, which exports it',
  'crates/atm-common/src/lib.rs': 'the crate, which exports it',
  'crates/atm-lib/src/runtime.rs': 'the real runtime is made of the machine’s parts there',
  'crates/atm-cli/src/real_runtime.rs': 'the CLI’s process loads its runtime in it, where it starts',
  'app/src-tauri/src/start.rs': 'the app loads its runtime in it, where it starts',
};

/** Where the real runtime may be built (beside its own constructors, which say `Self`), and why */
const BUILDING_RUNTIME: Record<string, string> = {
  'crates/atm-lib/src/runtime/memory.rs': 'the test runtime is built on them, its parts all fakes',
  'crates/atm-lib/src/runtime/tests.rs': 'the constructors’ own tests, on fakes before anything runs',
  'crates/atm-cli/src/real_runtime.rs': 'the CLI’s process loads it where it starts (an adapter)',
  'crates/atm-cli/src/commands/maintenance.rs': 'the server process loads it where it starts (`atm _serve`)',
  'app/src-tauri/src/start.rs': 'the app loads it where it starts (an adapter)',
};

/** Where a CLI folder may load its runtime by a loader of its own, and why */
const FOLDER_LOADING: Record<string, string> = {
  'crates/atm-cli/src/real_runtime.rs': 'the real runtime’s loader, where the process starts',
  'crates/atm-cli/src/commands/tests.rs': 'the loading’s own tests, with loaders of the test runtime',
};

/** Where a CLI folder may be on the real runtime, and why */
const FOLDER_ON_REAL_RUNTIME: Record<string, string> = {
  'crates/atm-cli/src/main.rs': 'a command, where the process starts',
  'crates/atm-cli/src/output/process.rs': 'the process’s task labels, where the process starts',
  'crates/atm-cli/src/commands/completion/shell.rs': 'the shell’s completions, where the process starts',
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

/** Every Rust file outside integration tests: each crate's and the app's */
function sources(): string[] {
  const crates = readdirSync(join(root, 'crates'), { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => `crates/${entry.name}`);
  return [...crates, 'app/src-tauri/src'].flatMap(rustFiles);
}

/** The files among `sources()` whose text matches `pattern` */
function naming(pattern: RegExp): string[] {
  return sources()
    .filter((path) => pattern.test(readFileSync(join(root, path), 'utf8')))
    .sort();
}

describe('unit tests run on the test runtime', () => {
  it('the machine’s git is made only by the real runtime', () => {
    expect(naming(/Git::system\(/)).toEqual(Object.keys(MAKING_GIT).sort());
  });

  it('the system’s clock is named only by its adapter and the real runtime', () => {
    expect(naming(/\bSystemClock\b/)).toEqual(Object.keys(NAMING_SYSTEM_CLOCK).sort());
  });

  it('the process’s environment is named only by its adapter, the real runtime and where atm starts', () => {
    expect(naming(/\bSystemEnvironment\b/)).toEqual(Object.keys(NAMING_SYSTEM_ENVIRONMENT).sort());
  });

  it('the real runtime is built only where atm starts, and by the test runtime', () => {
    expect(naming(/\bAtmRuntime::(new|of|load|load_in)\(/)).toEqual(Object.keys(BUILDING_RUNTIME).sort());
  });

  it('a CLI folder loads its runtime by a loader of its own only in the real runtime and the loading’s tests', () => {
    expect(naming(/\bWorkingFolder::loading\(/)).toEqual(Object.keys(FOLDER_LOADING).sort());
  });

  it('a CLI folder is on the real runtime only where the process starts', () => {
    expect(naming(/\breal_runtime::folder\(/)).toEqual(Object.keys(FOLDER_ON_REAL_RUNTIME).sort());
  });

  it('a crate’s integration tests are told apart from its unit tests', () => {
    expect(isIntegrationTest('crates/atm-db/tests/server_lock.rs')).toBe(true);
    expect(isIntegrationTest('crates/atm-vcs/src/integration_tests/files.rs')).toBe(true);
    expect(isIntegrationTest('crates/atm-vcs/src/integration_tests.rs')).toBe(true);
    expect(isIntegrationTest('crates/atm-vcs/src/handle/tests.rs')).toBe(false);
    expect(isIntegrationTest('crates/atm-cli/src/commands/test_project.rs')).toBe(false);
  });
});
