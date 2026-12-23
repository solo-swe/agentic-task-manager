import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { watchChanges, watchWorkingCopy, type ChangeNotice } from '../../src/lib/api/changes';
import { setRemoteHomes } from '../../src/lib/api/remote';

// In the app: the browser's long poll is changes-browser.test.ts
vi.mock('../../src/lib/api/http', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/http')>()),
  inApp: true,
}));

describe('the app’s changes (T-506)', () => {
  afterEach(() => clearMocks());

  /** The app's subscriptions, as the mock answers them: what was subscribed, ended, and each one's channel */
  function app() {
    const subscribed: string[] = [];
    const ended: number[] = [];
    const channels = new Map<number, number>();
    let next = 0;
    let answer: () => Promise<void> = () => Promise.resolve();
    mockIPC(async (command, args) => {
      const a = (args ?? {}) as Record<string, unknown>;
      if (command === 'unsubscribe') {
        ended.push(a.id as number);
        return true;
      }
      await answer();
      const id = ++next;
      const watch = a.watch as { kind: string; workspace: string; project: string } | undefined;
      subscribed.push(
        watch
          ? `${command} ${String(a.machine)} ${watch.kind} ${watch.workspace}/${watch.project}`
          : `${command} ${String(a.workspace)}${a.project ? `/${String(a.project)}` : ''}`,
      );
      channels.set(id, (a.channel as { id: number }).id);
      return id;
    });
    return { subscribed, ended, channels, slowly: (wait: () => Promise<void>) => (answer = wait) };
  }

  /** A message on a channel, as Tauri delivers it (the mocks' runCallback) */
  function send(channel: number, message: ChangeNotice, index = 0) {
    const internals = (window as unknown as { __TAURI_INTERNALS__: { runCallback: (id: number, m: unknown) => void } })
      .__TAURI_INTERNALS__;
    internals.runCallback(channel, { index, message });
  }

  it('watches the workspace, and the project when one is open; each message reaches the page', async () => {
    const mock = app();
    const seen: ChangeNotice[] = [];
    const stop = watchChanges('default', 'abcd1234', (c) => seen.push(c));
    await vi.waitFor(() => expect(mock.subscribed).toHaveLength(2));
    expect(mock.subscribed.sort()).toEqual(['subscribe_project default/abcd1234', 'subscribe_workspace default']);

    for (const [, channel] of mock.channels) send(channel, { workspace: 'default', project: 'abcd1234' });
    expect(seen).toHaveLength(2);

    stop();
    await vi.waitFor(() => expect(mock.ended.sort()).toEqual([1, 2]));
  });

  it('with no project open, only the workspace', async () => {
    const mock = app();
    watchChanges('work', null, () => {});
    await vi.waitFor(() => expect(mock.subscribed).toEqual(['subscribe_workspace work']));
  });

  it('ended before the app answered: unsubscribed once it does, and no message reaches the page', async () => {
    const mock = app();
    let answer = () => {};
    mock.slowly(() => new Promise<void>((resolve) => (answer = resolve)));
    const seen: ChangeNotice[] = [];
    const stop = watchChanges('default', null, (c) => seen.push(c));
    stop();
    answer();
    await vi.waitFor(() => expect(mock.ended).toEqual([1]));
    for (const [, channel] of mock.channels) send(channel, { workspace: 'default', project: null });
    expect(seen).toEqual([]);
  });

  it('a message after the end doesn’t reach the page', async () => {
    const mock = app();
    const seen: ChangeNotice[] = [];
    const stop = watchChanges('default', 'p1', (c) => seen.push(c));
    await vi.waitFor(() => expect(mock.subscribed).toHaveLength(2));
    stop();
    for (const [, channel] of mock.channels) send(channel, { workspace: 'default', project: 'p1' });
    expect(seen).toEqual([]);
  });

  // ATM-607: a live review's page follows the working copy by the app's push, not a timer
  it('watches a project’s working copy for a live review; each change reaches the page until it ends', async () => {
    const mock = app();
    let told = 0;
    const stop = watchWorkingCopy('default', 'abcd1234', () => (told += 1));
    await vi.waitFor(() => expect(mock.subscribed).toEqual(['subscribe_working_copy default/abcd1234']));
    const [[id, channel]] = [...mock.channels];
    send(channel, { workspace: 'default', project: 'abcd1234' });
    expect(told).toBe(1);
    stop();
    await vi.waitFor(() => expect(mock.ended).toEqual([id]));
    send(channel, { workspace: 'default', project: 'abcd1234' }, 1);
    expect(told).toBe(1);
  });

  // ATM-1039: a remote project's data and working copy, pushed by atm on its machine
  it('a remote project is watched on its machine, its workspace and ID there; its working copy too', async () => {
    setRemoteHomes([['atm@box', { machine: 'box', machineName: 'Build box', workspace: 'work', project: 'atm' }]]);
    const mock = app();
    const seen: ChangeNotice[] = [];
    const stop = watchChanges('default', 'atm@box', (c) => seen.push(c));
    await vi.waitFor(() => expect(mock.subscribed).toHaveLength(2));
    expect(mock.subscribed.sort()).toEqual(['subscribe_remote box project work/atm', 'subscribe_workspace default']);
    for (const [, channel] of mock.channels) send(channel, { workspace: 'work', project: 'atm' });
    expect(seen).toHaveLength(2);
    stop();
    watchWorkingCopy('default', 'atm@box', () => {});
    await vi.waitFor(() => expect(mock.subscribed).toContain('subscribe_remote box working_copy work/atm'));
    setRemoteHomes([]);
  });

  it('a subscription the app refuses, and an unsubscription that fails, are only logged', async () => {
    const log = vi.spyOn(console, 'error').mockImplementation(() => {});
    const subscribed: string[] = [];
    mockIPC((command) => {
      if (command === 'subscribe_project') throw new Error('unknown project');
      if (command === 'unsubscribe') throw new Error('gone');
      subscribed.push(command);
      return 1;
    });
    const stop = watchChanges('default', 'nope', () => {});
    await vi.waitFor(() => expect(log).toHaveBeenCalledWith('Watching for changes failed:', expect.any(Error)));
    expect(subscribed).toEqual(['subscribe_workspace']);
    stop();
    await vi.waitFor(() => expect(log).toHaveBeenCalledWith('Unsubscribing failed:', expect.any(Error)));
    log.mockRestore();
  });
});
