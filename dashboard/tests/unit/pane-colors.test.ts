import { describe, expect, test } from 'vitest';
import { colorAt, runsOfLines } from '../../src/lib/reviews/canvas/pane-colors';

describe('highlighted code, cut into runs by line', () => {
  test('should give each line the runs of its pieces, counted from the line’s start', () => {
    expect(
      runsOfLines([
        { text: 'let', color: 'blue' },
        { text: ' x = ', color: 'white' },
        { text: '1', color: 'green' },
        { text: ';\nfn', color: 'white' },
        { text: ' f', color: 'yellow' },
      ]),
    ).toEqual([
      [
        { from: 0, to: 3, color: 'blue' },
        { from: 3, to: 8, color: 'white' },
        { from: 8, to: 9, color: 'green' },
        { from: 9, to: 10, color: 'white' },
      ],
      [
        { from: 0, to: 2, color: 'white' },
        { from: 2, to: 4, color: 'yellow' },
      ],
    ]);
  });

  test('should join pieces of one color side by side', () => {
    expect(
      runsOfLines([
        { text: 'a', color: 'red' },
        { text: 'b', color: 'red' },
      ]),
    ).toEqual([[{ from: 0, to: 2, color: 'red' }]]);
  });

  test('should keep an empty line as a line with no runs', () => {
    expect(runsOfLines([{ text: 'a\n\nb', color: 'red' }])).toEqual([
      [{ from: 0, to: 1, color: 'red' }],
      [],
      [{ from: 0, to: 1, color: 'red' }],
    ]);
  });

  test('of nothing should be one empty line', () => {
    expect(runsOfLines([])).toEqual([[]]);
  });
});

describe('the color of a character', () => {
  const runs = [
    { from: 0, to: 3, color: 'blue' },
    { from: 5, to: 6, color: 'green' },
  ];

  test.each([
    ['in a run', 1, 'blue'],
    ['at a run’s start', 5, 'green'],
    ['between runs', 4, null],
    ['past the last run', 9, null],
  ])('%s should be its run’s, or none', (_, offset, color) => {
    expect(colorAt(runs, offset)).toBe(color);
  });
});
