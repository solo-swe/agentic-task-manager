// The dashboard's generated vocabularies (T-477; it was atm-cli/build.py's): the status kinds and default vocabularies
// (crates/atm-common/schema/vocabularies.json), into .generated/dashboard/ (never committed). What atm and the page
// say to each other, the data model included, is atm's Rust types, generated into api.ts by `cargo make types`.
// `pnpm run generate` runs it.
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

/** Write a file only when it changes, in one step: several processes may generate at once, and none may read half a
 * file. */
function writeText(file: string, content: string) {
  try {
    if (readFileSync(file, 'utf8') === content) return;
  } catch {
    // not written yet
  }
  mkdirSync(path.dirname(file), { recursive: true });
  const partial = `${file}.${process.pid}.tmp`;
  writeFileSync(partial, content);
  renameSync(partial, file);
}

/** Generate .generated/dashboard/vocabularies.ts from the vocabularies in `schemaDir`, into `outDir`. */
export function generate(schemaDir = SCHEMA_DIR, outDir = GENERATED) {
  const vocabularies = typescriptVocabularies(
    JSON.parse(readFileSync(path.join(schemaDir, 'vocabularies.json'), 'utf8')),
  );
  writeText(path.join(outDir, 'vocabularies.ts'), vocabularies);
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
