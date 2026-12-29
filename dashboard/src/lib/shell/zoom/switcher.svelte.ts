import { placeOf } from '../../address';
import { availableView, featureOn, shownTabs } from '../../customization';
import { customization } from '../../customization.svelte';
import { chosenCount } from '../../needs-you-choice';
import { readStored, writeStored } from '../../prefs';
import { switcherEntries, type SwitcherEntries } from '../../project-switcher';
import { dashboard } from '../../state.svelte';
import { queueWalk } from './queue.svelte';

/** Where the project switcher sits (ATM-1420): along the page's bottom, its center at `x` of the window's width, or in
 * the sub-title bar's right end */
export type SwitcherPlace = { dock: 'bottom'; x: number } | { dock: 'bar' };

const PLACE_KEY = 'atm-switcher-place';
const CENTER: SwitcherPlace = { dock: 'bottom', x: 0.5 };

/** The place kept in `stored`; the bottom's center for anything else */
export function switcherPlaceOf(stored: Record<string, unknown>): SwitcherPlace {
  if (stored.dock === 'bar') return { dock: 'bar' };
  const x = stored.x;
  return stored.dock === 'bottom' && typeof x === 'number' && x >= 0 && x <= 1 ? { dock: 'bottom', x } : CENTER;
}

/** The switcher's place in this window, kept over a reload */
export class SwitcherPlacement {
  place = $state<SwitcherPlace>(switcherPlaceOf(readStored(PLACE_KEY, 'session')));

  set(place: SwitcherPlace): void {
    this.place = place;
    writeStored(PLACE_KEY, place, 'session');
  }
}

export const switcherPlacement = new SwitcherPlacement();

/** The project switcher of the page the dashboard shows: its rule (project-switcher.ts) over the workspace's projects,
 * what needs you in each, and the views the customization shows; none while its switch is off (ATM-1415) */
export function pageSwitcher(): SwitcherEntries | null {
  const c = customization.value;
  if (!featureOn(c, 'project_switcher')) return null;
  return switcherEntries(
    placeOf(dashboard.address),
    dashboard.workspace,
    dashboard.projects
      .filter((p) => !p.missing)
      .map((p) => ({
        id: p.id,
        name: dashboard.nameOf(p.id) ?? p.name,
        waiting: chosenCount(p, dashboard.needsYouChoice),
      })),
    {
      project: shownTabs<string>(availableView(c, 'project', c.project_view)),
      all: shownTabs<string>(availableView(c, 'all', c.all_projects_view)),
    },
    queueWalk.mode,
  );
}
