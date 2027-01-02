import type { PaneItem } from './pane-items';

/** Where the pane is: one item, and how far its top is from the pane's top (negative when it starts above it) */
export interface PanePlace {
  id: string;
  top: number;
}

/** What the reader reads at the place: its file, a line on one side (0 for the file's head, Infinity past its end) and
 * where it is from the pane's top; it outlives the place's item, so the line is found again when its rows change */
export interface PaneReading {
  path: string;
  side: 'old' | 'new';
  line: number;
  top: number;
}

function readingOf(item: PaneItem, top: number): PaneReading {
  const at = (side: PaneReading['side'], line: number) => ({ path: item.path, side, line, top });
  switch (item.kind) {
    case 'row':
      return item.row.new === null ? at('old', item.row.old ?? 0) : at('new', item.row.new);
    case 'pair':
      return item.new ? at('new', item.new.row.new ?? 0) : at('old', item.old?.row.old ?? 0);
    case 'fold':
      return at('new', item.fold.newFrom);
    case 'block':
      return at('new', item.from);
    case 'gap':
      return at('new', Infinity);
    case 'pending':
    case 'binary':
      return at('new', 1);
    case 'head':
      return at('new', 0);
  }
}

/** How far `item` is from what `reading` reads, in lines of its side; Infinity when it can't stand for it */
function distance(item: PaneItem, reading: PaneReading): number {
  const { side, line } = reading;
  const span = (from: number, count: number) =>
    line < from ? from - line : line >= from + count ? line - (from + count - 1) : 0;
  switch (item.kind) {
    case 'head':
      return line;
    case 'gap':
      return line === Infinity ? 0 : Infinity;
    case 'pending':
    case 'binary':
      return 0;
    case 'fold':
      return span(side === 'old' ? item.fold.oldFrom : item.fold.newFrom, item.fold.count);
    case 'block':
      return side === 'new' ? span(item.from, item.to - item.from + 1) : Infinity;
    case 'row': {
      const n = side === 'old' ? item.row.old : item.row.new;
      return n === null ? Infinity : Math.abs(n - line);
    }
    case 'pair': {
      const n = side === 'old' ? item.old?.row.old : item.new?.row.new;
      return n === undefined || n === null ? Infinity : Math.abs(n - line);
    }
  }
}

/** An item as the pane shows it: where its top is, from the pane's top, and how tall it is */
export interface PlacedItem {
  item: PaneItem;
  top: number;
  height: number;
}

/** The pane's view of its items: every position is worked out from `place`, so an item moves only when the pane is
 * scrolled, shown elsewhere, or an item between it and `place` changes height */
export class PaneViewport {
  private items: PaneItem[] = [];
  private heights: number[] = [];
  private starts: number[] = [0];
  private indexOf = new Map<string, number>();
  private current: PanePlace = { id: '', top: 0 };
  private reading: PaneReading | null = null;

  constructor(
    items: readonly PaneItem[],
    heights: readonly number[],
    private paneHeight: number,
  ) {
    this.setItems(items, heights);
  }

  get place(): PanePlace {
    return { ...this.current };
  }

  get total(): number {
    return this.starts[this.items.length];
  }

  /** What the reader reads now, to be given back to a pane made later ([`PaneViewport.readFrom`]) */
  get readingNow(): PaneReading | null {
    return this.reading ? { ...this.reading } : null;
  }

  /** Read on from `reading`, as another pane left it: the place goes to its line as soon as its file's items are
   * there, and to the nearest of them until then */
  readFrom(reading: PaneReading) {
    this.reading = { ...reading };
    const found = this.nearest(reading);
    if (!found) return;
    this.current = { id: found, top: reading.top };
    this.clamp();
  }

  /** The items, and their heights, in place of those before. The place goes to the item of what the reader reads:
   * its own line while it is there, else the nearest item of the same file (its pending rows, a fold holding the
   * line, the nearest line, its head), and the line is found again when it comes back; only a file gone from the
   * review leaves the place to the item at its index. The place's own item, changing height with its top above the
   * pane, keeps its bottom where it is: it grows upward, so what is read below it stays */
  setItems(items: readonly PaneItem[], heights: readonly number[]) {
    const was = this.indexOf.get(this.current.id);
    const wasHeight = was === undefined ? undefined : this.heights[was];
    const wasId = this.current.id;
    this.items = [...items];
    this.heights = [...heights];
    this.indexOf = new Map(this.items.map((item, i) => [item.id, i]));
    this.restart();
    const found = this.reading ? this.nearest(this.reading) : null;
    if (found && this.reading) this.current = { id: found, top: this.reading.top };
    else if (!this.indexOf.has(this.current.id)) {
      const at = Math.min(was ?? 0, this.items.length - 1);
      this.current = { id: this.items[at]?.id ?? '', top: at >= 0 && was !== undefined ? this.current.top : 0 };
    }
    const now = this.indexOf.get(this.current.id);
    const grown = now !== undefined && wasHeight !== undefined ? this.heights[now] - wasHeight : 0;
    if (this.current.id === wasId && grown && this.current.top < 0) {
      this.current.top -= grown;
      if (this.reading) this.reading = { ...this.reading, top: this.reading.top - grown };
    }
    this.clamp();
    if (!this.reading || (!found && this.items.length > 0)) this.read();
  }

