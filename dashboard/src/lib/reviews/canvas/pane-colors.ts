/** A stretch of a line drawn in one color: its characters `from` to `to` (exclusive) */
export interface ColorRun {
  from: number;
  to: number;
  color: string;
}

/** Highlighted code, as the pieces of text it is drawn in, each with its color, in order: cut into runs line by line
 * (line 1 first), a run never crossing a line's end, runs of one color side by side joined */
export function runsOfLines(pieces: readonly { text: string; color: string }[]): ColorRun[][] {
  const lines: ColorRun[][] = [[]];
  let at = 0;
  for (const { text, color } of pieces) {
    const parts = text.split('\n');
    parts.forEach((part, i) => {
      if (i > 0) {
        lines.push([]);
        at = 0;
      }
      if (!part) return;
      const line = lines[lines.length - 1];
      const last = line.at(-1);
      if (last && last.color === color && last.to === at) last.to += part.length;
      else line.push({ from: at, to: at + part.length, color });
      at += part.length;
    });
  }
  return lines;
}

/** The color a line's character `offset` is drawn in, or null where its runs say none */
export function colorAt(runs: readonly ColorRun[], offset: number): string | null {
  return runs.find((r) => offset >= r.from && offset < r.to)?.color ?? null;
}
