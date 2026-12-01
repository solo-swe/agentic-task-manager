// Light/dark mode and theme (FR-2, FR-3): chosen per browser, applied as data-theme / data-mode on <html>, where the
// theme stylesheets (src/themes/*.css) pick them up. index.html applies the stored choice before the first paint
// with the same rules; keep resolveMode() and that script in step.

import { THEMES } from '../themes';

export type Mode = 'light' | 'dark';
export type ModePref = 'system' | Mode;
export const MODE_PREFS: ModePref[] = ['system', 'light', 'dark'];
export const MODE_LABELS: Record<ModePref, string> = { system: 'System', light: 'Light', dark: 'Dark' };

export interface ThemeInfo {
  id: string;
  name: string;
  /** A few colours of the theme's dark variant, to preview it in the menu */
  swatch: string[];
  /** Themes that change more than colours (the board, the cards) are listed apart, after a separator */
  group?: 'board';
}

export { THEMES };
export const DEFAULT_THEME = 'default';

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

/** How the app lays out its window (ATM-803, docs/tab-focused-layout-design.md §3): project-focused, the webapp's page
 * with its tabs in the title bar, or tab-focused, the tabs in a sidebar the window's height. The webapp has no choice:
 * it is project-focused */
export const LAYOUTS = [
  {
    id: 'project',
    name: 'Project-focused',
    note: 'Tabs in the title bar, each with its project and items, as on the web',
  },
  {
    id: 'tab',
    name: 'Tab-focused',
    note: 'Tabs in a sidebar, pinned and open; tasks and documents open as pages',
  },
] as const;
export type Layout = (typeof LAYOUTS)[number]['id'];
export const DEFAULT_LAYOUT: Layout = 'project';

export function knownLayout(id: unknown): Layout {
  return LAYOUTS.find((l) => l.id === id)?.id ?? DEFAULT_LAYOUT;
}

/** The layout shown: the chosen one in the app, project-focused on the web */
export function layoutIn(chosen: Layout, app: boolean): Layout {
  return app ? chosen : DEFAULT_LAYOUT;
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
) {
  root.dataset.theme = theme;
  root.dataset.mode = mode;
  root.dataset.docSize = docSize;
  root.dataset.layout = layout;
}
