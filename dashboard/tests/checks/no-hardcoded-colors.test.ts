// @vitest-environment node
import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';

const src = path.resolve(import.meta.dirname, '../../src');
const files = (dir: string): string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? files(path.join(dir, e.name)) : [path.join(dir, e.name)],
  );
const COLOR = /(?<![&\w])#[0-9a-fA-F]{3,8}\b|\b(?:rgba?|hsla?)\(|:\s*(?:black|white)\b/;
const definesToken = (line: string) => /^\s*--[\w-]+\s*:/.test(line);
const allowed = (file: string) => /[\\/]themes[\\/]/.test(file);

describe('no hard-coded colors', () => {
  for (const file of files(src).filter((f) => /\.(ts|svelte|css)$/.test(f) && !allowed(f))) {
    it(path.relative(src, file), () => {
      const offending = readFileSync(file, 'utf8')
        .split('\n')
        .map((line, i) => ({ line, n: i + 1 }))
        .filter(({ line }) => COLOR.test(line) && !(file.endsWith('.css') && definesToken(line)));
      expect(offending.map(({ n, line }) => `${n}: ${line.trim()}`)).toEqual([]);
    });
  }
});
