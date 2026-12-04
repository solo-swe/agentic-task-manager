import { describe, expect, it } from 'vitest';
import {
  changeStarts,
  changedLines,
  fenced,
  finalBlocks,
  foldKey,
  foldOver,
  isDiffMode,
  linesOf,
  linesUnder,
  nextChange,
  parseHunks,
  renderedParts,
  rowsOf,
  splitBlocks,
  unifiedBlocks,
} from '../../src/lib/reviews/diff';

// A ten-line file whose line 3 changed and whose line 8 was removed and two lines added in its place
const NEW =
  ['one', 'two', 'THREE', 'four', 'five', 'six', 'seven', 'eight a', 'eight b', 'nine', 'ten'].join('\n') + '\n';
const PATCH = [
  'diff --git a/f.txt b/f.txt',
  '--- a/f.txt',
  '+++ b/f.txt',
  '@@ -2,3 +2,3 @@',
  ' two',
  '-three',
  '+THREE',
  ' four',
  '@@ -7,3 +7,4 @@ a function',
  ' seven',
  '-eight',
  '+eight a',
  '+eight b',
  ' nine',
  '\\ No newline at end of file',
  '',
].join('\n');

describe('parseHunks', () => {
  it('reads each hunk’s place and lines, and skips the headers and the no-newline mark', () => {
    const hunks = parseHunks(PATCH);
    expect(hunks.map((h) => [h.oldStart, h.oldLines, h.newStart, h.newLines])).toEqual([
      [2, 3, 2, 3],
      [7, 3, 7, 4],
    ]);
    expect(hunks[1].lines.map((l) => l.op + l.text)).toEqual([' seven', '-eight', '+eight a', '+eight b', ' nine']);
    // A count of 1 may be left out: @@ -5 +5 @@
    expect(parseHunks('@@ -5 +5 @@\n-a\n+b\n')[0]).toMatchObject({ oldLines: 1, newLines: 1 });
  });
});

describe('the split view', () => {
  it('pairs removed and added lines, and folds the unchanged runs before, between and after', () => {
    const blocks = splitBlocks(parseHunks(PATCH), NEW);
    expect(blocks.map((b) => (b.type === 'fold' ? `fold ${b.fold.newFrom}+${b.fold.count}` : 'rows'))).toEqual([
      'fold 1+1',
      'rows',
      'fold 5+2',
      'rows',
      'fold 11+1',
    ]);
    const second = blocks[3];
    if (second.type !== 'rows') throw new Error('rows expected');
    expect(second.rows.map((r) => [r.kind, r.old, r.new, r.oldText, r.newText])).toEqual([
      ['context', 7, 7, 'seven', 'seven'],
      ['changed', 8, 8, 'eight', 'eight a'],
      ['added', null, 9, null, 'eight b'],
      ['context', 9, 10, 'nine', 'nine'],
    ]);
  });

  it('show more opens a fold into the file’s lines, joined to the rows around it', () => {
    const hunks = parseHunks(PATCH);
    const folded = splitBlocks(hunks, NEW);
    const middle = folded[2];
    if (middle.type !== 'fold') throw new Error('a fold expected');
    const open = splitBlocks(hunks, NEW, new Set([foldKey(middle.fold)]));
    expect(open.map((b) => b.type)).toEqual(['fold', 'rows', 'fold']);
    const rows = open[1].type === 'rows' ? open[1].rows : [];
    expect(rows.filter((r) => r.new === 5 || r.new === 6).map((r) => [r.old, r.new, r.newText])).toEqual([
      [5, 5, 'five'],
      [6, 6, 'six'],
    ]);
  });
});

