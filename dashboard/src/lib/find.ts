// Finding text in what CompMD drew (ATM-794: the find bar of the document viewer and a review's diffs; T-391: a link's
// text fragment): the page's text read once, as a reader sees it, and each match a Range over the text nodes it spans.
// Nothing is changed in the page: the matches are marked with the CSS Custom Highlight API.

/** The elements whose text is apart from the text around them: read with a space between, so their words never run
 * together */
const BLOCKS = /^(P|LI|H[1-6]|TD|TH|PRE|BLOCKQUOTE|DIV|SECTION|ARTICLE|TR|DT|DD|FIGCAPTION|SUMMARY)$/;

/** A root's text as it reads (whitespace collapsed to one space, lower case, a space between blocks) and, for each of
 * its characters, the text node and the offset in it it came from */
export interface TextIndex {
  text: string;
  where: [Text, number][];
}

/** `root`'s text, indexed: across inline elements (a highlighted token, a link) one run; blocks apart */
export function textIndex(root: Node): TextIndex {
  const doc = root.ownerDocument ?? (root as Document);
  const walker = doc.createTreeWalker(root, 4 /* NodeFilter.SHOW_TEXT */);
  let text = '';
  const where: [Text, number][] = [];
  let lastBlock: Element | null = null;
  for (let node = walker.nextNode() as Text | null; node; node = walker.nextNode() as Text | null) {
    let block: Element | null = node.parentElement;
    while (block && block !== root && !BLOCKS.test(block.tagName)) block = block.parentElement;
    if (lastBlock && block !== lastBlock && !text.endsWith(' ')) {
      text += ' ';
      where.push([node, 0]);
    }
    lastBlock = block;
    const value = node.data;
    for (let i = 0; i < value.length; i++) {
      const ch = /\s/.test(value[i]) ? ' ' : value[i].toLowerCase();
      if (ch === ' ' && (text.endsWith(' ') || text === '')) continue;
      text += ch;
      where.push([node, i]);
    }
  }
  return { text, where };
}

/** What a query looks for in an index's text: its whitespace collapsed, trimmed and lower-cased, as the text is */
export function normalized(query: string): string {
  return query.replace(/\s+/g, ' ').trim().toLowerCase();
}

/** Where `query` starts in `text` (both as `normalized` makes them), every match, in order, none overlapping; none for
 * an empty query */
export function matchStarts(text: string, query: string): number[] {
  if (!query) return [];
  const starts: number[] = [];
  for (let i = text.indexOf(query); i >= 0; i = text.indexOf(query, i + query.length)) starts.push(i);
  return starts;
}

/** The Range of the index's characters `from` to `to` (exclusive) */
export function rangeOf(index: TextIndex, from: number, to: number, doc: Document): Range {
  const range = doc.createRange();
  range.setStart(index.where[from][0], index.where[from][1]);
  const [endNode, endOffset] = index.where[to - 1];
  range.setEnd(endNode, endOffset + 1);
  return range;
}

/** Every match of `query` in `root`'s text, as Ranges, in the order they read: case-insensitive, whitespace
 * collapsed, across inline elements; a block's end and the next one's start a space apart */
export function findAll(root: Node, query: string): Range[] {
  const wanted = normalized(query);
  if (!wanted) return [];
  const doc = root.ownerDocument ?? (root as Document);
  const index = textIndex(root);
  return matchStarts(index.text, wanted).map((i) => rangeOf(index, i, i + wanted.length, doc));
}

/** The names the find bar's marks go by (styled in app.css as ::highlight(…)) */
export const FIND_HIGHLIGHT = 'atm-find';
export const FIND_CURRENT = 'atm-find-current';

/** Mark `ranges`, `current` apart (none: no marks at all); where the browser has no Custom Highlight API, nothing */
export function markMatches(ranges: Range[], current: number) {
  if (typeof CSS === 'undefined' || !('highlights' in CSS)) return;
  if (ranges.length === 0) {
    CSS.highlights.delete(FIND_HIGHLIGHT);
    CSS.highlights.delete(FIND_CURRENT);
    return;
  }
  CSS.highlights.set(FIND_HIGHLIGHT, new Highlight(...ranges.filter((_, i) => i !== current)));
  const shown = ranges[current];
  if (shown) CSS.highlights.set(FIND_CURRENT, new Highlight(shown));
  else CSS.highlights.delete(FIND_CURRENT);
}

/** The match after (`step` 1) or before (-1) `current` of `count`, round from the last to the first and back; -1 for
 * none */
export function stepped(current: number, count: number, step: 1 | -1): number {
  if (count === 0) return -1;
  if (current < 0) return step === 1 ? 0 : count - 1;
  return (current + step + count) % count;
}
