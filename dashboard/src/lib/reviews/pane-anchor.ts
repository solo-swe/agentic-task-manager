import { getContext, setContext } from 'svelte';

type Edges = { top: number; bottom: number };
type Box = { getBoundingClientRect(): Edges };
type Finder = () => Box | null;

/** What to hold: an element, and the one around it to hold in its place while it is not drawn (a line's card) */
export type AnchorTarget = { find: Finder; around?: Finder };

export type Pane = Box & {
  scrollTop: number;
  readonly scrollHeight: number;
  readonly clientHeight: number;
  addEventListener(type: PaneEvent, listener: (event: Event) => void, options?: AddEventListenerOptions): void;
  removeEventListener(type: PaneEvent, listener: (event: Event) => void): void;
};

type PaneEvent = 'scroll' | ReaderInput;
type ReaderInput = (typeof READER_INPUTS)[number];
const READER_INPUTS = ['wheel', 'keydown', 'touchmove', 'pointerdown', 'pointerup', 'pointercancel'] as const;
const READER_SCROLL_MS = 1000;
const PULLED_UP_AFTER_CHANGE_MS = 100;

type HeldPlace = { find: Finder; offset: number };

const topIn = (pane: Box, el: Box) => el.getBoundingClientRect().top - pane.getBoundingClientRect().top;

/** The review pane's one rule for staying put (ATM-1490): one element is the anchor, at its distance from the pane's
 * top, and after any change in the pane, of a size or of what it holds, the pane scrolls it back there, before anything
 * else reads the page or paints it. A scroll it did not make itself (the reader's, a jump's) is never undone: it picks
 * the anchor again with `pick`. A scroll up with nothing of the reader's just before it (a wheel, a key, a touch, a
 * pointer held on the scroll bar), told of at a change in what the pane holds, is the browser pulling the pane up
 * while what it holds is cut short for a moment: the anchor stays. One told of by its scroll event, with no change just
 * before it, is somebody's (the browser's find, a screen reader): the anchor is picked again. */
export class PaneAnchor<P extends Pane = Pane> {
  private places: HeldPlace[] = [];
  private placedAt = 0;
  private readerAt = -Infinity;
  private changedAt = -Infinity;
  private pointerHeld = false;
  private readonly resized: ResizeObserver;
  private readonly changed: MutationObserver;

  constructor(
    private readonly pane: P,
    private readonly pick: (pane: P) => AnchorTarget | null,
    private readonly now: () => number = () => performance.now(),
  ) {
    this.resized = new ResizeObserver(() => this.keep());
    this.changed = new MutationObserver(() => {
      drawingSeen.generation++;
      this.keep();
    });
    pane.addEventListener('scroll', this.scrolled, { passive: true });
    for (const type of READER_INPUTS) pane.addEventListener(type, this.read, { passive: true });
  }

  /** Watch these (the pane's cards) for size changes, and `within` for changes to what it holds, in place of those
   * watched before */
  watch(elements: Iterable<Element>, within: Node) {
    this.resized.disconnect();
    this.changed.disconnect();
    drawingSeen.generation++;
    for (const el of elements) this.resized.observe(el);
    this.changed.observe(within, { childList: true, subtree: true, attributes: true, characterData: true });
  }

  /** What `find` finds is the anchor, where it is now; what `around` finds holds its place while it is not drawn. The
   * reader's scrolling before it is over: a scroll after it with nothing of the reader's is not theirs */
  hold(find: Finder, around?: Finder) {
    this.readerAt = -Infinity;
    this.place(find, around);
  }

  /** The anchor picked again, as after the reader's scroll */
  repick() {
    const target = this.pick(this.pane);
    if (target) this.place(target.find, target.around);
    else this.places = [];
  }

  private place(find: Finder, around?: Finder) {
    this.places = [find, around].flatMap((f) => {
      const el = f?.();
      return f && el ? [{ find: f, offset: topIn(this.pane, el) }] : [];
    });
    this.placedAt = this.pane.scrollTop;
  }

  /** The anchor scrolled back to where it was held; picked again when it is gone or the pane was scrolled since */
  keep() {
    this.changedAt = this.now();
    if (this.scrolledSince()) return this.repick();
    for (const place of this.places) {
      const el = place.find();
      if (!el) continue;
      const to = Math.round(this.pane.scrollTop + topIn(this.pane, el) - place.offset);
      if (to !== Math.round(this.pane.scrollTop)) {
        this.pane.scrollTop = to;
        this.placedAt = this.pane.scrollTop;
      }
      return;
    }
    this.repick();
  }

  destroy() {
    this.resized.disconnect();
    this.changed.disconnect();
    this.pane.removeEventListener('scroll', this.scrolled);
    for (const type of READER_INPUTS) this.pane.removeEventListener(type, this.read);
  }

  private scrolledSince() {
    const readerScrolling = this.pointerHeld || this.now() - this.readerAt < READER_SCROLL_MS;
    const pulledUp = this.scrolledUp() && (this.atEnd() || !readerScrolling);
    return !pulledUp && this.moved();
  }

  private moved() {
    return Math.abs(this.pane.scrollTop - this.placedAt) >= 1;
  }

