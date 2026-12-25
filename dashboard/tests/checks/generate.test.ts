// @vitest-environment node
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, test } from 'vitest';
import { SCHEMA_DIR, typescriptShortcuts, typescriptVocabularies } from '../../build/generate.ts';

describe('generated default keys', () => {
  const data = JSON.parse(readFileSync(path.join(SCHEMA_DIR, 'shortcuts.json'), 'utf8'));

  test('every action with its keys on both platform families', () => {
    const text = typescriptShortcuts(data);
    expect(text).toContain("  { action: 'add_to_inbox', scope: 'page', mac: 'Q', others: 'Q' },");
    expect(text).toContain(
      "  { action: 'project_tabs', scope: 'numbers', mac: 'Alt+CmdOrCtrl', others: 'Shift+CmdOrCtrl' },",
    );
    expect(text.match(/^ {2}\{ action: /gm)).toHaveLength(data.shortcuts.length);
  });

  test('a missing list or field is refused', () => {
    expect(() => typescriptShortcuts({})).toThrow('shortcuts.json: missing shortcuts');
    expect(() => typescriptShortcuts({ shortcuts: [{ action: 'help', scope: 'menu', mac: 'F1' } as never] })).toThrow(
      'shortcuts.json: help has no others',
    );
  });
});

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
