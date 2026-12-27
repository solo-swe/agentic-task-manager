import { describe, expect, it, vi } from 'vitest';
import type { SyncStatus } from '$generated/api';
import { loadSync, syncLineOf } from '../../src/lib/sync-line';

const NOW = Date.parse('2026-12-23T12:00:00Z');

function status(more: Partial<SyncStatus> = {}): SyncStatus {
  return {
    state: 'synced',
    last_success: '2026-12-23T11:48:00Z',
    last_failure: null,
    writes: 'empty',
    ...more,
  };
}

describe('loadSync', () => {
  it('asks the project’s sync route past the cache: its status, or none for a store that doesn’t sync', async () => {
    const fetchFn = vi.fn(async () => new Response(JSON.stringify({ sync: status() })));
    expect(await loadSync('p1', fetchFn)).toEqual(status());
    expect(fetchFn).toHaveBeenCalledWith('/api/v1/projects/p1/sync', { cache: 'no-store' });
    expect(
      await loadSync(
        'p1',
        vi.fn(async () => new Response(JSON.stringify({ sync: null }))),
      ),
    ).toBeNull();
  });

  it('an error is thrown, for the loader to log', async () => {
    await expect(
      loadSync(
        'p1',
        vi.fn(async () => new Response('no', { status: 404 })),
      ),
    ).rejects.toThrow('HTTP 404');
  });
});

describe('syncLineOf (ATM-1215)', () => {
  it('synced: how long ago, and when in its title', () => {
    const line = syncLineOf(status(), NOW);
    expect([line.text, line.offline]).toEqual(['Synced 12 m ago', false]);
    expect(line.title).toMatch(/^Last synced /);
  });

  it('offline: the failure’s message in its title, the last success after it', () => {
    const line = syncLineOf(
      status({ state: 'offline', last_failure: { at: '2026-12-23T11:59:00Z', message: 'could not reach origin' } }),
      NOW,
    );
    expect([line.text, line.offline]).toEqual(['Offline', true]);
    expect(line.title).toContain('could not reach origin');
    expect(line.title).toContain('Last synced');
  });

  it('offline with no success ever, and never synced', () => {
    const never = syncLineOf(status({ state: 'never_synced', last_success: null }), NOW);
    expect([never.text, never.title, never.offline]).toEqual(['Not synced yet', 'Never synced.', false]);
    const failing = syncLineOf(status({ state: 'offline', last_success: null }), NOW);
    expect([failing.text, failing.offline]).toEqual(['Offline', true]);
    expect(failing.title).toBe('The last sync failed.\nNever synced.');
  });

  it('refused (ATM-1372): says the remote won’t hold the data and how to move, git’s words after, the dot red', () => {
    const line = syncLineOf(
      status({
        state: 'refused',
        last_failure: { at: '2026-12-23T11:59:00Z', message: '[remote rejected] (pre-receive hook declined)' },
      }),
      NOW,
    );
    expect([line.text, line.offline]).toEqual(['Remote refuses atm’s data', true]);
    expect(line.title).toMatch(/^The remote won’t hold atm’s data/);
    expect(line.title).toContain('atm db convert --to json-git');
    expect(line.title).toContain('[remote rejected] (pre-receive hook declined)');
    expect(line.title).toContain('Last synced');
    const unsaid = syncLineOf(status({ state: 'refused', last_failure: null }), NOW);
    expect(unsaid.title.split('\n')).toHaveLength(3);
  });

  it('changes waiting to go out, whatever the state', () => {
    for (const state of ['synced', 'offline', 'refused', 'never_synced'] as const) {
      const line = syncLineOf(status({ state, writes: 'waiting' }), NOW);
      expect(line.text, state).toMatch(/ · changes waiting$/);
      expect(line.title, state).toContain('wait for the next sync');
    }
  });
});