  private scrolledUp() {
    return this.pane.scrollTop < this.placedAt;
  }

  private atEnd() {
    const { scrollTop, scrollHeight, clientHeight } = this.pane;
    return scrollTop >= scrollHeight - clientHeight - 1;
  }

  private readonly read = (event: Event) => {
    if (event.type === 'pointerdown') {
      if ((event.target as unknown) !== this.pane) return;
      this.pointerHeld = true;
    } else if (event.type === 'pointerup' || event.type === 'pointercancel') {
      if (!this.pointerHeld) return;
      this.pointerHeld = false;
    }
    this.readerAt = this.now();
  };

  private readonly scrolled = () => {
    const unchanged = this.now() - this.changedAt >= PULLED_UP_AFTER_CHANGE_MS;
    const pulledToEnd = this.scrolledUp() && this.atEnd();
    if (this.scrolledSince() || (unchanged && this.moved() && !pulledToEnd)) this.repick();
  };
}

type AttributeHolder = { getAttribute(name: string): string | null };
type Container = {
  querySelectorAll(selector: string): ArrayLike<PaneElement>;
  querySelector(selector: string): PaneElement | null;
};
type PaneElement = Box & AttributeHolder & Container & { readonly parentElement: Container | null };

const LINES = '[data-at], [data-line]';
const COLUMN_LINES = ':scope > [data-at], :scope > [data-line]';
const RUN = '.diff-run';
const CARD = '.review-file-card';
/** What a card holds while its diff or page is being drawn: its lines are not laid out until it is gone. A diff's code
 * waiting for its highlighting is not: its lines are drawn from the plain text, where they stay */
export const DRAWING = '.diff-loading, [data-compmd="loading"]:not(.diff-code *)';

type DrawingNote = { generation: number; drawing: boolean };
const drawingSeen = { generation: 0, byCard: new WeakMap<Container, DrawingNote>() };

function drawing(card: Container | null): boolean {
  if (!card) return true;
  const { generation, byCard } = drawingSeen;
  const note = byCard.get(card);
  if (note?.generation === generation) return note.drawing;
  const now = card.querySelector(DRAWING) !== null;
  byCard.set(card, { generation, drawing: now });
  return now;
}

/** A line, while its card is not being drawn: until then its place is not where it will be drawn */
export function laidOut<E extends Element>(line: E | null): E | null {
  return line && !drawing(line.closest(CARD)) ? line : null;
}

const selectorOf = (line: AttributeHolder) => {
  const at = line.getAttribute('data-at');
  const number = line.getAttribute('data-line');
  return at !== null ? `[data-at="${at}"]` : number !== null ? `[data-line="${number}"]` : null;
};

function halvedToFirstBelow(items: ArrayLike<Box>, top: number): number {
  let [low, high] = [0, items.length];
  while (low < high) {
    const middle = (low + high) >> 1;
    if (items[middle].getBoundingClientRect().bottom > top) high = middle;
    else low = middle + 1;
  }
  return low;
}

function firstColumnLineBelow(within: Container | undefined, top: number): PaneElement | undefined {
  const lines = within?.querySelector(LINES)?.parentElement?.querySelectorAll(COLUMN_LINES);
  return lines ? lines[halvedToFirstBelow(lines, top)] : undefined;
}

function lineInSight(card: Container, top: number): PaneElement | undefined {
  const runs = card.querySelectorAll(RUN);
  if (!runs.length) return firstColumnLineBelow(card, top);
  const at = halvedToFirstBelow(runs, top);
  return firstColumnLineBelow(runs[at], top) ?? firstColumnLineBelow(runs[at + 1], top);
}

/** The review pane's anchor at its top: the first line in sight of the first card in sight (in a diff, of its run in
 * sight and of that run's first column; in a rendered document, of its outermost blocks), found again by its side and
 * number when redrawn, its card around it; the card alone when it has no line drawn there */
export function lineAtTop(
  pane: Pane & Container,
): { find: () => PaneElement | null; around?: () => PaneElement | null } | null {
  const top = pane.getBoundingClientRect().top + 1;
  const cards = pane.querySelectorAll(CARD);
  const card = cards[halvedToFirstBelow(cards, top)];
  if (!card) return null;
  const path = card.getAttribute('data-file');
  const cardOf = () =>
    Array.from(pane.querySelectorAll(CARD)).find((c) => c.getAttribute('data-file') === path) ?? null;
  const line = drawing(card) ? undefined : lineInSight(card, top);
  const selector = line ? selectorOf(line) : null;
  if (!selector) return { find: cardOf };
  const lineOf = () => {
    const now = cardOf();
    return now && !drawing(now) ? now.querySelector(selector) : null;
  };
  return { find: lineOf, around: cardOf };
}

export type AnchorHolder = { current: PaneAnchor<HTMLElement> | null };

const ANCHOR = Symbol('pane-anchor');

/** Give the components under this one the pane's anchor, once the pane is there */
export function providePaneAnchor(): AnchorHolder {
  return setContext(ANCHOR, { current: null });
}

/** The anchor of the pane this component is in, when it is in one */
export function paneAnchor(): AnchorHolder | undefined {
  return getContext<AnchorHolder | undefined>(ANCHOR);
}