describe('where lines are among the blocks (ATM-883: a comment box opened again at them)', () => {
  const hunks = parseHunks(PATCH);
  it('the block and its rows from the first line to the last, on its side', () => {
    const blocks = splitBlocks(hunks, NEW);
    expect(rowsOf(blocks, { side: 'new', lines: [8, 9] })).toEqual({ block: 3, from: 1, to: 2 });
    expect(rowsOf(blocks, { side: 'new', lines: [3, 3] })).toEqual({ block: 1, from: 1, to: 1 });
    // The old side: line 8 there is the changed row; its added partner has no old line
    expect(rowsOf(blocks, { side: 'old', lines: [8, 9] })).toEqual({ block: 3, from: 1, to: 3 });
    // A last line past the block's end: to its last row
    expect(rowsOf(blocks, { side: 'new', lines: [9, 40] })).toEqual({ block: 3, from: 2, to: 3 });
    expect(rowsOf(unifiedBlocks(hunks, NEW), { side: 'new', lines: [9, 9] })).toMatchObject({ block: 3 });
  });

  it('folded: the fold holding the first line; nowhere: null', () => {
    const blocks = splitBlocks(hunks, NEW);
    expect(rowsOf(blocks, { side: 'new', lines: [5, 6] })).toBe('folded');
    expect(foldOver(blocks, { side: 'new', lines: [6, 6] })).toEqual({ oldFrom: 5, newFrom: 5, count: 2 });
    expect(foldOver(blocks, { side: 'old', lines: [10, 10] })).toEqual({ oldFrom: 10, newFrom: 11, count: 1 });
    expect(foldOver(blocks, { side: 'new', lines: [3, 3] })).toBeNull();
    // Opened, the rows hold it
    const open = splitBlocks(hunks, NEW, new Set([5]));
    expect(rowsOf(open, { side: 'new', lines: [5, 6] })).toMatchObject({ block: 1 });
    // A line no row or fold holds (past the file)
    expect(rowsOf(blocks, { side: 'new', lines: [99, 99] })).toBeNull();
  });
});

describe('the unified view', () => {
  it('lists each hunk’s lines in order, numbered on their side', () => {
    const blocks = unifiedBlocks(parseHunks(PATCH), NEW);
    const first = blocks[1];
    if (first.type !== 'rows') throw new Error('rows expected');
    expect(first.rows.map((r) => [r.kind, r.old, r.new, r.text])).toEqual([
      ['context', 2, 2, 'two'],
      ['removed', 3, null, 'three'],
      ['added', null, 3, 'THREE'],
      ['context', 4, 4, 'four'],
    ]);
  });

  it('a new file is all added; a file with no hunks is one fold', () => {
    const added = unifiedBlocks(parseHunks('@@ -0,0 +1,2 @@\n+a\n+b\n'), 'a\nb\n');
    expect(added).toHaveLength(1);
    expect(unifiedBlocks([], 'a\nb\n')).toEqual([{ type: 'fold', fold: { oldFrom: 1, newFrom: 1, count: 2 } }]);
  });
});

// ATM-731: the file as it is after the change, whole and unmarked
describe('the final view', () => {
  it('is every line of the new file, in order, nothing folded, nothing removed, nothing marked', () => {
    const blocks = finalBlocks(parseHunks(PATCH), NEW);
    expect(blocks).toHaveLength(1);
    const rows = blocks[0].type === 'rows' ? blocks[0].rows : [];
    expect(rows.map((r) => r.text)).toEqual(linesOf(NEW));
    expect(rows.map((r) => r.new)).toEqual(linesOf(NEW).map((_, i) => i + 1));
    expect(new Set(rows.map((r) => r.kind))).toEqual(new Set(['context']));
    // No change to go to
    expect(changeStarts(blocks)).toEqual([]);
  });

  it('keeps each line’s old number where it had one, so a chain on an unchanged line of the old side stays on it', () => {
    const rows = (finalBlocks(parseHunks(PATCH), NEW)[0] as { rows: { old: number | null; new: number | null }[] })
      .rows;
    const at = (n: number) => rows.find((r) => r.new === n)!;
    expect(at(2).old).toBe(2);
    expect(at(3).old, 'THREE replaced three: no old line').toBeNull();
    expect([at(8).old, at(9).old], 'eight a and b were added').toEqual([null, null]);
    expect(at(10).old, 'nine moved down one').toBe(9);
    // The removed line (old 3, old 8) is on no row
    expect(rows.some((r) => r.old === 8)).toBe(false);
  });

  it('a file with no change is shown whole; a deleted file has no rows; a new one is all its lines', () => {
    expect(finalBlocks([], 'a\nb\n')[0]).toMatchObject({ type: 'rows', rows: [{ text: 'a' }, { text: 'b' }] });
    expect(finalBlocks(parseHunks('@@ -1,2 +0,0 @@\n-a\n-b\n'), null)).toEqual([]);
    const created = finalBlocks(parseHunks('@@ -0,0 +1,2 @@\n+a\n+b\n'), 'a\nb\n');
    expect(created[0]).toMatchObject({
      rows: [
        { text: 'a', kind: 'context' },
        { text: 'b', kind: 'context' },
      ],
    });
    expect(finalBlocks([], '')).toEqual([]);
  });

  it('the modes are three, and anything else is none of them', () => {
    for (const mode of ['split', 'unified', 'final']) expect(isDiffMode(mode)).toBe(true);
    for (const other of ['Final', '', null, undefined, 3]) expect(isDiffMode(other)).toBe(false);
  });
});

