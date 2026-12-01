// A scope (All projects, or one project) and its items, each opening that scope's page (ATM-753,
// docs/sidebar-overhaul-design.md §2): 0.44.0's sidebar had them; the new tab's chooser does (ATM-755).
import { ALL_ITEMS, formatAddress, ITEMS, type Item } from './address';
import { ALL_ITEM_VIEWS, PROJECT_ITEM_VIEWS } from './tabs';

/** A scope: a project's id, or null for All projects */
export type Scope = string | null;

/** The scope's items: six for a project, four for All (no Inbox or Documents, Hakan CR-135) */
export function itemsOf(scope: Scope): readonly Item[] {
  return scope === null ? ALL_ITEMS : ITEMS;
}

/** Where `item` of `scope` opens, in `workspace`: its first view, nothing else of the page shown (no task, document or
 * filter carried over); null for an item the scope doesn't have */
export function itemAddress(workspace: string, scope: Scope, item: Item): string | null {
  const params = new URLSearchParams();
  if (workspace) params.set('workspace', workspace);
  if (scope === null) {
    const tab = ALL_ITEM_VIEWS[item]?.[0];
    if (!tab) return null;
    params.set('overview', '');
    params.set('view', tab);
  } else {
    params.set('project', scope);
    params.set('view', PROJECT_ITEM_VIEWS[item][0]);
  }
  return formatAddress(params);
}

/** A scope as the preferences kept it ('' for All projects): the new tab's first choice; a project no longer listed is
 * All. 0.44.0's sidebar wrote it; the tab-focused sidebar (ATM-807) has no scope */
export function scopeFromPref(pref: string, projects: readonly { id: string; missing?: boolean }[]): Scope {
  return projects.some((p) => p.id === pref && !p.missing) ? pref : null;
}
