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
