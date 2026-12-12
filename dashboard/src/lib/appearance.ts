// Light/dark mode and theme (FR-2, FR-3): chosen per browser, applied as data-theme / data-mode on <html>, where the
// theme stylesheets (src/themes/*.css) pick them up. index.html applies the stored choice before the first paint
// with the same rules; keep resolveMode() and that script in step.

import { THEMES } from '../themes';

export type Mode = 'light' | 'dark';
export type ModePref = 'system' | Mode;
export const MODE_PREFS: ModePref[] = ['system', 'light', 'dark'];
export const MODE_LABELS: Record<ModePref, string> = { system: 'System', light: 'Light', dark: 'Dark' };

/** A color theme: a palette for every token, light and dark (src/themes/<id>.css) */
export interface ThemeInfo {
  id: string;
  name: string;
  /** A few colors of the theme's dark variant, to preview it */
  swatch: string[];
}

export { THEMES };
export const DEFAULT_THEME = 'default';

/** How the Kanban board is drawn, with any color theme (ATM-964): plain cards, or one of the drawn boards, whose
 * stylesheets key on <html>'s data-board (themes/sticky-notes.css, themes/hand-drawn.css) */
export const BOARD_STYLES = [
  { id: 'cards', name: 'Cards' },
  { id: 'sticky-notes', name: 'Sticky notes' },
  { id: 'hand-drawn', name: 'Hand-drawn' },
] as const;
export type BoardStyle = (typeof BOARD_STYLES)[number]['id'];
export const DEFAULT_BOARD_STYLE: BoardStyle = 'cards';

/** The board style stored, or for one who chose before board styles were apart from themes (ATM-964), the board
 * their theme drew: Sticky notes and Hand-drawn were themes of their own */
export function knownBoardStyle(id: unknown, theme: string): BoardStyle {
  const known = BOARD_STYLES.find((s) => s.id === id)?.id;
  if (known) return known;
  return BOARD_STYLES.find((s) => s.id === theme && s.id !== DEFAULT_BOARD_STYLE)?.id ?? DEFAULT_BOARD_STYLE;
}

/** The theme colors a person can change (ATM-964): each a token every theme sets, shown in Settings ▸ Look. The
 * named colors (green, red, …) are left out: they mean what they are named, and stay the theme's */
export const THEME_COLORS = [
  { token: 'bg', name: 'Background' },
  { token: 'surface', name: 'Panels' },
  { token: 'surface2', name: 'Raised' },
  { token: 'border', name: 'Lines' },
  { token: 'text', name: 'Text' },
  { token: 'text-muted', name: 'Muted text' },
  { token: 'accent', name: 'Accent' },
] as const;
export type ThemeColor = (typeof THEME_COLORS)[number]['token'];

/** A person's own colors over their theme's, for one mode: token to `#rrggbb` */
export type ColorOverrides = Partial<Record<ThemeColor, string>>;
/** Their own colors by mode: each mode's palette is its own, so a color changed in dark mode stays dark mode's */
export type ThemeOverrides = Partial<Record<Mode, ColorOverrides>>;

const HEX = /^#[0-9a-f]{6}$/i;

/** A computed color as `#rrggbb` (a color picker's value): `#rgb`, `#rrggbb` and the rgb and rgba functions as the
 * browser computes them; null for anything else */