describe('changes, keys and marks', () => {
  it('n and p go from change to change, wrapping round', () => {
    const blocks = splitBlocks(parseHunks(PATCH), NEW);
    const starts = changeStarts(blocks);
    expect(starts).toEqual([
      [1, 1],
      [3, 1],
    ]);
    expect(nextChange(starts, null)).toEqual([1, 1]);
    expect(nextChange(starts, [1, 1])).toEqual([3, 1]);
    expect(nextChange(starts, [3, 1])).toEqual([1, 1]);
    expect(nextChange(starts, [3, 1], true)).toEqual([1, 1]);
    expect(nextChange(starts, null, true)).toEqual([3, 1]);
    expect(nextChange([], null)).toBeNull();
  });

  it('the rendered view marks the old side’s removed lines and the new side’s added ones', () => {
    const changed = changedLines(parseHunks(PATCH));
    expect([...changed.old]).toEqual([3, 8]);
    expect([...changed.new]).toEqual([3, 8, 9]);
  });

  it('a selection in the rendered view spans the lines whose boxes it crosses', () => {
    const box = (y: number) => ({ x: 0, y, width: 100, height: 20 });
    const drawn = [
      { line: 1, rects: [box(0)] },
      { line: 3, rects: [box(30)] },
      { line: 4, rects: [box(60), box(80)] },
    ];
    expect(linesUnder(drawn, [{ top: 35, bottom: 70 }])).toEqual([3, 4]);
    expect(linesUnder(drawn, [{ top: 200, bottom: 210 }])).toBeNull();
  });

  it('code is fenced longer than its backticks, with its language', () => {
    expect(fenced(['a ```` b'], 'md')).toBe('`````md\na ```` b\n`````\n');
    expect(fenced(['x'], null)).toBe('```\nx\n```\n');
  });

  // ATM-589: an empty last line is a line of the block, so the run is as tall as its rows and nothing is drawn below it
  it('keeps every line, an empty last one too; no lines, no line; one empty line, one', () => {
    // An empty last line: one newline more, as the block's text drops its last and a final newline draws no line
    expect(fenced(['x', ''], null)).toBe('```\nx\n\n\n```\n');
    expect(fenced(['', 'x', '', ''], 'rs')).toBe('```rs\n\nx\n\n\n\n```\n');
    expect(fenced(['', 'x'], 'rs')).toBe('```rs\n\nx\n```\n');
    expect(fenced([], null)).toBe('```\n```\n');
    expect(fenced([''], null)).toBe('```\n\n\n```\n');
  });

  // ATM-589: a hunk whose last line is an empty context line, before the fold that ends the file
  it('a hunk ending with an empty line: its rows are its lines, the fold the rest of the file', () => {
    const now = Array.from({ length: 40 }, (_, i) => (i + 1 === 31 ? '' : `line ${i + 1}`)).join('\n') + '\n';
    const patch = '@@ -28,4 +28,4 @@\n line 28\n-line 29\n+LINE 29\n line 30\n \n';
    const unified = unifiedBlocks(parseHunks(patch), now).find((b) => b.type === 'rows');
    expect(unified?.type === 'rows' && unified.rows.map((r) => [r.old, r.new])).toEqual([
      [28, 28],
      [29, null],
      [null, 29],
      [30, 30],
      [31, 31],
    ]);
    for (const blocks of [splitBlocks(parseHunks(patch), now), unifiedBlocks(parseHunks(patch), now)]) {
      expect(blocks.filter((b) => b.type === 'rows')).toHaveLength(1);
      const folds = blocks.filter((b) => b.type === 'fold');
      expect(folds.map((f) => f.type === 'fold' && [f.fold.newFrom, f.fold.count])).toEqual([
        [1, 27],
        [32, 9],
      ]);
    }
    const split = splitBlocks(parseHunks(patch), now).find((b) => b.type === 'rows');
    expect(split?.type === 'rows' && split.rows.map((r) => [r.old, r.new])).toEqual([
      [28, 28],
      [29, 29],
      [30, 30],
      [31, 31],
    ]);
  });

  // ATM-591: a rendered Markdown side folds whole blocks, as the source view folds lines
  describe('a rendered side’s folds', () => {
    // Ten blocks of two lines each, a blank line between: block k on lines 3k-2 and 3k-1 (1–2, 4–5, …, 28–29)
    const blocks = Array.from({ length: 10 }, (_, k) => ({ from: 3 * k + 1, to: 3 * k + 2 }));
    const total = 30;

    it('shows the blocks near a change, whole, and folds the rest, from the first line to the last', () => {
      // Line 14 is in block 5 (13–14); its context reaches 11–17: blocks 4 (10–11), 5, 6 (16–17)
      expect(renderedParts(blocks, new Set([14]), total)).toEqual([
        { type: 'fold', from: 1, to: 9 },
        { type: 'shown', from: 10, to: 18 },
        { type: 'fold', from: 19, to: 30 },
      ]);
    });

    it('a change at the start or the end: no fold before or after it', () => {
      expect(renderedParts(blocks, new Set([1]), total)).toEqual([
        { type: 'shown', from: 1, to: 6 },
        { type: 'fold', from: 7, to: 30 },
      ]);
      expect(renderedParts(blocks, new Set([29]), total)).toEqual([
        { type: 'fold', from: 1, to: 24 },
        { type: 'shown', from: 25, to: 30 },
      ]);
    });

    it('two changes far apart: two shown parts, the blocks between folded; close together, one', () => {
      expect(renderedParts(blocks, new Set([2, 29]), total).map((p) => p.type)).toEqual(['shown', 'fold', 'shown']);
      expect(renderedParts(blocks, new Set([13, 20]), total)).toEqual([
        { type: 'fold', from: 1, to: 9 },
        { type: 'shown', from: 10, to: 24 },
        { type: 'fold', from: 25, to: 30 },
      ]);
    });

    it('a fold opened by its first line is shown, joined with what is shown around it', () => {
      expect(renderedParts(blocks, new Set([14]), total, new Set([1]))).toEqual([
        { type: 'shown', from: 1, to: 18 },
        { type: 'fold', from: 19, to: 30 },
      ]);
      expect(renderedParts(blocks, new Set([14]), total, new Set([1, 19]))).toEqual([
        { type: 'shown', from: 1, to: 30 },
      ]);
    });

    it('no change on this side: one fold; no blocks known: the whole document shown', () => {
      expect(renderedParts(blocks, new Set(), total)).toEqual([{ type: 'fold', from: 1, to: 30 }]);
      expect(renderedParts([], new Set([3]), 12)).toEqual([{ type: 'shown', from: 1, to: 12 }]);
    });

    it('a block reaching into the context is shown whole, never cut', () => {
      // A long block (lines 5–40) whose last line is near a change at 42: all of it
      expect(
        renderedParts(
          [
            { from: 1, to: 2 },
            { from: 5, to: 40 },
            { from: 42, to: 42 },
          ],
          new Set([42]),
          42,
        ),
      ).toEqual([
        { type: 'fold', from: 1, to: 4 },
        { type: 'shown', from: 5, to: 42 },
      ]);
    });
  });

  it('a file ending with a newline has no empty last row', () => {
    expect(linesOf('a\nb\n')).toEqual(['a', 'b']);
    expect(linesOf('a\r\nb\r\n')).toEqual(['a', 'b']);
    // A file ending with an empty line: that line is the file's
    expect(linesOf('a\n\n')).toEqual(['a', '']);
    expect(linesOf('a')).toEqual(['a']);
    expect(linesOf('')).toEqual([]);
    expect(linesOf(null)).toEqual([]);
  });
});
