// @vitest-environment node
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const root = fileURLToPath(new URL('../../..', import.meta.url));

const MAKING_GIT: Record<string, string> = {
  'crates/atm-lib/src/runtime.rs': 'the real runtime is made of the machine’s parts there, its git one of them',
};

const NAMING_SYSTEM_CLOCK: Record<string, string> = {
  'crates/atm-common/src/clock/system.rs': 'the adapter itself',
  'crates/atm-common/src/clock.rs': 'its module, which exports it',
  'crates/atm-common/src/lib.rs': 'the crate, which exports it',
  'crates/atm-lib/src/runtime.rs': 'the real runtime is made of the machine’s parts there, its clock one of them',
};

const NAMING_SYSTEM_ENVIRONMENT: Record<string, string> = {
  'crates/atm-common/src/environment/system.rs': 'the adapter itself',
  'crates/atm-common/src/environment.rs': 'its module, which exports it',
  'crates/atm-common/src/lib.rs': 'the crate, which exports it',
  'crates/atm-lib/src/runtime.rs': 'the real runtime is made of the machine’s parts there',
  'crates/atm-cli/src/main.rs': 'the CLI’s process loads its runtime in it, where it starts',
  'app/src-tauri/src/start.rs': 'the app loads its runtime in it, where it starts',
};

const BUILDING_RUNTIME: Record<string, string> = {
  'crates/atm-lib/src/runtime/memory.rs': 'the test runtime is built on them, its parts all fakes',
  'crates/atm-lib/src/runtime/tests.rs': 'the constructors’ own tests, on fakes before anything runs',
  'crates/atm-cli/src/main.rs': 'the CLI’s process loads it once where it starts (an adapter)',
  'crates/atm-cli/src/commands/maintenance.rs': 'the server process loads it where it starts (`atm _serve`)',
  'app/src-tauri/src/start.rs': 'the app loads it where it starts (an adapter)',
};

const FOLDER_GIVEN_A_RUNTIME: Record<string, string> = {
  'crates/atm-cli/src/main.rs': 'a command, in the runtime the process loaded',
  'crates/atm-cli/src/commands/completion/shell.rs': 'the shell’s completions, in the runtime the process loaded',
  'crates/atm-cli/src/commands/tests.rs': 'the folder’s own tests, in the test runtime',
};

const READING_CURRENT_FOLDER: Record<string, string> = {
  'crates/atm-cli/src/main.rs': 'the CLI’s process reads the folder it runs in where it starts, and hands it on',
};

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

  it('a CLI folder is made in a runtime handed to it only where the process starts, and in its own tests', () => {
    expect(naming(/\bWorkingFolder::new\(/)).toEqual(Object.keys(FOLDER_GIVEN_A_RUNTIME).sort());
  });

  it('the folder the process runs in is read only where atm starts: a test never finds this repository’s project', () => {
    expect(naming(/\bcurrent_dir\(\)/)).toEqual(Object.keys(READING_CURRENT_FOLDER).sort());
  });

  it('a crate’s integration tests are told apart from its unit tests', () => {
    expect(isIntegrationTest('crates/atm-db/tests/server_lock.rs')).toBe(true);
    expect(isIntegrationTest('crates/atm-vcs/src/integration_tests/files.rs')).toBe(true);
    expect(isIntegrationTest('crates/atm-vcs/src/integration_tests.rs')).toBe(true);
    expect(isIntegrationTest('crates/atm-vcs/src/handle/tests.rs')).toBe(false);
    expect(isIntegrationTest('crates/atm-cli/src/commands/test_project.rs')).toBe(false);
  });
});
