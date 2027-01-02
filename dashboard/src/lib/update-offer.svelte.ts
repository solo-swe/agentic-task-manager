import {
  appCheckout,
  checkAppUpdate,
  installAppUpdate,
  RESTART_WAIT_MS,
  restartApp,
  UPDATE_CHECK_MS,
  type AppUpdate,
  type ReleaseStatus,
} from './api/updates';
import { apiFit, holdsChanges, PAGE_CHANGES_HELD } from './api-version';
import { holdChanges } from './api/http';
import { newBuildReady, serverBuild } from './load';
import { getPref, setPref } from './prefs';
import { dashboardBuild } from './release-notes';

/** What the page offers to update (ATM-745, out of the dashboard's state): a newer dashboard the server holds, and in
 * the atm app a newer app, with how its install goes. Nothing is installed or reloaded without the user's click. */
export class UpdateOffer {
  /** The server holds a newer dashboard than this page (after a plugin update): a bar offers to reload */
  newVersionReady = $state(false);
  /** The atm version of that dashboard, when the server says it (ATM-891: "atm 0.48.0 is ready") */
  newVersion = $state<string | null>(null);
  /** The checkout what serves the page was built from (ATM-1497): the server's, or the app's; null for a release.
   * The footer and About show it beside the version */
  checkout = $state<string | null>(null);
  /** The server speaks another change API than this page (ATM-1196): its changes are held back until a reload, and a
   * bar that can't be put off says so */
  changesHeld = $state(false);
  /** In the atm app, a newer version of the app it can install (T-483): a bar offers it, never installs by itself */
  appUpdate = $state.raw<AppUpdate | null>(null);
  /** What Check for Updates found, when it offers nothing (ATM-908): up to date, a build that doesn't update itself,
   * or why the check failed; until it is closed or an update is offered */
  updateAnswer = $state.raw<Exclude<ReleaseStatus, { status: 'available' }> | null>(null);
  /** Where the offered update's install is (T-526): downloading, installing, restarting, or installed and waiting for
   * Restart Now (the app didn't restart by itself); null before the click and after a failure */
  updateStep = $state<'downloading' | 'installing' | 'restarting' | 'installed' | null>(null);
  /** The download's bytes so far, and the archive's size when the app knows it */
  updateDownload = $state.raw<{ downloaded: number; total: number | null } | null>(null);
  /** Why the last install failed, shown on the bar */
  updateError = $state<string | null>(null);
  /** The install has started and not failed: the bar's buttons wait */
  get installingUpdate() {
    return this.updateStep !== null && this.updateStep !== 'installed';
  }
  #updateCheckedAt = 0;
  #serverBuild: string | null = null;
  #dismissedBuild = '';
  readonly #inApp: () => boolean;

  constructor(inApp: () => boolean) {
    this.#inApp = inApp;
  }

  /** Whether the server now holds a newer dashboard than this page (the plugin was updated): offer a reload, unless
   * the user dismissed this build already (in this tab, another, or before a reload). A failed check changes nothing. */
  async checkServerBuild() {
    if (this.#inApp()) this.checkout = await appCheckout();
    const server = await serverBuild();
    if (server === null) return;
    if (!this.#inApp()) this.checkout = server.checkout;
    this.changesHeld = !this.#inApp() && holdsChanges(apiFit(server.api));
    holdChanges(this.changesHeld ? PAGE_CHANGES_HELD : null);
    this.#serverBuild = server.build;
    this.newVersion = server.version;
    const dismissed = getPref('dismissedBuild', '') || this.#dismissedBuild;
    this.newVersionReady = newBuildReady(dashboardBuild(), server.build, dismissed);
  }

  /** "Not now": the bar stays away for this build, also after a reload; only another build brings it back */
  dismissNewVersion() {
    if (this.#serverBuild) {
      this.#dismissedBuild = this.#serverBuild;
      setPref('dismissedBuild', this.#serverBuild);
    }
    this.newVersionReady = false;
  }

  /** In the atm app (T-483): look for a newer version of the app, at most every UPDATE_CHECK_MS (now, `force`d by
   * the menu's Check for Updates, T-512). One put off ("Not now") isn't offered again on its own, a newer one is; asked
   * for, it is (ATM-908). Asked for, the check always answers: the update, or `updateAnswer` (up to date, a build
   * that doesn't update itself, or why it failed). A failed check on its own keeps what it offered, and says nothing */
  async checkAppUpdate(now = Date.now(), force = false) {
    if (!this.#inApp() || (!force && now - this.#updateCheckedAt < UPDATE_CHECK_MS)) return;
    this.#updateCheckedAt = now;
    const found = await checkAppUpdate();
    if (found.status === 'available') {
      const dismissed = force ? '' : getPref('dismissedAppUpdate', '');
      this.appUpdate = found.update.version !== dismissed ? found.update : null;
      if (this.appUpdate) this.updateAnswer = null;
      return;
    }
    if (found.status !== 'unknown') this.appUpdate = null;
    if (force) this.updateAnswer = found;
  }

  /** The answer to Check for Updates closed */
  dismissUpdateAnswer() {
    this.updateAnswer = null;
  }

  /** Install the offered update, on the user's click, showing how it goes: the app restarts into it, or the bar says
   * why it couldn't */
  async installAppUpdate() {
    if (!this.appUpdate || this.installingUpdate) return;
    this.updateStep = 'downloading';
    this.updateDownload = null;
    this.updateError = null;
    const result = await installAppUpdate((p) => {
      if (p.step === 'downloading') this.updateDownload = { downloaded: p.downloaded, total: p.total };
      else this.updateStep = 'installing';
    });
    if ('error' in result) {
      this.updateStep = null;
      this.updateError = result.error;
    } else if (!result.installed) {
      this.updateStep = null;
      this.appUpdate = null;
    } else await this.restartApp();
  }

  /** Restart into the installed update (after the install, or Restart Now): the app quits and starts again; a page
   * still here after RESTART_WAIT_MS offers Restart Now */
  async restartApp(wait = RESTART_WAIT_MS) {
    this.updateStep = 'restarting';
    await restartApp();
    setTimeout(() => {
      if (this.updateStep === 'restarting') this.updateStep = 'installed';
    }, wait);
  }

  /** "Not now" on the app's update: not offered again until a newer version */
  dismissAppUpdate() {
    if (this.appUpdate) setPref('dismissedAppUpdate', this.appUpdate.version);
    this.appUpdate = null;
    this.updateError = null;
  }
}
