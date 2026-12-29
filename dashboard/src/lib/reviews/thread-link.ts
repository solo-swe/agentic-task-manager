export type Box = { top: number; bottom: number; left: number; right: number };

export type LinkEnds = {
  mark: Box;
  thread: Box;
  diffs: Box;
  threads: Box;
  origin: Box;
};

export const THREAD_LINK_INSET = 14;

const within = (y: number, pane: Box) => y >= pane.top && y <= pane.bottom;

/** The connector from a thread's mark in the diffs to its card in the threads panel (CR-597 c1): along the bottom of the
 * mark's line to the diffs' right edge, then a curve into the card's left edge, near its top; in the coordinates of
 * `origin`. None while either end is scrolled out of its pane. */
export function linkPath({ mark, thread, diffs, threads, origin }: LinkEnds): string | null {
  const y1 = mark.bottom;
  const y2 = Math.min(thread.top + THREAD_LINK_INSET, (thread.top + thread.bottom) / 2);
  if (!within(y1, diffs) || !within(y2, threads) || mark.right > diffs.right || thread.left < diffs.right) return null;
  const [x1, edge, x2] = [mark.right, diffs.right, thread.left].map((x) => round(x - origin.left));
  const [from, to] = [y1, y2].map((y) => round(y - origin.top));
  const bend = round((x2 - edge) / 2);
  return `M ${x1} ${from} H ${edge} C ${edge + bend} ${from}, ${x2 - bend} ${to}, ${x2} ${to}`;
}

const round = (n: number) => Math.round(n * 10) / 10;
