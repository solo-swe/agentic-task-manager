// The pages of their own, Settings, Help and the Workspaces screen (ATM-964, docs/settings-page-design.md §3, §4):
// in the app, each is one
// tab, shown again when it is already open (on the section or topic asked for) rather than opened twice; in the
// browser, the page itself.
import { inApp } from './api/http';
import { appTabs, isRow, type AppTabs } from './app-tabs.svelte';
import { navigate } from './navigation';
import { tabActions, type TabActions } from './tab-actions';

/** What opening a page goes through: in tests, stand-ins */
export interface PageOpener {
  app: boolean;
  tabs: Pick<AppTabs, 'shown' | 'active'>;
  actions: Pick<TabActions, 'open' | 'select'>;
  go(address: string): void;
}

const opener = (): PageOpener => ({ app: inApp, tabs: appTabs, actions: tabActions(), go: (a) => navigate(a) });

/** Page `address`, which `names` tells apart from every other: the tab already showing such a page, else a new one */
export function openPage(address: string, names: (address: string) => boolean, via: PageOpener = opener()): void {
  if (!via.app) {
    via.go(address);
    return;
  }
  const tab = via.tabs.shown.find((t) => !isRow(t) && names(t.address));
  if (!tab) {
    via.actions.open(address);
    return;
  }
  if (tab.id !== via.tabs.active) via.actions.select(tab.id);
  if (tab.address !== address) via.go(address);
}
