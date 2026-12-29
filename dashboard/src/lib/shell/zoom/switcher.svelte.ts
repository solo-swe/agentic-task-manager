import { placeOf } from '../../address';
import { availableView, featureOn, shownTabs } from '../../customization';
import { customization } from '../../customization.svelte';
import { chosenCount } from '../../needs-you-choice';
import { switcherEntries, type SwitcherEntries } from '../../project-switcher';
import { dashboard } from '../../state.svelte';
import { queueWalk } from './queue.svelte';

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
