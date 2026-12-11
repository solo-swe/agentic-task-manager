// The user's customization as the page holds it (docs/ui-simplification-design.md §6, ATM-903): atm's, read when the
// page starts; until then, or when atm can't be reached, the page's last copy of it (this browser's storage), else the
// defaults. A change shows at once and is sent to atm, from the revision read: another window's change since is not
// overwritten, the page reads atm's again and says so.
import { loadCustomization, saveCustomization } from './api/customization';
import { readCustomization, type Customization, type ViewChoice } from './customization';
import { readStored, writeStored } from './prefs';

/** The page's last copy of atm's customization, in this browser's storage */
export const CUSTOMIZATION_COPY_KEY = 'atm-dashboard:customization';

class CustomizationState {
  /** What the page shows */
  value = $state.raw<Customization>(readCustomization(readStored(CUSTOMIZATION_COPY_KEY)));
  /** Why the last change wasn't kept, until the next one is */
  problem = $state<string | null>(null);
  /** The Customization dialog, open at this view (a project's, from its row or a tab: §5.1); null while closed */
  editing = $state<ViewChoice | null>(null);
  /** The revision atm's was at when read: what a change is made from (none until read) */
  #revision: string | null = null;

  /** The Customization dialog opened, at the view `choice` names */
  open(choice: ViewChoice = { kind: 'default' }) {
    this.editing = choice;
  }

  close() {
    this.editing = null;
  }

  /** atm's, read: the page's from now on, and its copy */
  async load(): Promise<void> {
    const kept = await loadCustomization();
    if (!kept) return;
    this.#take(kept.customization, kept.revision);
  }

  /** `next` shown at once and kept by atm; whether it was. Changes are sent one at a time, each from the revision the
   * one before left: one made while another is on its way waits for it, and one a newer change replaces (each is the
   * whole customization) isn't sent at all. A change's answer never shows over a newer change. */
  async change(next: Customization): Promise<boolean> {
    this.value = next;
    const change = ++this.#changes;
    const sent = this.#sending.then(() => {
      if (change <= this.#dropped) return false;
      return change === this.#changes ? this.#send(next) : true;
    });
    this.#sending = sent;
    return sent;
  }

  /** How many changes were made: the latest is the one to send */
  #changes = 0;
  /** The changes up to this one were dropped, made on a customization another window had changed */
  #dropped = 0;
  /** The change on its way to atm */
  #sending: Promise<boolean> = Promise.resolve(true);

  async #send(next: Customization): Promise<boolean> {
    const change = this.#changes;
    const saved = await saveCustomization(next, this.#revision);
    if (saved.ok) {
      if (change === this.#changes) {
        this.problem = null;
        this.#take(saved.kept.customization, saved.kept.revision);
      } else this.#revision = saved.kept.revision;
      return true;
    }
    if (saved.conflict) {
      // The changes made since were made on what is now stale: dropped too, the other window's shown instead
      this.#dropped = this.#changes;
      this.problem = 'Your customization was changed in another window: it now shows that change. Make yours again.';
      await this.load();
    } else this.problem = `Your customization couldn’t be kept: ${saved.message}`;
    return false;
  }

  #take(customization: unknown, revision: string | null) {
    this.value = readCustomization(customization);
    this.#revision = revision;
    writeStored(CUSTOMIZATION_COPY_KEY, this.value);
  }
}

export const customization = new CustomizationState();
