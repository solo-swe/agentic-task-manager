const BLOCK_MARK = /^\s{0,3}(?:#{1,6}\s+|>\s?|[-*+]\s+(?:\[[ xX]\]\s+)?|\d+[.)]\s+)/;
const FENCE = /^\s*(```|~~~)/;

function inline(line: string): string {
  return line
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/`([^`]+)`/g, '$1')
    .replace(/(\*\*|__)(\S(?:.*?\S)?)\1/g, '$2')
    .replace(/~~(\S(?:.*?\S)?)~~/g, '$1')
    .replace(/\*(\S(?:.*?\S)?)\*/g, '$1')
    .replace(/(^|\W)_(\S(?:.*?\S)?)_(?=\W|$)/g, '$1$2');
}

/** "## Why\nIt *helps*." → "Why\nIt helps.": a line per line of text, without fences, block marks or inline marks */
export function markdownPlainText(src: string): string {
  return src
    .replace(/\r\n?/g, '\n')
    .split('\n')
    .filter((line) => !FENCE.test(line))
    .map((line) => inline(line.replace(BLOCK_MARK, '')).trim())
    .filter(Boolean)
    .join('\n');
}
