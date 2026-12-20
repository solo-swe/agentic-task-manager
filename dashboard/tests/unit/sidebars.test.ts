import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { closedSidebars, keepClosedSidebars } from '../../src/lib/reviews/sidebars';

// The sidebars a review's page closed (lib/reviews/sidebars.ts, ATM-1139): kept per review for the session

beforeEach(() => sessionStorage.clear());
afterEach(() => vi.restoreAllMocks());

describe('a review’s closed sidebars', () => {
  it('none kept: both open', () => {
    expect([...closedSidebars('r1')]).toEqual([]);
  });

  it.each([[[]], [['files']], [['threads']], [['files', 'threads']]] as const)(
    'kept as %o, read back so, for that review only',
    (closed) => {
      keepClosedSidebars('r1', new Set(closed));
      expect([...closedSidebars('r1')]).toEqual(closed);
      expect([...closedSidebars('r2')]).toEqual([]);
    },
  );

  it.each([
    ['not JSON', '{'],
    ['not a list', '{"files":true}'],
    ['names of no sidebar', '["files","tree",3]'],
  ])('what isn’t ours (%s) reads as what of it names a sidebar', (_, kept) => {
    sessionStorage.setItem('atm-review-sidebars:r1', kept);
    expect([...closedSidebars('r1')]).toEqual(kept.startsWith('[') ? ['files'] : []);
  });

  it('without storage, nothing is kept and both read open', () => {
    vi.spyOn(sessionStorage, 'setItem').mockImplementation(() => {
      throw new Error('private window');
    });
    vi.spyOn(sessionStorage, 'getItem').mockImplementation(() => {
      throw new Error('private window');
    });
    expect(() => keepClosedSidebars('r1', new Set(['files']))).not.toThrow();
    expect([...closedSidebars('r1')]).toEqual([]);
  });
});
