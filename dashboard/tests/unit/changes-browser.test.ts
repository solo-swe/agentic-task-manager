import { afterEach, describe, expect, it, vi } from 'vitest';
import { RETRY_MS, followReview, waitForEachChange, watchChanges, type ChangeNotice } from '../../src/lib/api/changes';
import { changesUrl, reviewChangesUrl, waitForChanges, waitForReviewChange } from '../../src/lib/api/http';

vi.mock('../../src/lib/api/http', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/http')>()),
  inApp: false,
  waitForChanges: vi.fn(() => new Promise(() => {})),
}));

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

function reviewWaits() {
  const asked: { project: string; review: string; since: string; signal: AbortSignal }[] = [];
  const pending: { resolve: (version: string | null) => void; reject: (e: Error) => void }[] = [];
  const wait = (project: string, review: string, since: string, signal: AbortSignal) =>
    new Promise<string | null>((resolve, reject) => {
      asked.push({ project, review, since, signal });
      pending.push({ resolve, reject });
    });
  return {
    wait,
    asked,
    answer: (version: string | null) => pending.shift()!.resolve(version),
    fail: () => pending.shift()!.reject(new Error('offline')),
  };
}

describe('following a review (ATM-1358)', () => {
  it('a version other than the one shown reads the review, and the next wait is from the version it then shows', async () => {
    const atm = reviewWaits();
    let shown = 'aaaaaaaaaaaaaaaa';
    let reads = 0;
    const read = () => ((reads += 1), (shown = 'bbbbbbbbbbbbbbbb'), Promise.resolve());
    const stop = followReview('p1', 'CR-7', () => shown, read, atm.wait);
    await vi.waitFor(() => expect(atm.asked).toHaveLength(1));
    expect(atm.asked[0]).toMatchObject({ project: 'p1', review: 'CR-7', since: 'aaaaaaaaaaaaaaaa' });
    atm.answer('bbbbbbbbbbbbbbbb');
    await vi.waitFor(() => expect(atm.asked).toHaveLength(2));
    expect(reads).toBe(1);
    expect(atm.asked[1].since).toBe('bbbbbbbbbbbbbbbb');
    stop();
    expect(atm.asked[1].signal.aborted).toBe(true);
  });

  it('a wait that ends with nothing, or with the version already shown, asks again without reading', async () => {
    const atm = reviewWaits();
    let reads = 0;
    const stop = followReview(
      'p1',
      'CR-7',
      () => 'aaaaaaaaaaaaaaaa',
      () => ((reads += 1), Promise.resolve()),
      atm.wait,
    );
    await vi.waitFor(() => expect(atm.asked).toHaveLength(1));
    atm.answer(null);
    await vi.waitFor(() => expect(atm.asked).toHaveLength(2));
    atm.answer('aaaaaaaaaaaaaaaa');
    await vi.waitFor(() => expect(atm.asked).toHaveLength(3));
    expect(reads).toBe(0);
    stop();
  });

  it('the next wait waits for the read, which may fail', async () => {
    const atm = reviewWaits();
    let finish = () => {};
    const read = () => new Promise<void>((_, reject) => (finish = () => reject(new Error('gone'))));
    const stop = followReview('p1', 'CR-7', () => 'aaaaaaaaaaaaaaaa', read, atm.wait);
    await vi.waitFor(() => expect(atm.asked).toHaveLength(1));
    atm.answer('bbbbbbbbbbbbbbbb');
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(atm.asked).toHaveLength(1);
    finish();
    await vi.waitFor(() => expect(atm.asked).toHaveLength(2));
    stop();
  });

  it('a refusal or a failed request is asked again after a pause; with no version shown, nothing is asked', async () => {
    const atm = reviewWaits();
    const paused: number[] = [];
    const after = (ms: number) => (paused.push(ms), Promise.resolve());
    const stop = followReview(
      'p1',
      'CR-7',
      () => 'aaaaaaaaaaaaaaaa',
      () => Promise.resolve(),
      atm.wait,
      after,
    );
    await vi.waitFor(() => expect(atm.asked).toHaveLength(1));
    atm.fail();
    await vi.waitFor(() => expect(atm.asked).toHaveLength(2));
    expect(paused).toEqual([RETRY_MS]);
    stop();
    const none = reviewWaits();
    followReview(
      'p1',
      'CR-7',
      () => null,
      () => Promise.resolve(),
      none.wait,
    );
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(none.asked).toEqual([]);
  });

  it('an answer after the end reads nothing and asks nothing again', async () => {
    const atm = reviewWaits();
    let reads = 0;
    const stop = followReview(
      'p1',
      'CR-7',
      () => 'aaaaaaaaaaaaaaaa',
      () => ((reads += 1), Promise.resolve()),
      atm.wait,
    );
    await vi.waitFor(() => expect(atm.asked).toHaveLength(1));
    stop();
    atm.answer('bbbbbbbbbbbbbbbb');
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(reads).toBe(0);
    expect(atm.asked).toHaveLength(1);
  });
});

describe('the review’s request (ATM-1358)', () => {
  const answering = (status: number, body?: unknown) =>
    vi.fn(() =>
      Promise.resolve(
        new Response(body === undefined ? null : JSON.stringify(body), {
          status,
          headers: { 'Content-Type': 'application/json' },
        }),
      ),
    );

  it('names the project, the review and the version shown', () => {
    expect(reviewChangesUrl('p 1', 'CR-7', 'aaaaaaaaaaaaaaaa')).toBe(
      '/api/v1/projects/p%201/reviews/CR-7/changes?since=aaaaaaaaaaaaaaaa',
    );
  });

  it('answers the new version, null after a while with none, and rejects a refusal', async () => {
    const signal = new AbortController().signal;
    const changed = answering(200, { review: 'CR-7', version: 'bbbbbbbbbbbbbbbb' });
    await expect(waitForReviewChange('p1', 'CR-7', 'aaaaaaaaaaaaaaaa', signal, changed)).resolves.toBe(
      'bbbbbbbbbbbbbbbb',
    );
    expect(changed).toHaveBeenCalledWith('/api/v1/projects/p1/reviews/CR-7/changes?since=aaaaaaaaaaaaaaaa', {
      signal,
      cache: 'no-store',
    });
    await expect(waitForReviewChange('p1', 'CR-7', 'a', signal, answering(204))).resolves.toBeNull();
    await expect(waitForReviewChange('p1', 'CR-9', 'a', signal, answering(404, { error: 'no' }))).rejects.toThrow(
      'HTTP 404',
    );
  });
});
