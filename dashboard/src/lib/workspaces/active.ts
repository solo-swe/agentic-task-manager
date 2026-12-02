// Making a workspace the one this window shows, from the Workspaces screen (ATM-844, docs/workspaces-sidebar-design.md
// §5.1): as the switcher does. Tab-focused in the app, the window switches to that workspace's own tabs (ATM-842);
// elsewhere the screen stays, now in that workspace (`/w/<w>/workspaces?w=<w>`).
import { withWorkspace, workspacesPage } from '../address';
import { inApp } from '../api/http';
import { appTabs } from '../app-tabs.svelte';
import { navigate } from '../navigation';
import { dashboard } from '../state.svelte';

export function makeActive(id: string): void {
  if (inApp && appTabs.perWorkspace) {
    dashboard.openWorkspace(id);
    return;
  }
  navigate(withWorkspace(workspacesPage({ selected: id }), id));
}
