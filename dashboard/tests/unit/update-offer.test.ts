import { beforeEach, afterEach, describe, expect, it, vi } from 'vitest';

// What the page offers to update (lib/update-offer.svelte.ts) alone: the server's build (load.ts), the app's updates
// (api/updates.ts), what is kept (prefs.ts) and the page's build (release-notes.ts) are other modules', faked
const f = vi.hoisted(() => ({
  prefs: {} as Record<string, unknown>,
  build: 'b1' as string | undefined,
  serverBuild: vi.fn(),
  newBuildReady: vi.fn(),
  checkAppUpdate: vi.fn(),
  installAppUpdate: vi.fn(),
  restartApp: vi.fn(),
  holdChanges: vi.fn(),
}));
vi.mock('../../src/lib/prefs', () => ({
  getPref: (key: string, fallback: unknown) => (key in f.prefs ? f.prefs[key] : fallback),
  setPref: (key: string, value: unknown) => void (f.prefs[key] = value),
}));
vi.mock('../../src/lib/release-notes', () => ({ dashboardBuild: () => f.build }));
vi.mock('../../src/lib/load', () => ({ serverBuild: f.serverBuild, newBuildReady: f.newBuildReady }));
// The change API's rule (api-version.ts) and the transport's hold (http.ts), faked: a server at `9.0` doesn't fit
vi.mock('../../src/lib/api-version', () => ({
  apiFit: (api: unknown) => (api === '9.0' ? 'server-newer' : 'compatible'),
  holdsChanges: (fit: string) => fit === 'server-newer',
  PAGE_CHANGES_HELD: 'reload',
}));
vi.mock('../../src/lib/api/http', () => ({ holdChanges: f.holdChanges }));
vi.mock('../../src/lib/api/updates', () => ({
  UPDATE_CHECK_MS: 1000,
  RESTART_WAIT_MS: 50,
  checkAppUpdate: f.checkAppUpdate,
  installAppUpdate: f.installAppUpdate,
  restartApp: f.restartApp,
}));

const { UpdateOffer } = await import('../../src/lib/update-offer.svelte');

/** An offer in the app, or in the browser */
const inApp = () => new UpdateOffer(() => true);
const inBrowser = () => new UpdateOffer(() => false);

beforeEach(() => {
  f.prefs = {};
  f.build = 'b1';
  f.serverBuild.mockReset().mockResolvedValue(null);
  f.newBuildReady.mockReset().mockReturnValue(false);
  f.checkAppUpdate.mockReset().mockResolvedValue({ status: 'up_to_date', current_version: '1.0.0' });
  f.installAppUpdate.mockReset();
  f.restartApp.mockReset().mockResolvedValue(undefined);
  f.holdChanges.mockReset();
});
afterEach(() => {
  vi.useRealTimers();
});

describe('a newer dashboard on the server', () => {
  it('offered unless this build was dismissed; dismissed, kept away for that build', async () => {
    f.serverBuild.mockResolvedValue({ build: 'b2', version: '1.3.0' });
    f.newBuildReady.mockReturnValue(true);
    const offer = inBrowser();
    await offer.checkServerBuild();
    expect(f.newBuildReady).toHaveBeenCalledWith('b1', 'b2', '');
    expect([offer.newVersionReady, offer.newVersion]).toEqual([true, '1.3.0']);
    offer.dismissNewVersion();
    expect([offer.newVersionReady, f.prefs.dismissedBuild]).toEqual([false, 'b2']);
    // Without storage, the page remembers it itself
    f.prefs = {};
    await offer.checkServerBuild();
    expect(f.newBuildReady).toHaveBeenLastCalledWith('b1', 'b2', 'b2');
  });

  it('a server that doesn’t say changes nothing', async () => {
    const offer = inBrowser();
    await offer.checkServerBuild();
    expect([offer.newVersionReady, offer.newVersion, f.newBuildReady.mock.calls.length]).toEqual([false, null, 0]);
    expect([offer.changesHeld, f.holdChanges.mock.calls.length]).toEqual([false, 0]);
  });

  it('a server of another change API holds the tab’s changes until it fits again (ATM-1196)', async () => {
    const offer = inBrowser();
    f.serverBuild.mockResolvedValue({ build: 'b2', version: '2.0.0', api: '9.0' });
    await offer.checkServerBuild();
    expect([offer.changesHeld, f.holdChanges.mock.lastCall]).toEqual([true, ['reload']]);
    f.serverBuild.mockResolvedValue({ build: 'b1', version: '1.0.0', api: '1.0' });
    await offer.checkServerBuild();
    expect([offer.changesHeld, f.holdChanges.mock.lastCall]).toEqual([false, [null]]);
  });

  it('in the app nothing is held: the page is its own atm’s', async () => {
    const offer = inApp();
    f.serverBuild.mockResolvedValue({ build: 'b2', version: '2.0.0', api: '9.0' });
    await offer.checkServerBuild();
    expect([offer.changesHeld, f.holdChanges.mock.lastCall]).toEqual([false, [null]]);
  });

  it('dismissed before the server named one: nothing kept', () => {
    const offer = inBrowser();
    offer.dismissNewVersion();
    expect(f.prefs.dismissedBuild).toBeUndefined();
  });
});

