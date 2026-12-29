const parked = new Map<string, Map<string, unknown>>();

/** The tab a page in a browser keeps for itself: the browser's tab is the page's own */
export const THE_BROWSER_PAGE = 'browser-page';

/** Keep `value` for tab `tab` under `key`, until it is taken back; none kept without a tab */
export function park(tab: string | undefined, key: string, value: unknown): void {
  if (!tab) return;
  const kept = parked.get(tab) ?? new Map<string, unknown>();
  kept.set(key, value);
  parked.set(tab, kept);
}

/** What tab `tab` kept under `key`, taken back (it is kept no longer); none when nothing was */
export function unpark<T>(tab: string | undefined, key: string): T | undefined {
  const kept = tab ? parked.get(tab) : undefined;
  if (!kept?.has(key)) return undefined;
  const value = kept.get(key) as T;
  kept.delete(key);
  if (kept.size === 0) parked.delete(tab!);
  return value;
}

/** Tab `tab` closed: what it kept goes with it */
export function forgetTab(tab: string): void {
  parked.delete(tab);
}
