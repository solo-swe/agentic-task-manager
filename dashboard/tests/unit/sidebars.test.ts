import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { closedSidebars, keepClosedSidebars } from '../../src/lib/reviews/sidebars';

beforeEach(() => sessionStorage.clear());
afterEach(() => vi.restoreAllMocks());

describe('a review’s closed sidebars', () => {
  it('none kept: the files closed, the threads open (ATM-1456)', () => {
    expect([...closedSidebars('r1')]).toEqual(['files']);
  });

  it.each([[[]], [['files']], [['threads']], [['files', 'threads']]] as const)(
    'kept as %o, read back so, for that review only',
    (closed) => {
      keepClosedSidebars('r1', new Set(closed));
      expect([...closedSidebars('r1')]).toEqual(closed);
      expect([...closedSidebars('r2')]).toEqual(['files']);
    },
  );

  it.each([
    ['not JSON', '{', ['files']],
    ['not a list', '{"files":true}', ['files']],
    ['names of no sidebar', '["threads","tree",3]', ['threads']],
  ])('what isn’t ours (%s) reads as what of it names a sidebar, else as none kept', (_, kept, closed) => {
    sessionStorage.setItem('atm-review-sidebars:r1', kept);
    expect([...closedSidebars('r1')]).toEqual(closed);
  });

  it('without storage, nothing is kept and the files read closed', () => {
    vi.spyOn(sessionStorage, 'setItem').mockImplementation(() => {
      throw new Error('private window');
    });
    vi.spyOn(sessionStorage, 'getItem').mockImplementation(() => {
      throw new Error('private window');
    });
    expect(() => keepClosedSidebars('r1', new Set([]))).not.toThrow();
    expect([...closedSidebars('r1')]).toEqual(['files']);
  });
});
