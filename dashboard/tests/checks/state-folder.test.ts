// @vitest-environment node
// The state folder above atm-db (ATM-959, docs/layered-architecture.md §1): what atm keeps for its user is kept by a
// store of atm-db (the workspaces, the customization, the drafts, the review watches', the server's record), a part
// of the runtime; nothing above it names a path in the state folder. The configuration's folder is taken only where
// the list below says why. Tests are left out: they give a runtime a folder of their own.
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const root = fileURLToPath(new URL('../../..', import.meta.url));

/** The front ends and atm-lib: the layers above atm-db */
const ABOVE_DB = ['crates/atm-lib/src', 'crates/atm-api/src', 'crates/atm-cli/src', 'app/src-tauri/src'];

/** Where the state folder may be taken from the configuration, and why */
const ALLOWED: Record<string, string> = {
  'crates/atm-lib/src/runtime.rs':
    'the stores’ file backends, and what atm has read of other projects, are opened there',
  'crates/atm-lib/src/agents.rs': 'the skills’ copies, which the harnesses link to, are in a folder of their own there',
  'crates/atm-api/src/lib.rs': 'the server says which state folder it serves (its ID, never a path in it)',
  'crates/atm-api/src/corridor_link.rs':
    'only the server of the platform’s state folder serves corridor’s socket, whose path is outside it (ATM-1033)',
  'crates/atm-cli/src/commands/maintenance.rs': 'the server is started for the folder, its lock and log beside it',
};

/** A test file or folder, left out */
function isTest(path: string): boolean {
  return /(^|\/)(tests|integration_tests)(\.rs|\/)/.test(path) || path.endsWith('/test_project.rs');
}

function rustFiles(folder: string): string[] {
  return readdirSync(join(root, folder), { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith('.rs'))
    .map((entry) => relative(root, join(entry.parentPath, entry.name)).replaceAll('\\', '/'))
    .filter((path) => !isTest(path));
}

describe('the state folder above atm-db', () => {
  it('is taken from the configuration only where the list says why', () => {
    const taking = ABOVE_DB.flatMap(rustFiles).filter((path) =>
      readFileSync(join(root, path), 'utf8').includes('state_dir()'),
    );
    expect(taking.sort()).toEqual(Object.keys(ALLOWED).sort());
  });

  it('is the configuration’s alone: no project or runtime of a project gives it', () => {
    const giving = ABOVE_DB.flatMap(rustFiles).filter((path) =>
      /fn state_dir\(&self\)/.test(readFileSync(join(root, path), 'utf8')),
    );
    expect(giving).toEqual(['crates/atm-lib/src/config.rs']);
  });
});
