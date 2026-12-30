/** An item's box on the page, as its bounding rectangle gives it */
export interface ItemBox {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** Where a key moves the focus in a group of items */
export type FocusMove = 'up' | 'down' | 'left' | 'right' | 'first' | 'last';

const MOVES: Record<string, FocusMove> = {
  ArrowUp: 'up',
  ArrowDown: 'down',
  ArrowLeft: 'left',
  ArrowRight: 'right',
  Home: 'first',
  End: 'last',
};

const ACROSS_WEIGHT = 2;

/** The move a key asks for in a group of items; none for any other key */
export function focusMoveOf(key: string): FocusMove | null {
  return MOVES[key] ?? null;
}

const centerOf = (box: ItemBox) => ({ x: box.left + box.width / 2, y: box.top + box.height / 2 });

/** The item a move goes to from the item `from`: the nearest whose center lies that way, a step across counting twice
 * a step along, so a column, a row, a grid and a list all move as they look; the first or the last; none at an edge */
export function nextItem(boxes: readonly ItemBox[], from: number, move: FocusMove): number | null {
  if (boxes.length === 0) return null;
  if (move === 'first') return 0;
  if (move === 'last') return boxes.length - 1;
  const origin = centerOf(boxes[from]);
  let best: number | null = null;
  let bestScore = Infinity;
  boxes.forEach((box, at) => {
    if (at === from) return;
    const center = centerOf(box);
    const [along, across] =
      move === 'up'
        ? [origin.y - center.y, center.x - origin.x]
        : move === 'down'
          ? [center.y - origin.y, center.x - origin.x]
          : move === 'left'
            ? [origin.x - center.x, center.y - origin.y]
            : [center.x - origin.x, center.y - origin.y];
    if (along <= 0) return;
    const score = along + ACROSS_WEIGHT * Math.abs(across);
    if (score < bestScore) {
      best = at;
      bestScore = score;
    }
  });
  return best;
}

const activatesItself = (item: HTMLElement, key: string) =>
  item.tagName === 'BUTTON' || (item.tagName === 'A' && key === 'Enter');

/** The keys' rule for a group of items (`{@attach rovingFocus('.task-card')}`): the arrows move to the nearest item
 * that way, Home and End to the first and last, each scrolled into view; Enter and Space open the item as a button
 * does; Tab enters and leaves the group as one stop, back on the item focused last. A key typed in a field inside an
 * item moves nothing. With `arriveOn`, the group takes the focus as it comes: the first item matching it, else its
 * first item */
export function rovingFocus(selector: string, arriveOn?: string): (group: HTMLElement) => () => void {
  return (group) => {
    let current: HTMLElement | null = null;
    const items = () => [...group.querySelectorAll<HTMLElement>(selector)];
    const settle = () => {
      const all = items();
      if (!current || !all.includes(current)) current = all[0] ?? null;
      for (const item of all) {
        const stop = item === current ? 0 : -1;
        if (item.tabIndex !== stop) item.tabIndex = stop;
      }
    };
    const onFocusIn = (event: FocusEvent) => {
      const item = items().find((one) => one === event.target);
      if (!item) return;
      current = item;
      settle();
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey) return;
      const all = items();
      const from = all.findIndex((one) => one === event.target);
      if (from < 0) return;
      const move = focusMoveOf(event.key);
      if (move) {
        event.preventDefault();
        const to = nextItem(
          all.map((item) => item.getBoundingClientRect()),
          from,
          move,
        );
        if (to === null || to === from) return;
        all[to].focus({ preventScroll: true });
        all[to].scrollIntoView({ block: 'nearest', inline: 'nearest' });
        return;
      }
      if ((event.key === 'Enter' || event.key === ' ') && !activatesItself(all[from], event.key)) {
        event.preventDefault();
        all[from].click();
      }
    };
    const changed = new MutationObserver(settle);
    changed.observe(group, { childList: true, subtree: true });
    group.addEventListener('focusin', onFocusIn);
    group.addEventListener('keydown', onKeyDown);
    settle();
    if (arriveOn !== undefined) {
      const all = items();
      const arrival = all.find((item) => item.matches(arriveOn)) ?? all[0];
      arrival?.focus({ preventScroll: true });
      arrival?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    }
    return () => {
      changed.disconnect();
      group.removeEventListener('focusin', onFocusIn);
      group.removeEventListener('keydown', onKeyDown);
    };
  };
}
