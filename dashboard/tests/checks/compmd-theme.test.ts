// @vitest-environment node
// ATM-1070: the CompMD theme tokens the dashboard sets take the form CompMD's spec gives them (§9.4). A border token
// (`--compmd-border-subtle`, `--compmd-border-strong`, `--compmd-control-border`) is a whole border, a width, a style
// and a color: a timeline draws its line with `border-left: var(--compmd-border-strong)`, so a bare color there draws
// nothing. `--compmd-border-subtle-color` is the one that is a color: the sandbox's tabs and steps read it as one.
import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';

const src = path.resolve(import.meta.dirname, '../../src');
const files = (dir: string): string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? files(path.join(dir, e.name)) : [path.join(dir, e.name)],
  );

/** Every CompMD border token set in the dashboard's source, with its value */
const borderTokens = () =>
  files(src)
    .filter((f) => /\.(css|svelte)$/.test(f))
    .flatMap((f) =>
      [...readFileSync(f, 'utf8').matchAll(/(--compmd-[\w-]*border[\w-]*)\s*:\s*([^;{}]+);/g)].map((m) => ({
        file: path.relative(src, f),
        name: m[1],
        value: m[2].trim(),
      })),
    );

const WHOLE_BORDER = /^\d+(?:\.\d+)?px\s+(?:solid|dashed|dotted|double)\s+\S.*$/;

describe('CompMD theme tokens (ATM-1070)', () => {
  it('sets the border tokens a timeline, a card and the sandbox read', () => {
    const names = new Set(borderTokens().map((t) => t.name));
    for (const name of ['--compmd-border-subtle', '--compmd-border-strong', '--compmd-border-subtle-color'])
      expect(names).toContain(name);
  });

  it('a border token is a whole border: a width, a style and a color', () => {
    const bad = borderTokens().filter((t) => !t.name.endsWith('-color') && !WHOLE_BORDER.test(t.value));
    expect(bad).toEqual([]);
  });

  it('a border color token is a color, not a whole border', () => {
    const bad = borderTokens().filter((t) => t.name.endsWith('-color') && WHOLE_BORDER.test(t.value));
    expect(bad).toEqual([]);
  });
});
