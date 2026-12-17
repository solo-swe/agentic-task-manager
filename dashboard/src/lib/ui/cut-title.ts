// A part of a one-line bar cut short with … when there isn't room (the footer, ATM-1093): pointing at it shows its
// whole text, as its title, while it is cut; a part that fits has none.

/** The title a part shows: its whole text while what it holds is wider than its box; none when it fits */
export function cutTitle(box: { scrollWidth: number; clientWidth: number }, text: string): string | null {
  return box.scrollWidth > box.clientWidth && text ? text : null;
}

/** An attachment (`{@attach fullTextWhenCut}`): keeps the element's title its whole text while it is cut, again as
 * its box or its text changes */
export function fullTextWhenCut(element: HTMLElement): () => void {
  const update = () => {
    const title = cutTitle(element, element.textContent?.trim() ?? '');
    if (title) element.title = title;
    else element.removeAttribute('title');
  };
  const resized = new ResizeObserver(update);
  resized.observe(element);
  const changed = new MutationObserver(update);
  changed.observe(element, { characterData: true, childList: true, subtree: true });
  update();
  return () => {
    resized.disconnect();
    changed.disconnect();
  };
}
