import { beforeEach, describe, expect, it, vi } from 'vitest';

// The prefs module, faked: what zoom.ts asked to keep, by key, and what it reads back. `kept.value` is the level's
const kept = vi.hoisted(() => ({
  prefs: {} as Record<string, unknown>,
  get value() {
    return this.prefs.documentZoom;
  },
  set value(v: unknown) {
    this.prefs.documentZoom = v;
  },
}));
vi.mock('../../src/lib/prefs', () => ({
  getPref: (key: string, fallback: unknown) => (kept.prefs[key] === undefined ? fallback : kept.prefs[key]),
  setPref: (key: string, value: unknown) => {
    kept.prefs[key] = value;
  },
}));

import {
  clampZoom,
  fitZoom,
  storedFit,
  storeFit,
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
    kept.prefs = {};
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

  // ATM-978: the diff viewer's two views keep a level each, beside the document viewer's
  it('keeps the diff viewer’s source and rendered levels apart from each other and from the document viewer’s', () => {
    storeZoom('panel', 150);
    storeZoom('diff-source', 125);
    storeZoom('diff-rendered', 67);
    expect([storedZoom('panel'), storedZoom('diff-source'), storedZoom('diff-rendered')]).toEqual([150, 125, 67]);
    expect(kept.value).toEqual({ panel: 150, 'diff-source': 125, 'diff-rendered': 67 });
    storeZoom('diff-source', 100);
    expect([storedZoom('diff-source'), storedZoom('diff-rendered')]).toEqual([100, 67]);
  });

  // A page 820 wide (the paper's width) and 1000 tall at 100%
  const PAGE = { width: 820, height: 1000 };
  it.each([
    // Fit width: the room's width over the page's, rounded down, within the levels
    ['width', { width: 1230, height: 600 }, PAGE, 150],
    ['width', { width: 820, height: 600 }, PAGE, 100],
    ['width', { width: 1000, height: 600 }, PAGE, 121],
    ['width', { width: 300, height: 600 }, PAGE, 50],
    ['width', { width: 4000, height: 600 }, PAGE, 200],
    // Fit page: the whole page, by the narrower of the two
    ['page', { width: 1230, height: 1000 }, PAGE, 100],
    ['page', { width: 600, height: 2000 }, PAGE, 73],
    ['page', { width: 1640, height: 1500 }, PAGE, 150],
    // A long document's whole page would be under 50%: its width instead
    ['page', { width: 1230, height: 600 }, { width: 820, height: 5000 }, 150],
    // Nothing measured yet: the default
    ['width', { width: 0, height: 0 }, PAGE, 100],
    ['page', { width: 900, height: 600 }, { width: 0, height: 0 }, 100],
    // A page with no height yet: its width
    ['page', { width: 1230, height: 600 }, { width: 820, height: 0 }, 150],
  ] as const)('fit %s in %o of %o is %i%%', (fit, room, page, level) => {
    expect(fitZoom(fit, room, page)).toBe(level);
  });

  it('keeps each viewer’s fit apart, or none; reads none from anything else', () => {
    expect(storedFit('panel')).toBeNull();
    storeFit('panel', 'width');
    storeFit('page', 'page');
    expect([storedFit('panel'), storedFit('page')]).toEqual(['width', 'page']);
    storeFit('panel', null);
    expect(storedFit('panel')).toBeNull();
    expect(kept.prefs.documentZoomFit).toEqual({ page: 'page' });
    kept.prefs.documentZoomFit = { panel: 'zoom' };
    expect(storedFit('panel')).toBeNull();
    kept.prefs.documentZoomFit = null;
    expect(storedFit('page')).toBeNull();
    storeFit('page', 'width');
    expect(storedFit('page')).toBe('width');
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
