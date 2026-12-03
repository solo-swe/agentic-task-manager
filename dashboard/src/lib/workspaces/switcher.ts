// The sidebar's workspace switcher (ATM-843, docs/workspaces-sidebar-design.md §4): which marks fit the row, a sideways
// two-finger swipe read from the wheel, the workspace a step away, and each workspace's *waiting on you* count.
import { browserFetch, type Fetch } from '../api/http';
import { projectsFrom } from '../load';
import { needsYou } from '../projects';

/** A mark's width in the row, with its gap */
export const MARK_STEP = 32;

/** How many of `count` workspaces' marks fit a row `width` pixels wide, beside `+` (and `⋯` when some don't fit): at
 * least one, the current one, always shows */
export function fitting(count: number, width: number): number {
  const room = Math.floor(width / MARK_STEP);
  // Every one and +
  if (count + 1 <= room) return count;
  // Then + and ⋯ take two places
  return Math.max(1, Math.min(count, room - 2));
}

/** The marks shown and those in `⋯`: the first that fit, the current one among them (in the last place when it would
 * be in `⋯`), each in the workspaces' order */
export function splitRow<T extends { id: string }>(
  workspaces: readonly T[],
  current: string,
  room: number,
): { shown: T[]; more: T[] } {
  if (room >= workspaces.length) return { shown: [...workspaces], more: [] };
  const first = workspaces.slice(0, room);
  if (room > 0 && !first.some((w) => w.id === current)) {
    const it = workspaces.find((w) => w.id === current);
    if (it) first[room - 1] = it;
  }
  return { shown: first, more: workspaces.filter((w) => !first.includes(w)) };
}

/** The workspace `step` places from `current` in `ids`, none past either end (a swipe doesn't wrap round) */
export function neighbor(ids: readonly string[], current: string, step: 1 | -1): string | null {
  const at = ids.indexOf(current);
  const to = at + step;
  return at < 0 || to < 0 || to >= ids.length ? null : ids[to];
}

/** How far sideways a swipe goes before it switches, in the wheel's pixels */
export const SWIPE_DISTANCE = 80;
/** A pause this long between wheel events ends a swipe: the next one may switch again */
export const SWIPE_PAUSE_MS = 250;

/** A two-finger swipe sideways, from the wheel events it makes (as Arc reads it): mostly sideways, far enough, once per
 * swipe. Its answer: 1 to the next workspace (the fingers to the left, the content following them), -1 to the one
 * before, 0 nothing yet */
export class Swipe {
  #x = 0;
  #last = -Infinity;
  #done = false;

  push(deltaX: number, deltaY: number, at: number): 1 | -1 | 0 {
    if (at - this.#last > SWIPE_PAUSE_MS) {
      this.#x = 0;
      this.#done = false;
    }
    this.#last = at;
    // Scrolling the tabs up and down isn't a swipe
    if (Math.abs(deltaX) <= Math.abs(deltaY)) return 0;
    if (this.#done) return 0;
    this.#x += deltaX;
    if (Math.abs(this.#x) < SWIPE_DISTANCE) return 0;
    this.#done = true;
    return this.#x > 0 ? 1 : -1;
  }
}

/** Workspace `id`'s projects waiting on the user (reviews, questions, work together), all told: its projects' list, as
 * the page reads it for that workspace; none when it can't be read */
export async function waitingIn(id: string, fetchFn: Fetch = browserFetch): Promise<number> {
  const url = id === 'default' ? '/api/projects' : `/api/v2/workspaces/${encodeURIComponent(id)}/projects`;
  try {
    const res = await fetchFn(url, { cache: 'no-store' });
    if (!res.ok) return 0;
    const data = (await res.json()) as { projects?: unknown } | null;
    return projectsFrom(data?.projects).reduce((n, p) => n + needsYou(p), 0);
  } catch {
    return 0;
  }
}

/** What hovering a workspace's mark says: its name, and what waits on the user there */
export function markTitle(name: string, waiting: number | undefined): string {
  if (!waiting) return name;
  return `${name}: ${waiting} waiting on you`;
}
