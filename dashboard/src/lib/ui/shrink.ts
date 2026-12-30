/** A box on the screen, as getBoundingClientRect gives it */
export interface ScreenBox {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** The CSS transform that lays box `from` over box `to`, centers on centers, scaled down to its size (ATM-1456) */
export function shrinkTransform(from: ScreenBox, to: ScreenBox): string {
  const dx = to.left + to.width / 2 - (from.left + from.width / 2);
  const dy = to.top + to.height / 2 - (from.top + from.height / 2);
  const sx = from.width > 0 ? to.width / from.width : 1;
  const sy = from.height > 0 ? to.height / from.height : 1;
  return `translate(${dx}px, ${dy}px) scale(${sx}, ${sy})`;
}
