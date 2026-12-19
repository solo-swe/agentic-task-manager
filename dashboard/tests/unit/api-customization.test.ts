import { beforeEach, describe, expect, it, vi } from 'vitest';
import { defaultCustomization } from '../../src/lib/customization';

// The user's customization as atm keeps it (lib/api/customization.ts, ATM-903): in the app its commands, a fake
// recording what it was asked; in the browser its route, fetch stubbed, with the page's session token (faked)
const app = vi.hoisted(() => ({
  inApp: true,
  invoke: vi.fn(),
  token: 'tok' as string | null,
}));
// The client's own request and URLs stay real (ATM-745): what reaches the fetch given is what is checked
vi.mock('../../src/lib/api/http', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../../src/lib/api/http')>()),
  get inApp() {
    return app.inApp;
  },
  browserFetch: vi.fn(),
}));
vi.mock('../../src/lib/api/review-changes', () => ({ token: async () => app.token }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: app.invoke, isTauri: () => false }));

const { CUSTOMIZATION_URL, loadCustomization, saveCustomization } = await import('../../src/lib/api/customization');

const c = defaultCustomization();
const json = (body: unknown, status = 200, etag?: string) =>
  new Response(JSON.stringify(body), { status, headers: etag ? { ETag: etag } : {} });

beforeEach(() => {
  app.inApp = true;
  app.token = 'tok';
  app.invoke.mockReset();
});

describe('loadCustomization', () => {
  it('in the app, its command’s answer; one that isn’t an object, or a refusal, is none', async () => {
    app.invoke.mockResolvedValueOnce({ customization: { x: 1 }, revision: 'r1', kept: false });
    expect(await loadCustomization()).toEqual({ customization: { x: 1 }, revision: 'r1', kept: false });
    expect(app.invoke).toHaveBeenCalledWith('customization');
    // A malformed revision is none; a missing or malformed kept says nothing is new (ATM-961)
    app.invoke.mockResolvedValueOnce({ customization: { x: 1 }, revision: 3, kept: 'no' });
    expect(await loadCustomization()).toEqual({ customization: { x: 1 }, revision: null, kept: true });
    app.invoke.mockResolvedValueOnce('x');
    expect(await loadCustomization()).toBeNull();
    app.invoke.mockRejectedValueOnce(new Error('gone'));
    expect(await loadCustomization()).toBeNull();
  });

  it('in the browser, the route’s, its ETag the revision (a weak one’s too); a refusal or not JSON is none', async () => {
    app.inApp = false;
    const fetch = vi.fn(async () => json({ customization: { x: 1 }, kept: false }, 200, '"abc"'));
    expect(await loadCustomization(fetch)).toEqual({ customization: { x: 1 }, revision: 'abc', kept: false });
    expect(fetch).toHaveBeenCalledWith(CUSTOMIZATION_URL, { cache: 'no-store' });
    fetch.mockResolvedValueOnce(json({ customization: 1, kept: true }, 200, 'W/"w1"'));
    expect(await loadCustomization(fetch)).toEqual({ customization: 1, revision: 'w1', kept: true });
    fetch.mockResolvedValueOnce(json({ customization: 1 }));
    expect(await loadCustomization(fetch)).toEqual({ customization: 1, revision: null, kept: true });
    fetch.mockResolvedValueOnce(json([]));
    expect(await loadCustomization(fetch)).toBeNull();
    fetch.mockResolvedValueOnce(json({ error: 'no' }, 500));
    expect(await loadCustomization(fetch)).toBeNull();
    fetch.mockResolvedValueOnce(new Response('not json'));
    expect(await loadCustomization(fetch)).toBeNull();
  });
});

describe('saveCustomization', () => {
  it('in the app, its command with the revision; the answer what it kept', async () => {
    app.invoke.mockResolvedValueOnce({ customization: { x: 2 }, revision: 'r2' });
    expect(await saveCustomization(c, 'r1')).toEqual({
      ok: true,
      snapshot: { customization: { x: 2 }, revision: 'r2', kept: true },
    });
    expect(app.invoke).toHaveBeenCalledWith('customize', { customization: c, revision: 'r1' });
    app.invoke.mockResolvedValueOnce(null);
    expect(await saveCustomization(c, null)).toEqual({
      ok: true,
      snapshot: { customization: undefined, revision: null, kept: true },
    });
  });

  it('in the app, a conflict is told apart from another refusal', async () => {
    app.invoke.mockRejectedValueOnce({ kind: 'conflict', message: 'changed' });
    expect(await saveCustomization(c, 'r1')).toEqual({ ok: false, conflict: true, message: 'changed' });
    app.invoke.mockRejectedValueOnce({ kind: 'invalid', message: 'bad' });
    expect(await saveCustomization(c, 'r1')).toEqual({ ok: false, conflict: false, message: 'bad' });
    app.invoke.mockRejectedValueOnce('broken');
    expect(await saveCustomization(c, 'r1')).toEqual({ ok: false, conflict: false, message: 'broken' });
  });

  it('in the browser, a PUT with the token and If-Match; without a revision, no If-Match', async () => {
    app.inApp = false;
    const fetch = vi.fn(async () => json({ customization: { x: 2 } }, 200, '"r2"'));
    expect(await saveCustomization(c, 'r1', fetch)).toEqual({
      ok: true,
      snapshot: { customization: { x: 2 }, revision: 'r2', kept: true },
    });
    expect(fetch).toHaveBeenCalledWith(CUSTOMIZATION_URL, {
      method: 'PUT',
      headers: { 'Content-Type': 'application/json', 'X-Atm-Session': 'tok', 'If-Match': '"r1"' },
      body: JSON.stringify(c),
      cache: 'no-store',
    });
    await saveCustomization(c, null, fetch);
    expect((fetch.mock.calls[1] as unknown as [string, { headers: object }])[1].headers).toEqual({
      'Content-Type': 'application/json',
      'X-Atm-Session': 'tok',
    });
  });

  it('in the browser, a 409 is a conflict, another refusal its error, a failure its message', async () => {
    app.inApp = false;
    const fetch = vi.fn(async () => json({ error: 'changed' }, 409));
    expect(await saveCustomization(c, 'r1', fetch)).toEqual({ ok: false, conflict: true, message: 'changed' });
    fetch.mockResolvedValueOnce(new Response('nope', { status: 413 }));
    expect(await saveCustomization(c, 'r1', fetch)).toEqual({ ok: false, conflict: false, message: 'HTTP 413' });
    fetch.mockRejectedValueOnce(new Error('offline'));
    expect(await saveCustomization(c, 'r1', fetch)).toEqual({ ok: false, conflict: false, message: 'offline' });
  });

  it('in the browser, a page atm didn’t serve (no token) can’t keep it, and sends nothing', async () => {
    app.inApp = false;
    app.token = null;
    const fetch = vi.fn();
    const saved = await saveCustomization(c, 'r1', fetch);
    expect(saved).toMatchObject({ ok: false, conflict: false });
    expect(fetch).not.toHaveBeenCalled();
  });
});
