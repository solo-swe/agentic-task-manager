import { getPref, setPref } from './prefs';

// The document viewer's zoom (ATM-864): the document's text, in steps from 50% to 200%, kept per viewer (the window
// and a document's own page) in the browser's storage. A level that isn't a step (a stored one from elsewhere) moves
// to the next step either way.

/** The levels, in percent */
export const ZOOM_STEPS = [50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200] as const;
export const ZOOM_DEFAULT = 100;
export const ZOOM_MIN = ZOOM_STEPS[0];
export const ZOOM_MAX = ZOOM_STEPS[ZOOM_STEPS.length - 1];

/** Where a viewer shows: its zoom is kept for each */
export type ZoomViewer = 'panel' | 'page';

/** `level` within the limits; anything not a finite number, the default */
export function clampZoom(level: unknown): number {
  if (typeof level !== 'number' || !Number.isFinite(level)) return ZOOM_DEFAULT;
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.round(level)));
}

/** The next step up from `level`, or the largest */
export function zoomIn(level: number): number {
  return ZOOM_STEPS.find((s) => s > level) ?? ZOOM_MAX;
}

/** The next step down from `level`, or the smallest */
export function zoomOut(level: number): number {
  return [...ZOOM_STEPS].reverse().find((s) => s < level) ?? ZOOM_MIN;
}

/** The stored levels (a stored `null` reads as none) */
function stored(): Record<string, number> {
  return getPref('documentZoom', {}) ?? {};
}

/** The zoom a viewer was left at, else the default */
export function storedZoom(viewer: ZoomViewer): number {
  return clampZoom(stored()[viewer]);
}

/** Keeps a viewer's zoom (nothing when storage is refused) */
export function storeZoom(viewer: ZoomViewer, level: number): void {
  setPref('documentZoom', { ...stored(), [viewer]: clampZoom(level) });
}

/** The zoom a key press asks for: ⌘ or Ctrl with + (or =), − (or -) or 0; else null */
export function zoomKey(e: Pick<KeyboardEvent, 'key' | 'metaKey' | 'ctrlKey' | 'altKey'>, level: number) {
  if (!(e.metaKey || e.ctrlKey) || e.altKey) return null;
  if (e.key === '+' || e.key === '=') return zoomIn(level);
  if (e.key === '-' || e.key === '−' || e.key === '_') return zoomOut(level);
  if (e.key === '0') return ZOOM_DEFAULT;
  return null;
}
