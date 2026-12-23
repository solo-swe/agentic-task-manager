import { afterEach, describe, expect, it, vi } from 'vitest';
import { RETRY_MS, waitForEachChange, watchChanges, type ChangeNotice } from '../../src/lib/api/changes';
import { changesUrl, waitForChanges } from '../../src/lib/api/http';

// The browser's changes (ATM-1213): atm serve answers a long poll when the workspace or project changed, and the page
// asks again each time. The request itself is stubbed: what the loop does with each answer is what is tested here.
vi.mock('../../src/lib/api/http', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/http')>()),
  inApp: false,
  waitForChanges: vi.fn(() => new Promise(() => {})),
}));

/** A stubbed wait whose answers the test gives one at a time: each call waits for the next `answer` */
function waits() {
  const asked: { workspace: string; project: string | null; signal: AbortSignal }[] = [];
  const pending: { resolve: (answered: boolean) => void; reject: (e: Error) => void }[] = [];
  const wait = (workspace: string, project: string | null, signal: AbortSignal) =>
    new Promise<boolean>((resolve, reject) => {
      asked.push({ workspace, project, signal });
      pending.push({ resolve, reject });
    });
  return {
    wait,
    asked,
    answer: (answered: boolean) => pending.shift()!.resolve(answered),
    fail: () => pending.shift()!.reject(new Error('offline')),
  };
}

describe('the browser’s changes (ATM-1213)', () => {
  afterEach(() => vi.clearAllMocks());

  it('each answer reaches the page, and it asks again', async () => {
    const atm = waits();
    const seen: ChangeNotice[] = [];
    const stop = waitForEachChange('work', 'p1', (c) => seen.push(c), atm.wait);
    await vi.waitFor(() => expect(atm.asked).toHaveLength(1));
    expect(atm.asked[0]).toMatchObject({ workspace: 'work', project: 'p1' });
    atm.answer(true);
    await vi.waitFor(() => expect(atm.asked).toHaveLength(2));
    atm.answer(true);
    await vi.waitFor(() => expect(atm.asked).toHaveLength(3));
    expect(seen).toEqual([
      { workspace: 'work', project: 'p1' },
      { workspace: 'work', project: 'p1' },
    ]);
    stop();
    expect(atm.asked[2].signal.aborted).toBe(true);
  });

  it('a refusal or a failed request is asked again after a pause, without reaching the page', async () => {
    const atm = waits();
    const paused: number[] = [];
    const seen: ChangeNotice[] = [];
    const after = (ms: number) => (paused.push(ms), Promise.resolve());
    const stop = waitForEachChange('default', null, (c) => seen.push(c), atm.wait, after);
    await vi.waitFor(() => expect(atm.asked).toHaveLength(1));
    atm.answer(false);
    await vi.waitFor(() => expect(atm.asked).toHaveLength(2));
    atm.fail();
    await vi.waitFor(() => expect(atm.asked).toHaveLength(3));
    expect(paused).toEqual([RETRY_MS, RETRY_MS]);
    expect(seen).toEqual([]);
    stop();
  });

  it('an answer after the end doesn’t reach the page, and nothing is asked again', async () => {
    const atm = waits();
    const seen: ChangeNotice[] = [];
    const stop = waitForEachChange('default', 'p1', (c) => seen.push(c), atm.wait);
    await vi.waitFor(() => expect(atm.asked).toHaveLength(1));
    stop();
    atm.answer(true);
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(seen).toEqual([]);
    expect(atm.asked).toHaveLength(1);
  });

  it('ended during the pause after a refusal: nothing is asked again', async () => {
    const atm = waits();
    const stop = waitForEachChange('default', null, () => {}, atm.wait);
    await vi.waitFor(() => expect(atm.asked).toHaveLength(1));
    atm.answer(false);
    await new Promise((resolve) => setTimeout(resolve, 10));
    stop();
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(atm.asked).toHaveLength(1);
  });

  it('watchChanges in the browser asks atm serve, not the app', async () => {
    const stop = watchChanges('work', 'p1', () => {});
    await vi.waitFor(() => expect(waitForChanges).toHaveBeenCalledWith('work', 'p1', expect.any(AbortSignal)));
    stop();
  });
});

describe('the request (ATM-1213)', () => {
  it('names the workspace, and the project when one is open', () => {
    expect(changesUrl('default', null)).toBe('/api/v2/workspaces/default/changes');
    expect(changesUrl('my work', 'p 1')).toBe('/api/v2/workspaces/my%20work/changes?project=p%201');
  });
});
