import { placeAddress, placeOf, type OtherPage, type Scope } from './address';
import { crumbsOf, ITEM_VIEW, type CrumbSources } from './crumbs';
import { OVERVIEW_ICONS, VIEW_ICONS } from './tabs';
import type { IconName } from './ui/Icon.svelte';

/** A tab as the zoom shell's strip draws it (docs/zoom-shell-tabs-design.md §5): its deepest place's name, its level's
 * or view's icon, and the full crumbs, said on hover */
export interface StripTab {
  title: string;
  icon: IconName;
  crumbs: string;
}

const PAGE_ICONS: Record<OtherPage, IconName> = { settings: 'settings', help: 'info', new: 'plus' };
const ALL_PROJECTS = 'All projects';

function projectName(scope: Scope, sources: CrumbSources): string {
  if (scope.kind === 'all') return ALL_PROJECTS;
  return sources.projects.find((p) => p.id === scope.id)?.name || scope.id;
}

function viewIcon(scope: Scope, view: string): IconName {
  const icons: Record<string, IconName> = scope.kind === 'all' ? OVERVIEW_ICONS : VIEW_ICONS;
  return icons[view] ?? 'layout-dashboard';
}

/** The tab showing `address`, named from `sources`: Workspaces; a workspace's name; a project's (All projects); a
 * view's with its project's (`Kanban · atm`); an item's key, review or document; Settings, Help or New tab */
export function stripTab(address: string, sources: CrumbSources): StripTab {
  const place = placeOf(address);
  const labels = crumbsOf(address, sources).map((c) => c.label);
  const crumbs = labels.join(' › ');
  const last = labels.at(-1) ?? '';
  switch (place.level) {
    case 'workspaces':
      return { title: 'Workspaces', icon: 'layout-grid', crumbs };
    case 'page':
      return { title: last, icon: PAGE_ICONS[place.page], crumbs };
    case 'workspace': {
      const named = sources.workspaces.find((w) => w.id === place.workspace)?.name;
      return { title: named || place.workspace, icon: 'layers', crumbs };
    }
    case 'project':
      return {
        title: projectName(place.scope, sources),
        icon: place.scope.kind === 'all' ? 'layout-grid' : 'folder',
        crumbs,
      };
    case 'view':
      return {
        title: `${last} · ${projectName(place.scope, sources)}`,
        icon: viewIcon(place.scope, place.view),
        crumbs,
      };
    case 'item':
      return { title: last, icon: VIEW_ICONS[ITEM_VIEW[place.item.kind]], crumbs };
  }
}

/** Where + and a new tab open from `address` (CR-638): the top zoom level, Workspaces; with one workspace of one
 * project, that project's level, as the first run shows it */
export function topAddress(address: string, sources: CrumbSources): string {
  const mark = crumbsOf(address, sources)[0];
  return mark.level === 'project' && mark.address ? mark.address : placeAddress({ level: 'workspaces' });
}
