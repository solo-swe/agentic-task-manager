import { placeAddress, type Scope } from './address';
import { availableView, shownTabs, type Customization } from './customization';
import type { ProjectSummary } from './load';
import { tabEntry, type TabIcon } from './tabs';

/** A view on a project's level (docs/zoom-shell-design.md §2): its name and icon, what is in it, where its click goes */
export interface LevelTile {
  view: string;
  label: string;
  icon: TabIcon;
  line: string | null;
  address: string;
}

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** What view `view` holds, in a line, from the summaries of the projects it shows; none for a view they don't say */
export function tileLine(view: string, summaries: readonly ProjectSummary[]): string | null {
  const sum = (pick: (s: ProjectSummary) => number) => summaries.reduce((n, s) => n + pick(s), 0);
  const board = (s: ProjectSummary) => s.board_active_sprint ?? s.board;
  switch (view) {
    case 'kanban':
    case 'board':
    case 'list':
    case 'graph':
      return [
        `${sum((s) => board(s).todo.count)} to do`,
        `${sum((s) => board(s).active.count)} in progress`,
        `${sum((s) => board(s).review.count)} in review`,
      ].join(' · ');
    case 'project':
    case 'projects': {
      const total = sum((s) => s.total);
      return total ? `${Math.round((100 * sum((s) => s.done)) / total)}% done` : 'No tasks yet';
    }
    case 'reviews':
      return `${sum((s) => s.needs_you.code_reviews)} waiting for you`;
    case 'inbox':
      return `${sum((s) => s.inbox.open)} open`;
    case 'agents':
      return plural(
        sum((s) => s.agents_working),
        'agent working',
        'agents working',
      );
    case 'progress':
      return `${sum((s) => s.completions_14d.reduce((a, b) => a + b, 0))} done in 14 days`;
    case 'timeline':
      return plural(
        sum((s) => (s.active_sprint ? 1 : 0)),
        'active sprint',
        'active sprints',
      );
    default:
      return null;
  }
}

/** The tiles of `scope`'s level in `workspace`: one per view its customized tabs show, in their order */
export function levelTiles(
  workspace: string,
  scope: Scope,
  c: Customization,
  summaries: readonly ProjectSummary[],
): LevelTile[] {
  const page = scope.kind === 'all' ? 'all' : 'project';
  const views = shownTabs<string>(availableView(c, page, page === 'all' ? c.all_projects_view : c.project_view));
  return views.map((view) => {
    const { label, icon } = tabEntry(page, view);
    return {
      view,
      label,
      icon,
      line: tileLine(view, summaries),
      address: placeAddress({ level: 'view', workspace, scope, view }),
    };
  });
}
