import { getPref, setPref } from './prefs';

// The document viewer's zoom (ATM-864): the page as a whole, as a print layout zooms, its text laid out as at 100%, in
// steps from 50% to 200%, or fitted to the viewer (its width, or the whole page); kept per viewer (the window and a
// document's own page) in the browser's storage. A level that isn't a step (a fitted one, a stored one from elsewhere)
// moves to the next step either way.
//
// The diff viewer's (ATM-978): the same steps, one level for each of its views. In the source view, the code's text
// size; in the rendered view, a Markdown file's page scaled as a whole, as the document viewer's is.

/** The levels, in percent */
export const ZOOM_STEPS = [50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200] as const;
export const ZOOM_DEFAULT = 100;
export const ZOOM_MIN = ZOOM_STEPS[0];
export const ZOOM_MAX = ZOOM_STEPS[ZOOM_STEPS.length - 1];

/** Where a viewer shows: its zoom is kept for each. The document viewer's window and page; the diff viewer's source and
 * rendered views */
export type ZoomViewer = 'panel' | 'page' | 'diff-source' | 'diff-rendered';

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

/** A zoom that follows the viewer's size: the page's width fills the viewer's, or the whole page shows */
export type ZoomFit = 'width' | 'page';

interface Size {
  width: number;
  height: number;
}

/**
 * The level that fits `page` (its size at 100%) in `room` (the viewer's, inside its margins): `width`, its width in the
 * room's; `page`, the whole page, unless that is under the smallest level (a long document), then its width. Within
 * the levels, rounded down so it fits; the default when either has no size yet.
 */
export function fitZoom(fit: ZoomFit, room: Size, page: Size): number {
  if (!(page.width > 0 && room.width > 0)) return ZOOM_DEFAULT;
  const across = (room.width / page.width) * 100;
  const whole = page.height > 0 && room.height > 0 ? Math.min(across, (room.height / page.height) * 100) : across;
  const level = fit === 'page' && whole >= ZOOM_MIN ? whole : across;
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.floor(level)));
}

/** The fit a viewer was left at; none (a level of its own) when there was none, or something else was kept */
export function storedFit(viewer: ZoomViewer): ZoomFit | null {
  const fit = (getPref('documentZoomFit', {}) ?? {})[viewer];
  return fit === 'width' || fit === 'page' ? fit : null;
}

/** Keeps a viewer's fit, or that it has none */
export function storeFit(viewer: ZoomViewer, fit: ZoomFit | null): void {
  const kept = { ...(getPref('documentZoomFit', {}) ?? {}) };
  if (fit) kept[viewer] = fit;
  else delete kept[viewer];
  setPref('documentZoomFit', kept);
}

/** The zoom a key press asks for: ⌘ or Ctrl with + (or =), − (or -) or 0; else null */
export function zoomKey(e: Pick<KeyboardEvent, 'key' | 'metaKey' | 'ctrlKey' | 'altKey'>, level: number) {
  if (!(e.metaKey || e.ctrlKey) || e.altKey) return null;
  if (e.key === '+' || e.key === '=') return zoomIn(level);
  if (e.key === '-' || e.key === '−' || e.key === '_') return zoomOut(level);
  if (e.key === '0') return ZOOM_DEFAULT;
  return null;
}