describe('the app’s updates (T-483)', () => {
  const available = (version: string) => ({ status: 'available', update: { version } });
  /** How often the app looks on its own, as the stubbed module says */
  const UPDATE_CHECK_MS = 1000;

  it('looked for in the app only, at most every so often unless forced; a version put off isn’t offered on its own', async () => {
    await inBrowser().checkAppUpdate(0, true);
    expect(f.checkAppUpdate).not.toHaveBeenCalled();
    f.checkAppUpdate.mockResolvedValue(available('2.0.0'));
    const offer = inApp();
    await offer.checkAppUpdate(5000);
    await offer.checkAppUpdate(5500);
    expect(f.checkAppUpdate).toHaveBeenCalledTimes(1);
    expect(offer.appUpdate).toEqual({ version: '2.0.0' });
    offer.dismissAppUpdate();
    expect([offer.appUpdate, f.prefs.dismissedAppUpdate]).toEqual([null, '2.0.0']);
    // On its own (the next check, after a while), it stays put off; a newer one is offered
    await offer.checkAppUpdate(5000 + UPDATE_CHECK_MS);
    expect(offer.appUpdate).toBeNull();
    f.checkAppUpdate.mockResolvedValue(available('2.1.0'));
    await offer.checkAppUpdate(5000 + 2 * UPDATE_CHECK_MS);
    expect(offer.appUpdate).toEqual({ version: '2.1.0' });
  });

  // ATM-908: the menu's Check for Updates did nothing, with a version put off or none newer
  it('asked for, a version put off is offered again, and any earlier answer closes', async () => {
    f.prefs.dismissedAppUpdate = '2.0.0';
    const offer = inApp();
    offer.updateAnswer = { status: 'up_to_date', current_version: '1.0.0' };
    f.checkAppUpdate.mockResolvedValue(available('2.0.0'));
    await offer.checkAppUpdate(0, true);
    expect([offer.appUpdate, offer.updateAnswer]).toEqual([{ version: '2.0.0' }, null]);
  });

  it.each([
    [{ status: 'up_to_date', current_version: '1.0.0' }, 'up to date'],
    [{ status: 'not_updatable', current_version: '1.0.0' }, 'a build that doesn’t update itself'],
    [{ status: 'unknown', error: 'offline' }, 'the check failed'],
  ])('asked for, %j is the answer (%s), until closed', async (found, what) => {
    f.checkAppUpdate.mockResolvedValue(found);
    const offer = inApp();
    await offer.checkAppUpdate(0, true);
    expect([offer.appUpdate, offer.updateAnswer], what).toEqual([null, found]);
    offer.dismissUpdateAnswer();
    expect(offer.updateAnswer).toBeNull();
  });

  it('on its own, a check answers nothing; up to date drops an offer, a failed check keeps it', async () => {
    const offer = inApp();
    f.checkAppUpdate.mockResolvedValue(available('2.0.0'));
    await offer.checkAppUpdate(5000);
    f.checkAppUpdate.mockResolvedValue({ status: 'unknown', error: 'offline' });
    await offer.checkAppUpdate(5000 + UPDATE_CHECK_MS);
    expect(f.checkAppUpdate).toHaveBeenCalledTimes(2);
    expect([offer.appUpdate, offer.updateAnswer]).toEqual([{ version: '2.0.0' }, null]);
    f.checkAppUpdate.mockResolvedValue({ status: 'up_to_date', current_version: '2.0.0' });
    await offer.checkAppUpdate(5000 + 2 * UPDATE_CHECK_MS);
    expect([offer.appUpdate, offer.updateAnswer]).toEqual([null, null]);
  });

  it('installed: its download shown, then installing, then the restart; a page still here offers Restart Now', async () => {
    vi.useFakeTimers();
    f.checkAppUpdate.mockResolvedValue(available('2.0.0'));
    f.installAppUpdate.mockImplementation(async (progress: (p: unknown) => void) => {
      progress({ step: 'downloading', downloaded: 5, total: 10 });
      progress({ step: 'installing' });
      return { installed: true };
    });
    const offer = inApp();
    await offer.checkAppUpdate(0, true);
    await offer.installAppUpdate();
    expect([offer.updateDownload, offer.updateStep]).toEqual([{ downloaded: 5, total: 10 }, 'restarting']);
    expect(f.restartApp).toHaveBeenCalled();
    vi.advanceTimersByTime(50);
    expect([offer.updateStep, offer.installingUpdate]).toEqual(['installed', false]);
  });

  it('an install that fails says why; one with nothing left to install drops the offer; none offered, nothing', async () => {
    const offer = inApp();
    await offer.installAppUpdate();
    expect(f.installAppUpdate).not.toHaveBeenCalled();
    f.checkAppUpdate.mockResolvedValue(available('2.0.0'));
    await offer.checkAppUpdate(0, true);
    f.installAppUpdate.mockResolvedValueOnce({ error: 'no space' });
    await offer.installAppUpdate();
    expect([offer.updateStep, offer.updateError]).toEqual([null, 'no space']);
    f.installAppUpdate.mockResolvedValueOnce({ installed: false });
    await offer.installAppUpdate();
    expect([offer.updateStep, offer.appUpdate]).toEqual([null, null]);
  });

  it('an install under way isn’t started twice', async () => {
    f.checkAppUpdate.mockResolvedValue(available('2.0.0'));
    let finish: (r: unknown) => void = () => {};
    f.installAppUpdate.mockImplementation(() => new Promise((resolve) => (finish = resolve)));
    const offer = inApp();
    await offer.checkAppUpdate(0, true);
    const first = offer.installAppUpdate();
    expect(offer.installingUpdate).toBe(true);
    await offer.installAppUpdate();
    expect(f.installAppUpdate).toHaveBeenCalledTimes(1);
    finish({ installed: false });
    await first;
  });
});
