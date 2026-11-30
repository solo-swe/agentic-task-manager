// A colour for each project on the All projects board (ATM-795, inbox IN-13), so a card says whose it is at a glance:
// the palette the sprints and the monograms use (theme tokens, readable in light and dark), each project its own.
import { idHash } from './projects';
import { PHASE_PALETTE } from './theme';

/** How many colours there are to pick from */
export const PROJECT_COLOR_COUNT = PHASE_PALETTE.length;

/** A palette index's colour: a theme token */
export function projectColor(index: number): string {
  return PHASE_PALETTE[((index % PROJECT_COLOR_COUNT) + PROJECT_COLOR_COUNT) % PROJECT_COLOR_COUNT];
}

/** Whether `index` is one of the palette's */
const isIndex = (index: unknown): index is number =>
  Number.isInteger(index) && (index as number) >= 0 && (index as number) < PROJECT_COLOR_COUNT;

/**
 * Each of the projects' colours, as a palette index: the one the user picked; else its own, the colour its monogram
 * has (from its ID), unless a project before it (by ID: the same whatever order they load in) has that one already,
 * when it takes the next one free. A pick is kept as it was picked, even one another project has. Distinct while
 * there are colours to go round; past that, its own again.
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
