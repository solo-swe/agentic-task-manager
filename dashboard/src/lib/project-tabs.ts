import { addressParams, formatAddress } from './address';
import { getPref, setPref } from './prefs';
import { isView, withView, type ViewId } from './tabs';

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
