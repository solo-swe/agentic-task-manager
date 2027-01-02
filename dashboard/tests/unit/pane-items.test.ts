import { describe, expect, test } from 'vitest';
import { paneItems, type PaneFile } from '../../src/lib/reviews/canvas/pane-items';

const patch = '--- a/a.rs\n+++ b/a.rs\n@@ -1,3 +1,3 @@\n one\n-two\n+TWO\n three\n';
const text = 'one\nTWO\nthree\n';
const loaded: PaneFile = { path: 'a.rs', patch, text, loaded: true, changed: 2 };

describe('the pane items', () => {
  test('of a file not come yet should be its head, one item for its lines, and a gap', () => {
    const items = paneItems([{ ...loaded, text: null, loaded: false }], 'unified');
    expect(items.map((i) => i.kind)).toEqual(['head', 'pending', 'gap']);
    expect(items[1]).toMatchObject({ lines: 4 });
  });

  test('of a file whose patch is not asked for yet should stand for the lines it changes', () => {
    const items = paneItems([{ ...loaded, patch: null }], 'unified');
    expect(items.map((i) => i.kind)).toEqual(['head', 'pending', 'gap']);
    expect(items[1]).toMatchObject({ lines: 2 });
  });

  test('unified should hold every row of the diff, removed ones too', () => {
    const items = paneItems([loaded], 'unified');
    expect(items.flatMap((i) => (i.kind === 'row' ? [`${i.row.kind}:${i.row.text}`] : []))).toEqual([
      'context:one',
      'removed:two',
      'added:TWO',
      'context:three',
    ]);
  });

  test('final should hold the file as it is after the change', () => {
    const items = paneItems([loaded], 'final');
    expect(items.flatMap((i) => (i.kind === 'row' ? [i.row.text] : []))).toEqual(['one', 'TWO', 'three']);
  });

  test('ids should stay the same when the file comes, and differ between a line removed and the one added there', () => {
    const before = paneItems([{ ...loaded, text: null, loaded: false }], 'unified').map((i) => i.id);
    const after = paneItems([loaded], 'unified').map((i) => i.id);
    expect(after[0]).toBe(before[0]);
    expect(after.at(-1)).toBe(before.at(-1));
    expect(new Set(after).size).toBe(after.length);
  });
});
