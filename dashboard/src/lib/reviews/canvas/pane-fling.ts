/** How fast a flung pane slows: the share of its speed it keeps each 16 ms */
const KEPT = 0.95;
/** The speed, in px per ms, under which a fling stops */
const STOP = 0.02;

/** A fling's next `dt` ms from speed `v` (px per ms, down when positive): how far it scrolls, and its speed after, or
 * null once it has stopped */
export function flingStep(v: number, dt: number): { dy: number; v: number } | null {
  if (Math.abs(v) < STOP || dt <= 0) return null;
  const after = v * KEPT ** (dt / 16);
  return { dy: ((v + after) / 2) * dt, v: after };
}

/** A touch's speed from its last moves, each a distance (px, down when positive) and when it was (ms): the moves of
 * its last 100 ms, so a finger held still before lifting flings nothing */
export function releaseSpeed(moves: readonly { dy: number; at: number }[], now: number): number {
  const recent = moves.filter((m) => now - m.at <= 100);
  if (recent.length < 2) return 0;
  const span = now - recent[0].at;
  return span > 0 ? recent.slice(1).reduce((sum, m) => sum + m.dy, 0) / span : 0;
}
