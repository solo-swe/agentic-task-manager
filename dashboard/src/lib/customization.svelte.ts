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
  value = $state.raw<Customization>(readCustomization(readStored(CUSTOMIZATION_COPY_KEY)));
  problem = $state<string | null>(null);
  invitation = $state<MinimalInvitation | null>(null);
  #revision: string | null = null;
  readonly #earlier = Object.keys(readStored(PREFS_KEY)).length > 0;
  #before: Customization | null = null;
  #switchBackTimer: ReturnType<typeof setTimeout> | undefined;

  async load(): Promise<void> {
    const snapshot = await loadCustomization();
    if (!snapshot) return;
    this.#take(snapshot.customization, snapshot.revision);
    if (snapshot.kept !== false || !this.#earlier) return;
    this.invitation = 'offered';
    await this.change(everything());
  }

  tryMinimal() {
    this.#before = this.value;
    this.invitation = 'tried';
    void this.change(resetView(this.value, defaultCustomization()));
    clearTimeout(this.#switchBackTimer);
    this.#switchBackTimer = setTimeout(() => {
      if (this.invitation === 'tried') this.invitation = null;
    }, SWITCH_BACK_MS);
  }

  dismissInvitation() {
    clearTimeout(this.#switchBackTimer);
    this.invitation = null;
  }

  switchBack() {
    const before = this.#before;
    this.dismissInvitation();
    if (before) void this.change(before);
  }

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

  #changes = 0;
  #stale = 0;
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
