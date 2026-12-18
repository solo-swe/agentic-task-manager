// What a sidebar tab shows as a card (ATM-1110, Settings ▸ Sidebar ▸ Tab size): under its id line, the title of what
// it shows (a task's name, a code review's title, a document's title) and, for a task or a review, its status. Only
// from what the page already has of the tab's project (`CardSources`): a tab whose item it doesn't have yet, or a page
// with no title of its own (a project's Tasks, the Overview, Settings), has no card and stays one line.
import { addressParams, reviewOf, taskPageOf } from './address';
import type { ReviewStatus } from './reviews/types';
import { KIND_COLORS } from './theme';
import type { StatusKind } from './vocab';

/** The icons a card's status is drawn with (each one of ui/Icon's) */
export type CardIcon = 'minus' | 'play' | 'eye' | 'pause' | 'circle-check' | 'x' | 'pencil' | 'rotate-ccw';

/** A card's status: its icon, its color (a token, as the dashboard colors that status elsewhere), what it says */
export interface CardStatus {
  icon: CardIcon;
  color: string;
  label: string;
}

/** A tab's card: the title of what it shows, and its status when it is a task or a review */
export interface TabCard {
  title: string;
  status: CardStatus | null;
}

/** What the page has of a project's items, or null for one it hasn't loaded */
export interface CardSources {
  /** Task `ref` of `project` (its key or ID): its name, its status's kind and label */
  task(project: string, ref: string): { name: string; kind: StatusKind | undefined; label: string } | null;
  /** Review `reference` of `project`: its title and status */
  review(project: string, reference: string): { title: string; status: ReviewStatus } | null;
  /** Document `path` of `project`: its title (its first heading, else its file's name) */
  document(project: string, path: string): string | null;
}

/** A task's status icon by its kind; its color is the Kanban's (theme.ts's KIND_COLORS) */
const KIND_ICONS: Record<StatusKind, CardIcon> = {
  todo: 'minus',
  active: 'play',
  review: 'eye',
  blocked: 'pause',
  done: 'circle-check',
  skipped: 'x',
};

/** A task's status as a card shows it: its kind's icon and color, its status's label */
export function taskStatus(kind: StatusKind, label: string): CardStatus {
  return { icon: KIND_ICONS[kind], color: KIND_COLORS[kind].color, label };
}

/** A review's status, in the review list's colors (reviews/ReviewList.svelte) */
export const REVIEW_STATUS: Record<ReviewStatus, CardStatus> = {
  draft: { icon: 'pencil', color: 'var(--text-muted)', label: 'Draft' },
  waiting: { icon: 'eye', color: 'var(--accent)', label: 'Open' },
  live: { icon: 'eye', color: 'var(--accent)', label: 'Live' },
  changes_requested: { icon: 'rotate-ccw', color: 'var(--red)', label: 'Changes asked' },
  approved: { icon: 'circle-check', color: 'var(--green)', label: 'Approved' },
  closed: { icon: 'x', color: 'var(--text-muted)', label: 'Closed' },
};

/** A document's path in `address`, as the tab's title names its file (places.ts `tabTitle`): one open over the page,
 * else the Documents tab's own page; without a link's lines or heading */
function documentOf(params: URLSearchParams): string | null {
  const value = params.get('doc') ?? (params.get('view') === 'documents' ? params.get('docpage') : null);
  const path = value
    ?.split('#')[0]
    .replace(/:L\d+(-L\d+)?$/, '')
    .replace(/^\/+/, '');
  return path || null;
}

/** The card of a tab showing `address`, from `sources`; none for a page with no title of its own, or an item not
 * loaded yet. What it shows is what the tab's title names (`tabTitle`): a task's own page, else a document, else a
 * review */
export function tabCard(address: string, sources: CardSources): TabCard | null {
  const params = addressParams(address);
  const project = params.get('project');
  if (!project) return null;
  const task = taskPageOf(address);
  if (task) {
    const found = sources.task(project, task);
    if (!found) return null;
    return { title: found.name, status: found.kind ? taskStatus(found.kind, found.label) : null };
  }
  const path = documentOf(params);
  if (path) {
    const title = sources.document(project, path);
    return title ? { title, status: null } : null;
  }
  const review = reviewOf(address).review;
  if (review) {
    const found = sources.review(project, review);
    return found ? { title: found.title, status: REVIEW_STATUS[found.status] } : null;
  }
  return null;
}
