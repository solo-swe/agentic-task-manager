import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { GENERATED } from './generated.ts';

export const SCHEMA_DIR = fileURLToPath(new URL('../../crates/atm-common/schema', import.meta.url));

export class GenerateError extends Error {}

type Term = Record<string, string>;
type Vocabularies = { kinds: string[]; statuses: Term[]; types: Term[]; priorities: Term[]; default_priority: string };

export function typescriptVocabularies(data: Vocabularies): string {
  const missing = ['kinds', 'statuses', 'types', 'priorities', 'default_priority'].filter((k) => !(k in data));
  if (missing.length) throw new GenerateError(`common/schema/vocabularies.json: missing ${missing.join(', ')}`);
  const quoted = data.kinds.map((k) => `'${k}'`);
  const term = (t: Term) =>
    '{ ' +
    Object.entries(t)
      .map(([k, v]) => `${k}: '${v}'`)
      .join(', ') +
    ' }';
  return (
    [
      '// The status kinds and the default vocabularies, generated from crates/atm-common/schema/vocabularies.json by',
      "// dashboard/build/generate.ts: don't edit it, change that file and run `pnpm run generate` in dashboard/.",
      '',
      '/** What a status means; everything acts on kinds, never on status names. */',
      `export type StatusKind = ${quoted.join(' | ')};`,
      `export const KINDS: readonly StatusKind[] = [${quoted.join(', ')}];`,
      '',
      'export const DEFAULT_STATUSES: { id: string; label: string; kind: StatusKind }[] = [',
      ...data.statuses.map((s) => `  ${term(s)},`),
      '];',
      'export const DEFAULT_TYPES: { id: string; label: string }[] = [',
      ...data.types.map((t) => `  ${term(t)},`),
      '];',
      'export const DEFAULT_PRIORITIES: { id: string; label: string }[] = [',
      ...data.priorities.map((p) => `  ${term(p)},`),
      '];',
      `export const DEFAULT_PRIORITY = '${data.default_priority}';`,
    ].join('\n') + '\n'
  );
}

type Shortcut = { action: string; scope: string; mac: string; others: string };

export function typescriptShortcuts(data: { shortcuts?: Shortcut[] }): string {
  if (!Array.isArray(data.shortcuts)) throw new GenerateError('common/schema/shortcuts.json: missing shortcuts');
  const fields = ['action', 'scope', 'mac', 'others'] as const;
  const entry = (s: Shortcut) => {
    const absent = fields.filter((f) => typeof s[f] !== 'string');
    if (absent.length)
      throw new GenerateError(`common/schema/shortcuts.json: ${s.action ?? 'a shortcut'} has no ${absent.join(', ')}`);
    return `  { ${fields.map((f) => `${f}: '${s[f]}'`).join(', ')} },`;
  };
  return (
    [
      '// The default keys, generated from crates/atm-common/schema/shortcuts.json by dashboard/build/generate.ts:',
      "// don't edit it, change that file and run `pnpm run generate` in dashboard/.",
      '',
      '/** Each action that has a key, with its default on a Mac and on Windows and Linux */',
      'export const DEFAULT_SHORTCUTS = [',
      ...data.shortcuts.map(entry),
      '] as const;',
    ].join('\n') + '\n'
  );
}

function writeText(file: string, content: string) {
  try {
    if (readFileSync(file, 'utf8') === content) return;
  } catch {}
  mkdirSync(path.dirname(file), { recursive: true });
  const partial = `${file}.${process.pid}.tmp`;
  writeFileSync(partial, content);
  renameSync(partial, file);
}

const readSchema = (schemaDir: string, name: string) => JSON.parse(readFileSync(path.join(schemaDir, name), 'utf8'));

/** Generate .generated/dashboard/vocabularies.ts and shortcuts.ts from the schema in `schemaDir`, into `outDir`. */
export function generate(schemaDir = SCHEMA_DIR, outDir = GENERATED) {
  writeText(path.join(outDir, 'vocabularies.ts'), typescriptVocabularies(readSchema(schemaDir, 'vocabularies.json')));
  writeText(path.join(outDir, 'shortcuts.ts'), typescriptShortcuts(readSchema(schemaDir, 'shortcuts.json')));
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    generate();
  } catch (e) {
    if (!(e instanceof GenerateError)) throw e;
    process.stderr.write(`generate: ${e.message}\n`);
    process.exit(1);
  }
}
