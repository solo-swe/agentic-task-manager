// Each project's own tab (ATM-1074, from ATM-IN-60): the tab a project was last shown on, kept per project in the
// dashboard's preferences, so opening it again (from the project selector, a new window's Projects row) shows that
// tab, and the first time its first. An address that names a tab still opens that tab, and becomes the remembered one.
// An address naming none shows the first tab (ATM-1122): the remembered one is written into the address that opens the
// project, never guessed from an address without it, so the page, its title and Back agree.
//
// Kept on the client, in the browser's or the app's own storage (prefs.ts), never on atm's side nor a remote machine's:
// a remote project by its page ID (`<id>@<machine>`, api/remote.ts), apart from a local one of the same ID.
import { addressParams, formatAddress } from './address';
import { getPref, setPref } from './prefs';
import { isView, withView, type ViewId } from './tabs';

/** The tabs kept, by project: none when what is stored isn't an object of them (junk, `null`, a list) */
function kept(): Record<string, string> {
  const all: unknown = getPref('projectTabs', {});
  return all && typeof all === 'object' && !Array.isArray(all) ? (all as Record<string, string>) : {};
}

/** Remembers `tab` as project `project`'s */
export function rememberTab(project: string, tab: ViewId): void {
  const all = kept();
  if (all[project] === tab) return;
  setPref('projectTabs', { ...all, [project]: tab });
}

/** The tab project `project` was last on, when it is one of `shown` (the tabs the user's view shows); else none: never
 * shown, a tab atm no longer has, or one the user's view hides now */
export function rememberedTab(project: string, shown: readonly ViewId[]): ViewId | null {
  const tab = kept()[project];
  return isView(tab) && shown.includes(tab) ? tab : null;
}

/** `address` (a project's page) on project `project`'s remembered tab, or on no tab named, so it opens on its first */
export function onOwnTab(address: string, project: string, shown: readonly ViewId[]): string {
  const tab = rememberedTab(project, shown);
  if (tab) return withView(address, tab);
  const params = addressParams(address);
  params.delete('view');
  return formatAddress(params);
}
