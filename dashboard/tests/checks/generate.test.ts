// @vitest-environment node
// build/generate.ts: the dashboard's vocabularies from atm-common's vocabularies.json (T-477)
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, test } from 'vitest';
import { SCHEMA_DIR, typescriptVocabularies } from '../../build/generate.ts';

describe('generated vocabularies', () => {
  const data = JSON.parse(readFileSync(path.join(SCHEMA_DIR, 'vocabularies.json'), 'utf8'));

  test('the kinds and the defaults', () => {
    const text = typescriptVocabularies(data);
    expect(text).toMatch(/^export type StatusKind = 'todo' \| 'active' \| /m);
    expect(text).toContain("  { id: 'todo', label: 'To Do', kind: 'todo' },");
    expect(text).toContain(`export const DEFAULT_PRIORITY = '${data.default_priority}';`);
  });

  test('a missing list is refused', () => {
    const missing = { ...data };
    delete missing.types;
    expect(() => typescriptVocabularies(missing)).toThrow('vocabularies.json: missing types');
  });
});
