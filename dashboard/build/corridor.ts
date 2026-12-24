import { readFileSync } from 'node:fs';
import type { Plugin } from 'vite';

const ID = 'virtual:atm-corridor';
const RESOLVED_ID = '\0' + ID;
export const CORRIDOR_REPOSITORY = 'https://github.com/solo-swe/corridor';
export const CORRIDOR_LICENSE = 'Apache-2.0';

/** corridor's version in a Cargo.lock: its `[[package]]` named `corridor` from crates.io; an error without one */
export function corridorVersion(cargoLock: string): string {
  for (const block of cargoLock.split(/^\[\[package\]\]$/m)) {
    const name = /^name = "([^"]*)"$/m.exec(block)?.[1];
    const version = /^version = "([^"]*)"$/m.exec(block)?.[1];
    if (name === 'corridor' && version) return version;
  }
  throw new Error('Cargo.lock has no corridor package');
}

/** `import { version, license, repository } from 'virtual:atm-corridor'`, inlined in the build */
export function corridorModule(cargoLockPath: string): Plugin {
  return {
    name: 'atm-corridor',
    resolveId: (id) => (id === ID ? RESOLVED_ID : undefined),
    load(id) {
      if (id !== RESOLVED_ID) return;
      this.addWatchFile(cargoLockPath);
      return (
        `export const version = ${JSON.stringify(corridorVersion(readFileSync(cargoLockPath, 'utf8')))};\n` +
        `export const license = ${JSON.stringify(CORRIDOR_LICENSE)};\n` +
        `export const repository = ${JSON.stringify(CORRIDOR_REPOSITORY)};\n`
      );
    },
  };
}
