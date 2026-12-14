import { describe, expect, it } from 'vitest';
import type { ConnectionState } from '../../src/lib/api/machines';
import { linkDown, linkShow, offersRetry, type LinkShow } from '../../src/lib/machine-link';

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

  it('the page is down (dimmed, read-only, read on a timer) in any state told but connected', () => {
    expect(linkDown(undefined)).toBe(false);
    expect(linkDown({ kind: 'connected' })).toBe(false);
    expect(linkDown({ kind: 'connecting' })).toBe(true);
    expect(linkDown({ kind: 'offline' })).toBe(true);
  });
});
