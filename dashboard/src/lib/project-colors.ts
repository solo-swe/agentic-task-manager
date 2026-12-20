// A color for each project on the All projects board (ATM-795, inbox IN-13), so a card says whose it is at a glance,
// each project its own. The projects have a palette of their own (ATM-1075): each theme and mode sets
// --project-1 … --project-8, every two at least 15 apart and each readable as a label
// (tests/checks/project-palette.test.ts), apart from the status colors, whose few hues sat too close for eight.
import { idHash } from './projects';

/** The projects' palette, in the workspace colors' order (WORKSPACE_COLORS below): theme tokens */
export const PROJECT_PALETTE = Array.from({ length: 8 }, (_, i) => `var(--project-${i + 1})`);

/** How many colors there are to pick from */
export const PROJECT_COLOR_COUNT = PROJECT_PALETTE.length;

/** A palette index's color: a theme token */
export function projectColor(index: number): string {
  return PROJECT_PALETTE[((index % PROJECT_COLOR_COUNT) + PROJECT_COLOR_COUNT) % PROJECT_COLOR_COUNT];
}

/** A project's own color, the one its monogram has when none is picked: from its ID */
export function ownProjectColor(id: string): string {
  return projectColor(idHash(id));
}

/** The workspaces' colors by name, in the palette's order (atm-db's `WORKSPACE_COLORS`, ATM-839) */
export const WORKSPACE_COLORS = ['green', 'blue', 'purple', 'orange', 'pink', 'cyan', 'yellow', 'red'] as const;

/** A workspace's color, a theme token, by its name; none for a name that isn't one (it shows neutral) */
export function workspaceColor(name: string | undefined): string | null {
  const at = WORKSPACE_COLORS.indexOf(name as (typeof WORKSPACE_COLORS)[number]);
  return at < 0 ? null : projectColor(at);
}

/** Whether `index` is one of the palette's */
const isIndex = (index: unknown): index is number =>
  Number.isInteger(index) && (index as number) >= 0 && (index as number) < PROJECT_COLOR_COUNT;

/**
 * Each of the projects' colors, as a palette index: the one the user picked; else its own, the color its monogram
 * has (from its ID), unless a project before it (by ID: the same whatever order they load in) has that one already,
 * when it takes the next one free. A pick is kept as it was picked, even one another project has. Distinct while
 * there are colors to go round; past that, its own again.
 */
export function projectColors(ids: readonly string[], picked: Readonly<Record<string, number>>): Map<string, number> {
  const colors = new Map<string, number>();
  const used = new Set<number>();
  const sorted = [...new Set(ids)].sort();
  for (const id of sorted) {
    const pick = picked[id];
    if (isIndex(pick)) {
      colors.set(id, pick);
      used.add(pick);
    }
  }
  for (const id of sorted) {
    if (colors.has(id)) continue;
    const own = idHash(id) % PROJECT_COLOR_COUNT;
    const free = Array.from({ length: PROJECT_COLOR_COUNT }, (_, i) => (own + i) % PROJECT_COLOR_COUNT).find(
      (i) => !used.has(i),
    );
    const color = free ?? own;
    colors.set(id, color);
    used.add(color);
  }
  return colors;
}
