import { describe, expect, it } from 'vitest';
import type { ConnectionState } from '../../src/lib/api/machines';
import { linkDown, linkShow, linkWords, offersRetry, type LinkShow } from '../../src/lib/machine-link';

// ATM-1039 (docs/remote-projects-design.md §5.2): how a remote project's page shows its machine's connection
describe('a connection’s state on the page', () => {
  it.each<[ConnectionState, LinkShow, boolean]>([
    [{ kind: 'connected' }, 'none', false],
    [{ kind: 'connecting' }, 'quiet', false],
    [{ kind: 'installing', attempt: 1, sent: 0, total: 10 }, 'quiet', false],
    [{ kind: 'awaiting_approval', url: 'https://login' } as ConnectionState, 'approval', false],
    [{ kind: 'reconnecting', retry_in: 5, why: 'lost' } as ConnectionState, 'away', true],
    [{ kind: 'offline' }, 'away', true],
    [{ kind: 'endpoint_unavailable' }, 'stopped', true],
    [{ kind: 'host_key_changed' }, 'stopped', true],
    [{ kind: 'auth_failed', reason: 'no key' } as ConnectionState, 'stopped', true],
    [{ kind: 'failed', message: 'no' }, 'stopped', true],
  ])('%o shows as %s, Retry %s', (state, show, retry) => {
    expect(linkShow(state)).toBe(show);
    expect(offersRetry(show)).toBe(retry);
  });

  // ATM-1055: away and retrying, the seconds left counted down from when it was told; retrying… once due
  it.each<[number, string]>([
    [0, 'Build box offline · retrying in 10 s'],
    [999, 'Build box offline · retrying in 10 s'],
    [1_000, 'Build box offline · retrying in 9 s'],
    [9_999, 'Build box offline · retrying in 1 s'],
    [10_000, 'Build box offline · retrying…'],
    [60_000, 'Build box offline · retrying…'],
    [-5_000, 'Build box offline · retrying in 10 s'],
  ])('%i ms after it was told: %s', (after, words) => {
    const told = 1_000_000;
    const link = {
      state: { kind: 'reconnecting', retry_in: 10, why: 'lost' } as ConnectionState,
      words: 'atm-lib’s words',
      toldAt: told,
    };
    expect(linkWords(link, 'Build box', told + after)).toBe(words);
  });

  it('any other state, or one not timed, says atm-lib’s words', () => {
    expect(linkWords({ state: { kind: 'offline' }, words: 'box offline', toldAt: 0 }, 'box', 5_000)).toBe(
      'box offline',
    );
    expect(linkWords({ state: { kind: 'connected' }, words: null, toldAt: 0 }, 'box', 0)).toBeNull();
    const untimed = { state: { kind: 'reconnecting', retry_in: 3, why: 'w' } as ConnectionState, words: 'as told' };
    expect(linkWords(untimed, 'box', 99_000)).toBe('as told');
  });

  it('the page is down (dimmed, read-only, read on a timer) in any state told but connected', () => {
    expect(linkDown(undefined)).toBe(false);
    expect(linkDown({ kind: 'connected' })).toBe(false);
    expect(linkDown({ kind: 'connecting' })).toBe(true);
    expect(linkDown({ kind: 'offline' })).toBe(true);
  });
});