export function hexColor(value: string): string | null {
  const v = value.trim().toLowerCase();
  if (HEX.test(v)) return v;
  const short = /^#([0-9a-f])([0-9a-f])([0-9a-f])$/.exec(v);
  if (short) return `#${short[1]}${short[1]}${short[2]}${short[2]}${short[3]}${short[3]}`;
  const rgb = /^rgba?\(\s*(\d+)[\s,]+(\d+)[\s,]+(\d+)/.exec(v);
  if (!rgb) return null;
  return (
    '#' +
    rgb
      .slice(1, 4)
      .map((c) => Math.min(255, Number(c)).toString(16).padStart(2, '0'))
      .join('')
  );
}

/** The overrides stored, keeping only known modes, known tokens and `#rrggbb` colors (a malformed value is none) */
export function knownOverrides(value: unknown): ThemeOverrides {
  if (!value || typeof value !== 'object') return {};
  const out: ThemeOverrides = {};
  for (const mode of ['light', 'dark'] as const) {
    const colors = (value as Record<string, unknown>)[mode];
    if (!colors || typeof colors !== 'object') continue;
    const kept: ColorOverrides = {};
    for (const { token } of THEME_COLORS) {
      const color = (colors as Record<string, unknown>)[token];
      if (typeof color === 'string' && HEX.test(color)) kept[token] = color.toLowerCase();
    }
    if (Object.keys(kept).length) out[mode] = kept;
  }
  return out;
}

export function isModePref(value: unknown): value is ModePref {
  return (MODE_PREFS as unknown[]).includes(value);
}

export function knownTheme(id: unknown): string {
  return THEMES.some((t) => t.id === id) ? (id as string) : DEFAULT_THEME;
}

/** How the document viewer's page looks (T-404). These are host styles, so the dashboard defines them
 * (themes/doc-styles.css), after the ideas of CompMD's editor's own; 'auto' is the theme's page. GitHub first and the
 * default, the theme's own page last (ATM-706, Hakan: GitHub's page is the right size, the theme's isn't paper). A
 * reader's choice is stored only when they make it (prefs.ts), so one who chose keeps theirs, and one who never did
 * gets GitHub */
export const DOC_STYLES = [
  { id: 'github', name: 'GitHub' },
  { id: 'docs', name: 'Docs' },
  { id: 'magazine', name: 'Magazine' },
  { id: 'auto', name: 'Theme (the theme’s page)' },
] as const;
export type DocStyle = (typeof DOC_STYLES)[number]['id'];
export const DEFAULT_DOC_STYLE: DocStyle = 'github';

export function knownDocStyle(id: unknown): DocStyle {
  return DOC_STYLES.find((s) => s.id === id)?.id ?? DEFAULT_DOC_STYLE;
}

/** How large a Markdown document's text is (ATM-691), in the document viewer and a review's rendered sides: a scale of
 * its document style's own size (themes/doc-styles.css reads it from <html>'s data-doc-size) */
export const DOC_SIZES = [
  { id: 'tiny', name: 'Tiny', scale: 0.8 },
  { id: 'small', name: 'Small', scale: 0.9 },
  { id: 'medium', name: 'Medium', scale: 1 },
  { id: 'large', name: 'Large', scale: 1.15 },
  { id: 'huge', name: 'Huge', scale: 1.3 },
] as const;
export type DocSize = (typeof DOC_SIZES)[number]['id'];
export const DEFAULT_DOC_SIZE: DocSize = 'medium';

export function knownDocSize(id: unknown): DocSize {
  return DOC_SIZES.find((s) => s.id === id)?.id ?? DEFAULT_DOC_SIZE;
}

/** How the window is laid out, one per front end (ATM-961, docs/ui-simplification-design.md §3.3: the choice is gone):
 * the app's sidebar, its Projects rows, pinned and open tabs (`tab`), or the web app's page with its project chooser
 * (`project`) */
export type Layout = 'project' | 'tab';
export const DEFAULT_LAYOUT: Layout = 'project';

/** The layout of the app (`app`) or the web app */
export function layoutIn(app: boolean): Layout {
  return app ? 'tab' : 'project';
}

export function resolveMode(pref: ModePref, systemPrefersLight: boolean): Mode {
  return pref === 'system' ? (systemPrefersLight ? 'light' : 'dark') : pref;
}

export function applyAppearance(
  root: HTMLElement,
  theme: string,
  mode: Mode,
  docSize: DocSize = DEFAULT_DOC_SIZE,
  layout: Layout = DEFAULT_LAYOUT,
  board: BoardStyle = DEFAULT_BOARD_STYLE,
  overrides: ThemeOverrides = {},
) {
  root.dataset.theme = theme;
  root.dataset.mode = mode;
  root.dataset.docSize = docSize;
  root.dataset.layout = layout;
  root.dataset.board = board;
  // A person's own colors, the mode's, over the theme's: on <html> itself, so they win over the theme's rules and
  // give way inside a drawn board, which sets its own inks
  const own = overrides[mode] ?? {};
  for (const { token } of THEME_COLORS) {
    const color = own[token];
    if (color) root.style.setProperty(`--${token}`, color);
    else root.style.removeProperty(`--${token}`);
  }
}
