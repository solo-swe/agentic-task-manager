import type { PaneItem } from './pane-items';

/** Where the pane is: one item, and how far its top is from the pane's top (negative when it starts above it) */
export interface PanePlace {
  id: string;
  top: number;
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

  /** The items, and their heights, in place of those before; the place stays on its item while that item is there,
   * else it goes to the item now at its index */
  setItems(items: readonly PaneItem[], heights: readonly number[]) {
    const was = this.indexOf.get(this.current.id);
    this.items = [...items];
    this.heights = [...heights];
    this.indexOf = new Map(this.items.map((item, i) => [item.id, i]));
    this.restart();
    if (!this.indexOf.has(this.current.id)) {
      const at = Math.min(was ?? 0, this.items.length - 1);
      this.current = { id: this.items[at]?.id ?? '', top: at >= 0 && was !== undefined ? this.current.top : 0 };
    }
    this.clamp();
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
  }

  /** The item shown with its top at `top` from the pane's top, and made the place */
  show(id: string, top: number) {
    if (!this.indexOf.has(id)) return;
    this.current = { id, top };
    this.clamp();
  }

  /** The item made the place where it is now, so later changes keep it there */
  hold(id: string) {
    const top = this.topOf(id);
    if (top !== null) this.current = { id, top };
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
