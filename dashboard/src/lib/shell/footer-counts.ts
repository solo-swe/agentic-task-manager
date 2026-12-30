import type { Place } from '../address';

const TASK_VIEWS: readonly string[] = ['kanban', 'list', 'graph', 'inbox'];
const ALL_TASK_VIEWS: readonly string[] = ['board', 'list'];

/** What the zoom shell's footer counts at `place` (ATM-1443): a project's tasks on its task views, the projects on All
 * projects' Board and List, nothing on any other screen */
export type FooterCounts = 'tasks' | 'projects' | null;

export function footerCountsAt(place: Place): FooterCounts {
  if (place.level !== 'view') return null;
  if (place.scope.kind === 'project') return TASK_VIEWS.includes(place.view) ? 'tasks' : null;
  return ALL_TASK_VIEWS.includes(place.view) ? 'projects' : null;
}
