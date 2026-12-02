import { beforeEach, describe, expect, it, vi } from 'vitest';

// The prefs module, faked: what zoom.ts asked to keep, and what it reads back
const kept = vi.hoisted(() => ({ value: undefined as unknown }));
vi.mock('../../src/lib/prefs', () => ({
  getPref: (_key: string, fallback: unknown) => (kept.value === undefined ? fallback : kept.value),
  setPref: (_key: string, value: unknown) => {
    kept.value = value;
  },
}));

import {
  clampZoom,
  storedZoom,
  storeZoom,
  zoomIn,
  zoomKey,
  zoomOut,
  ZOOM_DEFAULT,
  ZOOM_MAX,
  ZOOM_MIN,
  ZOOM_STEPS,
} from '../../src/lib/zoom';

describe('zoom (ATM-864)', () => {
  beforeEach(() => {
    kept.value = undefined;
  });

  it('steps from 50% to 200% through 100%', () => {
    expect(ZOOM_MIN).toBe(50);
    expect(ZOOM_MAX).toBe(200);
    expect(ZOOM_STEPS).toContain(ZOOM_DEFAULT);
    expect([...ZOOM_STEPS]).toEqual([...ZOOM_STEPS].sort((a, b) => a - b));
  });

  it.each([
    [100, 110, 90],
    [50, 67, 50],
    [200, 200, 175],
    [67, 75, 50],
    // Between steps: to the next step either way
    [105, 110, 100],
    [33, 50, 50],
    [250, 200, 200],
  ])('from %i%%, in is %i%% and out %i%%', (level, up, down) => {
    expect(zoomIn(level)).toBe(up);
    expect(zoomOut(level)).toBe(down);
  });

  it.each([
    [125, 125],
    [10, 50],
    [500, 200],
    [99.6, 100],
    [Number.NaN, 100],
    [Infinity, 100],
    ['150', 100],
    [null, 100],
    [undefined, 100],
  ])('clamps %s to %i', (level, clamped) => {
    expect(clampZoom(level)).toBe(clamped);
  });

  it('keeps each viewer’s level apart, and reads the default when none or a bad one is kept', () => {
    expect(storedZoom('panel')).toBe(100);
    storeZoom('panel', 150);
    storeZoom('page', 75);
    expect(storedZoom('panel')).toBe(150);
    expect(storedZoom('page')).toBe(75);
    expect(kept.value).toEqual({ panel: 150, page: 75 });
    storeZoom('page', 900);
    expect(storedZoom('page')).toBe(200);
    kept.value = null;
    expect(storedZoom('page')).toBe(100);
    kept.value = { panel: 'big' };
    expect(storedZoom('panel')).toBe(100);
  });

  const key = (key: string, mods: { meta?: boolean; ctrl?: boolean; alt?: boolean } = { meta: true }) => ({
    key,
    metaKey: !!mods.meta,
    ctrlKey: !!mods.ctrl,
    altKey: !!mods.alt,
  });

  it.each([
    ['+', 110],
    ['=', 110],
    ['-', 90],
    ['−', 90],
    ['_', 90],
    ['0', 100],
  ])('⌘%s from 100%% asks for %i%%', (k, level) => {
    expect(zoomKey(key(k), 100)).toBe(level);
    expect(zoomKey(key(k, { ctrl: true }), 100)).toBe(level);
  });

  it('⌘0 resets from any level; other keys, no modifier, or Alt ask for nothing', () => {
    expect(zoomKey(key('0'), 175)).toBe(100);
    expect(zoomKey(key('f'), 100)).toBeNull();
    expect(zoomKey(key('+', {}), 100)).toBeNull();
    expect(zoomKey(key('+', { meta: true, alt: true }), 100)).toBeNull();
  });
});
