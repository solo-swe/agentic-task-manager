// @vitest-environment node
// build/generate.ts: the dashboard's TypeScript from atm-common's schemas and vocabularies (T-477)
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, test } from 'vitest';
import {
  GenerateError,
  readSchemas,
  SCHEMA_DIR,
  typescriptTypes,
  typescriptVocabularies,
} from '../../build/generate.ts';

const schemas = readSchemas(SCHEMA_DIR);
const types = typescriptTypes(schemas);

/** A schema file of its own type `Item`, with a `Mark` among its $defs and `properties` its own */
const item = (properties: Record<string, unknown>, required: string[] = []) => ({
  'item.schema.json': {
    title: 'Item',
    type: 'object',
    required,
    properties,
    $defs: { Mark: { type: 'object', properties: { at: { type: 'string' } } } },
  },
});

describe('generated types', () => {
  test("atm-common's schemas give their definitions", () => {
    expect(types).toContain('export interface InboxItem {');
    expect(types).toMatch(/\n {2}state: 'created' \| 'discarded' \| 'injected';/);
  });

  test('every field, required or not', () => {
    const text = typescriptTypes(
      item({ id: { type: 'string' }, marks: { type: 'array', items: { $ref: '#/$defs/Mark' } } }, ['id']),
    );
    expect(text).toMatch(/\n {2}id: string;/);
    expect(text).toMatch(/\n {2}marks\?: Mark\[\];/);
  });

  test('a field that may be null, and a map (T-382)', () => {
    const text = typescriptTypes(
      item({
        mark: { anyOf: [{ $ref: '#/$defs/Mark' }, { type: 'null' }] },
        picks: { type: ['array', 'null'], items: { $ref: '#/$defs/Mark' } },
        counts: { type: 'object', additionalProperties: { type: 'integer' } },
      }),
    );
    expect(text).toMatch(/\n {2}mark\?: Mark \| null;/);
    expect(text).toMatch(/\n {2}picks\?: Mark\[\] \| null;/);
    expect(text).toMatch(/\n {2}counts\?: Record<string, number>;/);
  });

  test('a file without a title of its own gives its definitions only', () => {
    const text = typescriptTypes({ 'defs.schema.json': { type: 'object', $defs: { Mark: { type: 'object' } } } });
    expect(text).toContain('export interface Mark {');
    expect(text).not.toContain('export interface undefined');
  });

  test('a type is defined before another file refers to it', () => {
    const text = typescriptTypes({
      'a.schema.json': { title: 'A', type: 'object', properties: { b: { $ref: 'b.schema.json' } } },
      'b.schema.json': { title: 'B', type: 'object', properties: {} },
    });
    expect(text.indexOf('export interface B {')).toBeLessThan(text.indexOf('export interface A {'));
  });

  test('what the generator does not know is refused, with where it is', () => {
    expect(() => typescriptTypes(item({ estimate: { type: ['integer', 'string'] } }))).toThrow(
      new GenerateError('common/schema: Item.estimate: a list of types is one type and null'),
    );
    expect(() =>
      typescriptTypes({
        'a.schema.json': { title: 'A', type: 'object', properties: { b: { $ref: 'b.schema.json' } } },
        'b.schema.json': { title: 'B', type: 'object', properties: { a: { $ref: 'a.schema.json' } } },
      }),
    ).toThrow('the schemas refer to each other in a cycle');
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