  private nearest(reading: PaneReading): string | null {
    const own = this.indexOf.get(this.current.id);
    const kept = own === undefined || this.items[own].path !== reading.path ? null : this.items[own];
    let [best, far] = kept ? [kept.id, distance(kept, reading)] : [null, Infinity];
    for (const item of this.items) {
      if (item.path !== reading.path) continue;
      const d = distance(item, reading);
      if (d < far) [best, far] = [item.id, d];
    }
    return best;
  }

  private read() {
    const i = this.indexOf.get(this.current.id);
    this.reading = i === undefined ? null : readingOf(this.items[i], this.current.top);
  }

  /** One item's new height: what is above it moves up by the difference when it is above the place, what is below
   * it moves down when it is below; the place's item stays where it is */
  setHeight(id: string, height: number) {
    const i = this.indexOf.get(id);
    if (i === undefined || this.heights[i] === height) return;
    this.heights[i] = height;
    this.restart();
    this.clamp();
  }

  resize(paneHeight: number) {
    this.paneHeight = paneHeight;
    this.clamp();
  }

  /** The reader scrolled by `dy` (down when positive): the place goes to the item now at the pane's top */
  scrollBy(dy: number) {
    this.current = { ...this.current, top: this.current.top - dy };
    this.clamp();
    this.rebase();
    this.read();
  }

  /** The item shown with its top at `top` from the pane's top, and made the place */
  show(id: string, top: number) {
    if (!this.indexOf.has(id)) return;
    this.current = { id, top };
    this.clamp();
    this.read();
  }

  /** The item made the place where it is now, so later changes keep it there */
  hold(id: string) {
    const top = this.topOf(id);
    if (top === null) return;
    this.current = { id, top };
    this.read();
  }

  /** The item after `id` made the place while any of it is in the pane, so what `id` becomes grows upward; else `id`
   * itself, so it grows downward */
  holdAfter(id: string) {
    const i = this.indexOf.get(id);
    if (i === undefined) return;
    const next = this.items[i + 1];
    const top = next ? this.topAt(i + 1) : null;
    this.hold(next && top !== null && top < this.paneHeight ? next.id : id);
  }

  topOf(id: string): number | null {
    const i = this.indexOf.get(id);
    return i === undefined ? null : this.topAt(i);
  }

  /** The item at `y` from the pane's top: the first item above the items, the last below them */
  at(y: number): PlacedItem | null {
    if (!this.items.length) return null;
    const i = this.firstFrom(y);
    return { item: this.items[i], top: this.topAt(i), height: this.heights[i] };
  }

  /** The items any part of which is in the pane, top to bottom */
  visible(): PlacedItem[] {
    const out: PlacedItem[] = [];
    for (let i = this.firstFrom(0); i < this.items.length; i++) {
      const top = this.topAt(i);
      if (top >= this.paneHeight) break;
      out.push({ item: this.items[i], top, height: this.heights[i] });
    }
    return out;
  }

  /** How far down the pane is, for its scroll bar: the height above the pane's top, and the height of everything */
  scrolled(): { above: number; total: number } {
    return { above: -this.topAt(0), total: this.total };
  }

  private restart() {
    this.starts = [0];
    for (const h of this.heights) this.starts.push(this.starts[this.starts.length - 1] + h);
  }

  private placeIndex(): number {
    return this.indexOf.get(this.current.id) ?? 0;
  }

  private topAt(i: number): number {
    return this.current.top + this.starts[i] - this.starts[this.placeIndex()];
  }

  private firstFrom(y: number): number {
    let [low, high] = [0, this.items.length];
    while (low < high) {
      const middle = (low + high) >> 1;
      if (this.topAt(middle) + this.heights[middle] > y) high = middle;
      else low = middle + 1;
    }
    return Math.min(low, Math.max(0, this.items.length - 1));
  }

  private clamp() {
    if (!this.items.length) return;
    const first = this.topAt(0);
    const end = first + this.total;
    if (end < this.paneHeight) this.current.top += this.paneHeight - end;
    if (this.topAt(0) > 0) this.current.top -= this.topAt(0);
  }

  private rebase() {
    if (!this.items.length) return;
    const i = this.firstFrom(0);
    this.current = { id: this.items[i].id, top: this.topAt(i) };
  }
}
