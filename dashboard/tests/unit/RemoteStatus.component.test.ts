import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ConnectionState } from '../../src/lib/api/machines';

// A remote project's page over its content (ATM-1039, docs/remote-projects-design.md §5.2): the page's state, the
// machine's connection and the app's commands fakes
const f = vi.hoisted(() => ({
  dashboard: {
    projectId: 'atm@box' as string | null,
    loaded: true,
    loadedAt: new Date(2026, 11, 14, 9, 30).getTime(),
    remoteDown: false,
    autoRefreshSeconds: 5,
    loader: { poll: vi.fn(), reload: vi.fn() },
  },
  links: {
    link: undefined as { state: ConnectionState; words: string | null; toldAt?: number } | undefined,
    problem: null as string | null,
    of: (machine: string) => (machine === 'box' ? f.links.link : undefined),
    retry: vi.fn(async () => {}),
  },
  openUrl: vi.fn(),
}));
vi.mock('../../src/lib/state.svelte', () => ({ dashboard: f.dashboard }));
vi.mock('../../src/lib/machines/links.svelte', () => ({ machineLinks: f.links }));
vi.mock('../../src/lib/api/shell', () => ({ openUrl: f.openUrl }));
vi.mock('../../src/lib/api/remote', () => ({
  remoteHome: (id: string) =>
    id === 'atm@box' ? { machine: 'box', machineName: 'Build box', workspace: 'work', project: 'atm' } : undefined,
}));

const RemoteStatus = (await import('../../src/lib/machines/RemoteStatus.svelte')).default;
const $ = (selector: string) => document.querySelector<HTMLElement>(selector);
const told = (state: ConnectionState, words: string | null) => (f.links.link = { state, words });

beforeEach(() => {
  f.dashboard.projectId = 'atm@box';
  f.dashboard.remoteDown = false;
  f.dashboard.loader.poll.mockReset();
  f.dashboard.loader.reload.mockReset();
  f.links.link = undefined;
  f.links.problem = null;
  f.links.retry.mockClear();
  f.openUrl.mockReset();
});
afterEach(() => vi.useRealTimers());

describe('a remote project’s connection on its page', () => {
  it('nothing for a local project, a machine not told of yet, or one connected', () => {
    f.dashboard.projectId = 'p1';
    told({ kind: 'offline' }, 'Build box offline');
    render(RemoteStatus);
    expect($('#remote-status')).toBeNull();
    f.dashboard.projectId = 'atm@box';
    f.links.link = undefined;
    render(RemoteStatus);
    expect($('#remote-status')).toBeNull();
    told({ kind: 'connected' }, null);
    render(RemoteStatus);
    expect($('#remote-status')).toBeNull();
  });

  it('connecting: a quiet line, nothing to press', () => {
    told({ kind: 'connecting' }, 'Connecting to Build box…');
    render(RemoteStatus);
    expect($('#remote-status')!.className).toContain('quiet');
    expect($('#remote-status')!.getAttribute('role')).toBe('status');
    expect($('#remote-status')!.textContent).toContain('Connecting to Build box…');
    expect($('#remote-retry')).toBeNull();
  });

  it('a tailnet’s approval: its page opened from the banner', async () => {
    told({ kind: 'awaiting_approval', url: 'https://login.example/a' } as ConnectionState, 'Approve the connection');
    render(RemoteStatus);
    await fireEvent.click($('#remote-approve')!);
    expect(f.openUrl).toHaveBeenCalledWith('https://login.example/a');
    expect($('#remote-retry')).toBeNull();
  });

  it('away: what happened, the last answer kept read-only, Retry now, which connects again and reads again', async () => {
    told(
      { kind: 'reconnecting', retry_in: 10, why: 'lost' } as ConnectionState,
      'Build box offline · retrying in 10 s',
    );
    render(RemoteStatus);
    const banner = $('#remote-status')!;
    expect([banner.className.includes('away'), banner.getAttribute('role')]).toEqual([true, 'alert']);
    expect(banner.textContent).toContain('Build box offline · retrying in 10 s');
    expect(banner.textContent).toContain('read-only');
    expect($('#remote-retry')!.textContent).toBe('Retry now');
    await fireEvent.click($('#remote-retry')!);
    await waitFor(() => expect(f.dashboard.loader.reload).toHaveBeenCalled());
    expect(f.links.retry).toHaveBeenCalledWith('box');
  });

  it('stopped: what to do, and Retry; why a retry failed, shown', () => {
    told({ kind: 'endpoint_unavailable' }, 'atm isn’t running on Build box');
    f.links.problem = 'no machine box';
    render(RemoteStatus);
    expect($('#remote-status')!.className).toContain('stopped');
    expect($('#remote-retry')!.textContent).toBe('Retry');
    expect($('.remote-status-problem')!.textContent).toBe('no machine box');
  });

  it('nothing loaded yet: no last answer to speak of', () => {
    f.dashboard.loaded = false;
    told({ kind: 'offline' }, 'Build box offline');
    render(RemoteStatus);
    expect($('.remote-status-kept')).toBeNull();
    f.dashboard.loaded = true;
  });

  // ATM-1055: not frozen at the seconds told: counted down, then retrying… once due
  it('away and retrying: the seconds left count down, then it says retrying…', async () => {
    vi.useFakeTimers({ now: 5_000_000 });
    f.links.link = {
      state: { kind: 'reconnecting', retry_in: 3, why: 'lost' } as ConnectionState,
      words: 'Build box offline · retrying in 3 s',
      toldAt: 5_000_000,
    };
    render(RemoteStatus);
    const words = () => $('.remote-status-words')!.textContent;
    expect(words()).toBe('Build box offline · retrying in 3 s');
    await vi.advanceTimersByTimeAsync(1_000);
    expect(words()).toBe('Build box offline · retrying in 2 s');
    await vi.advanceTimersByTimeAsync(2_000);
    expect(words()).toBe('Build box offline · retrying…');
  });

  it('while its machine is away, the page reads again on a timer', () => {
    vi.useFakeTimers();
    f.dashboard.remoteDown = true;
    told({ kind: 'offline' }, 'Build box offline');
    render(RemoteStatus);
    vi.advanceTimersByTime(10_000);
    expect(f.dashboard.loader.poll).toHaveBeenCalledTimes(2);
  });
});
