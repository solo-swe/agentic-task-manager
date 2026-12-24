interface Turn {
  where: () => Element | undefined;
  render: () => Promise<void>;
  canceled?: boolean;
}

const waiting = new Set<Turn>();
let running = false;
let pressed = false;
let listening = false;

function listen() {
  if (listening || typeof window === 'undefined') return;
  listening = true;
  window.addEventListener('mousedown', () => (pressed = true), true);
  window.addEventListener(
    'mouseup',
    () => {
      pressed = false;
      next();
    },
    true,
  );
}

function distance(el: Element | undefined): number {
  if (!el?.isConnected) return Number.POSITIVE_INFINITY;
  const box = el.getBoundingClientRect();
  const height = window.innerHeight || document.documentElement.clientHeight;
  if (box.bottom >= 0 && box.top <= height) return 0;
  return box.top > height ? box.top - height : -box.bottom;
}

function whenIdle(act: () => void) {
  if (typeof requestIdleCallback === 'function') requestIdleCallback(act, { timeout: 150 });
  else setTimeout(act, 0);
}

function next() {
  if (running || pressed || !waiting.size) return;
  let nearest: Turn | null = null;
  let best = Number.POSITIVE_INFINITY;
  for (const turn of waiting) {
    const d = distance(turn.where());
    if (nearest === null || d < best) [nearest, best] = [turn, d];
  }
  const turn = nearest as Turn;
  waiting.delete(turn);
  running = true;
  whenIdle(() => {
    if (turn.canceled) {
      running = false;
      next();
      return;
    }
    if (pressed) {
      running = false;
      waiting.add(turn);
      return;
    }
    turn
      .render()
      .catch(() => {})
      .finally(() => {
        running = false;
        next();
      });
  });
}

/** `render` when its turn comes (`where` says where it is, for which goes first). Cancel it (it isn't needed any more:
 * its text changed, or it is gone) with what this returns; one that started finishes. */
export function takeTurn(where: () => Element | undefined, render: () => Promise<void>): () => void {
  listen();
  const turn: Turn = { where, render };
  waiting.add(turn);
  next();
  return () => {
    turn.canceled = true;
    waiting.delete(turn);
  };
}

/** For tests: the turns waiting, and whether one is running */
export function turnsWaiting(): { waiting: number; running: boolean } {
  return { waiting: waiting.size, running };
}

/** For tests: forget every turn */
export function resetTurns() {
  waiting.clear();
  running = false;
  pressed = false;
}
