import { placeOf } from '../../address';
import { availableView, shownTabs } from '../../customization';
import { customization } from '../../customization.svelte';
import { chosenCount } from '../../needs-you-choice';
import { switcherEntries, type SwitcherEntries } from '../../project-switcher';
import { dashboard } from '../../state.svelte';

/** The project switcher of the page the dashboard shows: its rule (project-switcher.ts) over the workspace's projects,
 * what needs you in each, and the views the customization shows */
export function pageSwitcher(): SwitcherEntries | null {
  const c = customization.value;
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
    'pages',
  );
}
