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

const FIELDS = 'input, textarea, select, [contenteditable]:not([contenteditable="false"])';

const isField = (target: EventTarget | null) => target !== null && (target as Element).matches(FIELDS);

/** Whether something over the page (a panel, a dialog) hides the group: what is at the middle of its part in sight is
 * not of it */
function isCovered(group: HTMLElement): boolean {
  const box = group.getBoundingClientRect();
  const left = Math.max(box.left, 0);
  const right = Math.min(box.right, window.innerWidth);
  const top = Math.max(box.top, 0);
  const bottom = Math.min(box.bottom, window.innerHeight);
  if (right <= left || bottom <= top) return true;
  const atMiddle = document.elementFromPoint?.((left + right) / 2, (top + bottom) / 2);
  return atMiddle != null && !group.contains(atMiddle);
}

const boxesUp = function* (group: HTMLElement, item: HTMLElement) {
  for (let up = item.parentElement; up && up !== group; up = up.parentElement) yield up;
};

/** The card each item stands for: the widest box around it in the group that holds no other item, found by counting
 * the items in each box once */
function cardsOf(group: HTMLElement, items: readonly HTMLElement[]): HTMLElement[] {
  const held = new Map<HTMLElement, number>();
  for (const item of items) for (const up of boxesUp(group, item)) held.set(up, (held.get(up) ?? 0) + 1);
  return items.map((item) => {
    let card = item;
    for (const up of boxesUp(group, item)) {
      if (held.get(up) !== 1) break;
      card = up;
    }
    return card;
  });
}

/** The keys' rule for a group of items (`{@attach rovingFocus('.task-card')}`): the arrows move to the nearest item
 * that way, Home and End to the first and last, each item's card measured and scrolled into view, from the item or from
 * a link beside it in its card; with nothing focused on the page, an arrow focuses the item focused last; Enter and Space open the item as a
 * button does; Tab enters and leaves the group as one stop, back on the item focused last. A key typed in a field
 * moves nothing. With `arriveOn`, the group takes the focus as it comes: the first item matching it, else its first
 * item */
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
    const show = (item: HTMLElement, card: HTMLElement) => {
      item.focus({ preventScroll: true });
      card.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    };
    const showAmong = (item: HTMLElement) => {
      const all = items();
      show(item, cardsOf(group, all)[all.indexOf(item)] ?? item);
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey || isField(event.target)) return;
      const target = event.target as Node;
      const all = items();
      const cards = cardsOf(group, all);
      const from = cards.findIndex((card) => card.contains(target));
      if (from < 0) return;
      const item = all[from];
      const move = focusMoveOf(event.key);
      if (move) {
        event.preventDefault();
        const to = nextItem(
          cards.map((card) => card.getBoundingClientRect()),
          from,
          move,
        );
        if (to !== null && to !== from) show(all[to], cards[to]);
        else if (item !== event.target) show(item, cards[from]);
        return;
      }
      if (item !== event.target) return;
      if ((event.key === 'Enter' || event.key === ' ') && !activatesItself(item, event.key)) {
        event.preventDefault();
        item.click();
      }
    };
    const onPageKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey) return;
      if (event.target !== document.body || !focusMoveOf(event.key) || isCovered(group)) return;
      settle();
      if (!current) return;
      event.preventDefault();
      showAmong(current);
    };
    const changed = new MutationObserver(settle);
    changed.observe(group, { childList: true, subtree: true });
    group.addEventListener('focusin', onFocusIn);
    group.addEventListener('keydown', onKeyDown);
    document.addEventListener('keydown', onPageKeyDown);
    settle();
    if (arriveOn !== undefined) {
      const all = items();
      const arrival = all.find((item) => item.matches(arriveOn)) ?? all[0];
      if (arrival) showAmong(arrival);
    }
    return () => {
      changed.disconnect();
      group.removeEventListener('focusin', onFocusIn);
      group.removeEventListener('keydown', onKeyDown);
      document.removeEventListener('keydown', onPageKeyDown);
    };
  };
}
