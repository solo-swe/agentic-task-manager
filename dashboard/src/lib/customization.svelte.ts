// The user's customization as the page holds it (docs/ui-simplification-design.md §6, ATM-903): atm's, read when the
// page starts; until then, or when atm can't be reached, the page's last copy of it (this browser's storage), else the
// defaults. A change shows at once and is sent to atm, from the revision read: another window's change since is not
// overwritten, the page reads atm's again and says so.
//
// The upgrade (ATM-961, docs/ui-simplification-design.md §7): someone whose preferences come from an earlier version,
// with no customization kept yet, starts with Show everything, so nothing they use disappears, and is invited once to
// try the minimal style.
import { loadCustomization, saveCustomization } from './api/customization';
import {
  defaultCustomization,
  everything,
  readCustomization,
  resetView,
  withTabKept,
  type Customization,
  type Page,
} from './customization';
import { PREFS_KEY, readStored, writeStored } from './prefs';

/** The page's last copy of atm's customization, in this browser's storage */
export const CUSTOMIZATION_COPY_KEY = 'atm-dashboard:customization';

/** Where the invitation to try the minimal style stands: offered, or tried with its Switch back still there */
export type MinimalInvitation = 'offered' | 'tried';

/** How long Switch back stays in the corner once the minimal style is tried (it stays in Customization for good) */
export const SWITCH_BACK_MS = 30_000;

class CustomizationState {
  /** What the page shows */
  value = $state.raw<Customization>(readCustomization(readStored(CUSTOMIZATION_COPY_KEY)));
  /** Why the last change wasn't kept, until the next one is */
  problem = $state<string | null>(null);
  /** The invitation to try the minimal style, while it shows */
  invitation = $state<MinimalInvitation | null>(null);
  /** The revision atm's was at when read: what a change is made from (none until read) */
  #revision: string | null = null;
  /** Whether this browser had preferences from an earlier atm when the page started: read before anything writes
   * them */
  readonly #earlier = Object.keys(readStored(PREFS_KEY)).length > 0;
  /** What Switch back returns to */
  #before: Customization | null = null;
  #switchBackTimer: ReturnType<typeof setTimeout> | undefined;

  /** atm's, read: the page's from now on, and its copy. Nothing kept yet by someone who used an earlier atm: Show
   * everything, kept, and the invitation to try the minimal style (once: what is kept from then on is theirs) */
  async load(): Promise<void> {
    const snapshot = await loadCustomization();
    if (!snapshot) return;
    this.#take(snapshot.customization, snapshot.revision);
    if (snapshot.kept !== false || !this.#earlier) return;
    this.invitation = 'offered';
    await this.change(everything());
  }

  /** Try minimal: the defaults at once, Switch back in the corner for a while */
  tryMinimal() {
    this.#before = this.value;
    this.invitation = 'tried';
    // The defaults' views, chips and pills: never the features (ATM-964), as View's Back to the defaults
    void this.change(resetView(this.value, defaultCustomization()));
    clearTimeout(this.#switchBackTimer);
    this.#switchBackTimer = setTimeout(() => {
      if (this.invitation === 'tried') this.invitation = null;
    }, SWITCH_BACK_MS);
  }

  /** Keep everything, or Switch back's corner closed: the invitation put away */
  dismissInvitation() {
    clearTimeout(this.#switchBackTimer);
    this.invitation = null;
  }

  /** Switch back: what was shown before Try minimal, the invitation put away */
  switchBack() {
    const before = this.#before;
    this.dismissInvitation();
    if (before) void this.change(before);
  }

  /** `next` shown at once and kept by atm; whether it was. Changes are sent one at a time, each from the revision the
   * one before left: one made while another is on its way waits for it, and one a newer change replaces (each is the
   * whole customization) isn't sent at all. A change's answer never shows over a newer change. */
  async change(next: Customization): Promise<boolean> {
    this.value = next;
    const change = ++this.#changes;
    const outcome = this.#sending.then(() => {
      if (change <= this.#stale) return false;
      return change === this.#changes ? this.#send(next) : true;
    });
    this.#sending = outcome;
    return outcome;
  }

  /** How many changes were made: the latest is the one to send */
  #changes = 0;
  /** The last change made on a customization another window had changed since: it and those before it aren't sent */
  #stale = 0;
  /** The change on its way to atm */
  #sending: Promise<boolean> = Promise.resolve(true);

  async #send(next: Customization): Promise<boolean> {
    const change = this.#changes;
    const answer = await saveCustomization(next, this.#revision);
    if (answer.ok) {
      if (change === this.#changes) {
        this.problem = null;
        this.#take(answer.snapshot.customization, answer.snapshot.revision);
      } else this.#revision = answer.snapshot.revision;
      return true;
    }
    if (answer.conflict) {
      // The changes made since were made on what is now stale: not sent either, the other window's shown instead
      this.#stale = this.#changes;
      this.problem = 'Your customization was changed in another window: it now shows that change. Make yours again.';
      await this.load();
    } else this.problem = `Your customization couldn’t be kept: ${answer.message}`;
    return false;
  }

  #take(customization: unknown, revision: string | null) {
    this.value = readCustomization(customization);
    this.#revision = revision;
    writeStored(CUSTOMIZATION_COPY_KEY, this.value);
  }
}

export const customization = new CustomizationState();

/** A visited tab's Add to my tabs (§2.3): shown in `page`'s view after the tabs it shows, its feature (and that
 * feature's group) turned on when it was off (ATM-964: a link to a feature turned off still visits it) */
export function keepTab(page: Page, tab: string): void {
  void customization.change(withTabKept(customization.value, page, tab));
}
