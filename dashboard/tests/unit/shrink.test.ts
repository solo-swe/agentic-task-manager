import { describe, expect, it } from 'vitest';
import { shrinkTransform } from '../../src/lib/ui/shrink';

describe('shrinkTransform', () => {
  it('a popup over a pill above it should move its center to the pill’s and take its size', () => {
    const popup = { left: 100, top: 100, width: 800, height: 400 };
    const pill = { left: 480, top: 20, width: 40, height: 20 };
    expect(shrinkTransform(popup, pill)).toBe('translate(0px, -270px) scale(0.05, 0.05)');
  });

  it('a box laid over one of its own size and place should stay where it is', () => {
    const box = { left: 10, top: 20, width: 30, height: 40 };
    expect(shrinkTransform(box, box)).toBe('translate(0px, 0px) scale(1, 1)');
  });

  it('a box of no size should only move', () => {
    const empty = { left: 0, top: 0, width: 0, height: 0 };
    expect(shrinkTransform(empty, { left: 10, top: 10, width: 20, height: 20 })).toBe(
      'translate(20px, 20px) scale(1, 1)',
    );
  });
});
