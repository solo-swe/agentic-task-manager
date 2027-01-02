import { describe, expect, test } from 'vitest';
import { findMatches, findPattern } from '../../src/lib/reviews/canvas/pane-find';
import { paneItems, type PaneFile } from '../../src/lib/reviews/canvas/pane-items';

const lines = (n: number) => Array.from({ length: n }, (_, i) => `line ${i + 1}`);
const shown: PaneFile = {
  path: 'a.rs',
  patch: '--- a/a.rs\n+++ b/a.rs\n@@ -9,3 +9,3 @@\n line 9\n-old Value\n+new value\n line 11\n',
  text: [...lines(9), 'new value', 'line 11', 'line 12'].join('\n') + '\n',
  loaded: true,
  changed: 2,
};
const coming: PaneFile = {
  path: 'b.rs',
  patch: '--- a/b.rs\n+++ b/b.rs\n@@ -1,2 +1,2 @@\n keep\n-a value\n+A  VALUE here\n',
  text: null,
  loaded: false,
  changed: 2,
};
const items = paneItems([shown, coming], 'unified');

describe('the find pattern', () => {
  test.each([
    ['nothing', ''],
    ['only spaces', '   '],
  ])('of %s should be none', (_, q) => {
    expect(findPattern(q)).toBeNull();
  });

  test('should ignore case and take any run of whitespace for a space, its other characters as they are', () => {
    const p = findPattern('a.b  c')!;
    expect('A.B \t c'.match(p)?.[0]).toBe('A.B \t c');
    expect('axb c'.match(p)).toBeNull();
  });
});

describe('the matches of a find', () => {
  test('in the rows shown should be where in each line, removed lines too', () => {
    const inRows = findMatches(items, [shown, coming], 'value').filter((m) => m.path === 'a.rs');
    expect(inRows).toEqual([
      { id: 'a.rs#o10-', path: 'a.rs', line: 10, from: 4, to: 9 },
      { id: 'a.rs#n10', path: 'a.rs', line: 10, from: 4, to: 9 },
    ]);
  });

  test('in folded lines should name the fold and the line', () => {
    expect(findMatches(items, [shown, coming], 'line 3')).toEqual([
      { id: 'a.rs#fold1', path: 'a.rs', line: 3, from: 0, to: 6 },
    ]);
  });

  test('in a file not come yet should come from its patch’s lines, each with its number as its row will have it', () => {
    expect(findMatches(items, [shown, coming], 'a value').filter((m) => m.path === 'b.rs')).toEqual([
      { id: 'b.rs#pending', path: 'b.rs', line: 2, from: 0, to: 7 },
      { id: 'b.rs#pending', path: 'b.rs', line: 2, from: 0, to: 8 },
    ]);
  });

  test('in a file not come yet with lines removed and several hunks should number its lines as its rows will', () => {
    const later: PaneFile = {
      ...coming,
      patch:
        '--- a/b.rs\n+++ b/b.rs\n@@ -1,3 +1,2 @@\n one\n-two\n three\n@@ -10,2 +9,2 @@\n ten\n-eleven hit\n+hit eleven\n',
    };
    const found = findMatches(paneItems([later], 'unified'), [later], 'hit');
    expect(found.map((m) => m.line)).toEqual([11, 10]);
  });

  test('should come in reading order, a line’s matches left to right', () => {
    const many = findMatches(items, [shown, coming], 'e');
    const order = many.map((m) => items.findIndex((i) => i.id === m.id));
    expect(order).toEqual([...order].sort((a, b) => a - b));
  });

  test('in a rendered document should be in each block’s text as a reader sees it, at the block’s first line', () => {
    const doc: PaneFile = {
      path: 'a.md',
      patch:
        '--- a/a.md\n+++ b/a.md\n@@ -1,1 +1,3 @@\n # Title\n+\n+Some **bold** word, [a link](https://bold.example)\n',
      text: '# Title\n\nSome **bold** word, [a link](https://bold.example)\n',
      loaded: true,
      changed: 2,
      blocks: [
        { from: 1, to: 1, text: 'Title' },
        { from: 3, to: 3, text: 'Some bold word, a link' },
      ],
    };
    const found = findMatches(paneItems([doc], 'unified'), [doc], 'bold word');
    expect(found).toEqual([{ id: 'a.md#b3', path: 'a.md', line: 3, from: 5, to: 14 }]);
    expect(findMatches(paneItems([doc], 'unified'), [doc], 'example')).toEqual([]);
  });

  test('of an empty query should be none', () => {
    expect(findMatches(items, [shown, coming], ' ')).toEqual([]);
  });
});
