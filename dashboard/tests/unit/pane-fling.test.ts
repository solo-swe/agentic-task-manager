import { describe, expect, test } from 'vitest';
import { flingStep, releaseSpeed } from '../../src/lib/reviews/canvas/pane-fling';

describe('a fling', () => {
  test('should scroll the way it was flung and slow down', () => {
    const step = flingStep(2, 16)!;
    expect(step.v).toBeCloseTo(1.9);
    expect(step.dy).toBeCloseTo(31.2);
  });

  test('upward should scroll up', () => {
    expect(flingStep(-2, 16)!.dy).toBeLessThan(0);
  });

  test('of a longer frame should slow it more', () => {
    expect(flingStep(2, 32)!.v).toBeLessThan(flingStep(2, 16)!.v);
  });

  test.each([
    ['too slow', 0.01, 16],
    ['no time', 2, 0],
  ])('%s should stop', (_, v, dt) => {
    expect(flingStep(v, dt)).toBeNull();
  });

  test('should come to a stop', () => {
    let v = 3;
    let steps = 0;
    for (let s = flingStep(v, 16); s; s = flingStep(v, 16)) [v, steps] = [s.v, steps + 1];
    expect(steps).toBeGreaterThan(10);
    expect(steps).toBeLessThan(200);
  });
});

describe('a touch’s speed on release', () => {
  test('should be the distance of its last moves over their time', () => {
    const moves = [
      { dy: 0, at: 900 },
      { dy: 20, at: 950 },
      { dy: 30, at: 1000 },
    ];
    expect(releaseSpeed(moves, 1000)).toBeCloseTo(0.5);
  });

  test('held still before lifting should be none', () => {
    expect(releaseSpeed([{ dy: 40, at: 500 }], 1000)).toBe(0);
  });

  test('of one move should be none', () => {
    expect(releaseSpeed([{ dy: 40, at: 990 }], 1000)).toBe(0);
  });

  test('of moves all at the release should be none', () => {
    const moves = [
      { dy: 10, at: 1000 },
      { dy: 10, at: 1000 },
    ];
    expect(releaseSpeed(moves, 1000)).toBe(0);
  });
});
