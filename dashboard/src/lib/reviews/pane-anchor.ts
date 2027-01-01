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
  addEventListener(type: 'scroll', listener: () => void, options?: AddEventListenerOptions): void;
  removeEventListener(type: 'scroll', listener: () => void): void;
};

type HeldPlace = { find: Finder; offset: number };

const topIn = (pane: Box, el: Box) => el.getBoundingClientRect().top - pane.getBoundingClientRect().top;

/** The review pane's one rule for staying put (ATM-1490): one element is the anchor, at its distance from the pane's
 * top, and after any change in the pane, of a size or of what it holds, the pane scrolls it back there, before anything
 * else reads the page or paints it. A scroll it did not make itself (the reader's, a jump's) is never undone: it picks
 * the anchor again with `pick`. */
export class PaneAnchor<P extends Pane = Pane> {
  private places: HeldPlace[] = [];
  private placedAt = 0;
  private readonly resized: ResizeObserver;
  private readonly changed: MutationObserver;

  constructor(
    private readonly pane: P,
    private readonly pick: (pane: P) => AnchorTarget | null,
  ) {
    this.resized = new ResizeObserver(() => this.keep());
    this.changed = new MutationObserver(() => this.keep());
    pane.addEventListener('scroll', this.scrolled, { passive: true });
  }

  /** Watch these (the pane's cards) for size changes, and `within` for changes to what it holds, in place of those
   * watched before */
  watch(elements: Iterable<Element>, within: Node) {
    this.resized.disconnect();
    this.changed.disconnect();
    for (const el of elements) this.resized.observe(el);
    this.changed.observe(within, { childList: true, subtree: true, attributes: true, characterData: true });
  }

  /** What `find` finds is the anchor, where it is now; what `around` finds holds its place while it is not drawn */
  hold(find: Finder, around?: Finder) {
    this.places = [find, around].flatMap((f) => {
      const el = f?.();
      return f && el ? [{ find: f, offset: topIn(this.pane, el) }] : [];
    });
    this.placedAt = this.pane.scrollTop;
  }

  /** The anchor picked again, as after the reader's scroll */
  repick() {
    const target = this.pick(this.pane);
    if (target) this.hold(target.find, target.around);
    else this.places = [];
  }

  /** The anchor scrolled back to where it was held; picked again when it is gone or the pane was scrolled since */
  keep() {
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
  }

  private scrolledSince() {
    const { scrollTop, scrollHeight, clientHeight } = this.pane;
    const cutShort = scrollTop < this.placedAt && scrollTop >= scrollHeight - clientHeight - 1;
    return !cutShort && Math.abs(scrollTop - this.placedAt) >= 1;
  }

  private readonly scrolled = () => {
    if (this.scrolledSince()) this.repick();
  };
}

type AttributeHolder = { getAttribute(name: string): string | null };
type Container = {
  querySelectorAll(selector: string): ArrayLike<PaneElement>;
  querySelector(selector: string): PaneElement | null;
};
type PaneElement = Box & AttributeHolder & Container & { readonly parentElement: unknown };

const LINES = '[data-at], [data-line]';
const CARD = '.review-file-card';
/** What a card holds while its diff or page is being drawn: its lines are not laid out until it is gone */
export const DRAWING = '.diff-loading, [data-compmd="loading"]';

const drawing = (card: Container | null) => !card || card.querySelector(DRAWING) !== null;

/** A line, while its card is not being drawn: until then its place is not where it will be drawn */
export function laidOut<E extends Element>(line: E | null): E | null {
  return line && !drawing(line.closest(CARD)) ? line : null;
}

const selectorOf = (line: AttributeHolder) => {
  const at = line.getAttribute('data-at');
  const number = line.getAttribute('data-line');
  return at !== null ? `[data-at="${at}"]` : number !== null ? `[data-line="${number}"]` : null;
};

function halvedToFirstBelow<T extends Box>(items: ArrayLike<T>, top: number): T | undefined {
  let [low, high] = [0, items.length];
  while (low < high) {
    const middle = (low + high) >> 1;
    if (items[middle].getBoundingClientRect().bottom > top) high = middle;
    else low = middle + 1;
  }
  return items[low];
}

function linesOfFirstColumn(card: Container): PaneElement[] {
  const lines = Array.from(card.querySelectorAll(LINES));
  const column = lines[0]?.parentElement;
  return lines.filter((line) => line.parentElement === column);
}

/** The review pane's anchor at its top: the first line in sight of the first card in sight (a diff's line, a rendered
 * document's), found again by its side and number when redrawn, its card around it; the card alone when it has no line
 * drawn there */
export function lineAtTop(
  pane: Pane & Container,
): { find: () => PaneElement | null; around?: () => PaneElement | null } | null {
  const top = pane.getBoundingClientRect().top + 1;
  const card = halvedToFirstBelow(pane.querySelectorAll(CARD), top);
  if (!card) return null;
  const path = card.getAttribute('data-file');
  const cardOf = () =>
    Array.from(pane.querySelectorAll(CARD)).find((c) => c.getAttribute('data-file') === path) ?? null;
  const line = drawing(card) ? undefined : halvedToFirstBelow(linesOfFirstColumn(card), top);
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
