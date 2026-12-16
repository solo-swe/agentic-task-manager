import { describe, expect, it } from 'vitest';
import { corridorVersion } from '../../build/corridor.ts';

// What About says of corridor (ATM-1096): its version from Cargo.lock
describe('corridorVersion', () => {
  const pkg = (name: string, version: string) =>
    `[[package]]\nname = "${name}"\nversion = "${version}"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\n`;

  it('is the version of the package named corridor, among others', () => {
    const lock = `version = 4\n\n${pkg('cookie', '0.18.1')}\n${pkg('corridor', '1.3.0')}\n${pkg('corridor-bridges', '1.0.0')}`;
    expect(corridorVersion(lock)).toBe('1.3.0');
  });

  it('is not a package whose name only starts with corridor', () => {
    expect(() => corridorVersion(pkg('corridor-bridges', '1.0.0'))).toThrow('Cargo.lock has no corridor package');
  });

  it('is an error for a Cargo.lock without corridor, or empty', () => {
    expect(() => corridorVersion(pkg('serde', '1.0.0'))).toThrow('Cargo.lock has no corridor package');
    expect(() => corridorVersion('')).toThrow('Cargo.lock has no corridor package');
  });

  it('is an error for a corridor package without a version', () => {
    expect(() => corridorVersion('[[package]]\nname = "corridor"\n')).toThrow('Cargo.lock has no corridor package');
  });
});
