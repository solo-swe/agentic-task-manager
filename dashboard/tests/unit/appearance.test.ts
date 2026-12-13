import { describe, expect, it } from 'vitest';
import {
  applyAppearance,
  DEFAULT_DOC_STYLE,
  DOC_SIZES,
  DOC_STYLES,
  isModePref,
  knownDocSize,
  knownDocStyle,
  knownTheme,
  layoutIn,
  resolveMode,
  THEMES,
} from '../../src/lib/appearance';

describe('appearance', () => {
  it('System follows the OS; Light and Dark override it', () => {
    expect(resolveMode('system', true)).toBe('light');
    expect(resolveMode('system', false)).toBe('dark');
    expect(resolveMode('light', false)).toBe('light');
    expect(resolveMode('dark', true)).toBe('dark');
  });

  it('accepts only known mode choices', () => {
    for (const ok of ['system', 'light', 'dark']) expect(isModePref(ok)).toBe(true);
    for (const bad of ['auto', '', null, 1]) expect(isModePref(bad)).toBe(false);
  });

  it('unknown themes fall back to Default', () => {
    expect(knownTheme('default')).toBe('default');
    expect(knownTheme('vaporwave')).toBe('default');
    expect(knownTheme(undefined)).toBe('default');
    expect(THEMES[0]).toMatchObject({ id: 'default', name: 'Default' });
    // Each theme shows a preview in the menu: background, accent, green, red
    for (const t of THEMES) expect(t.swatch).toHaveLength(4);
  });

  it('document styles: GitHub first and the default, then Docs and Magazine, the theme’s page last (T-404, ATM-706)', () => {
    expect(DOC_STYLES.map((s) => s.id)).toEqual(['github', 'docs', 'magazine', 'auto']);
    expect(DEFAULT_DOC_STYLE).toBe('github');
    expect(knownDocStyle('magazine')).toBe('magazine');
    // A reader who chose the theme's page keeps it
    expect(knownDocStyle('auto')).toBe('auto');
    for (const bad of ['terminal', '', null, 3]) expect(knownDocStyle(bad)).toBe('github');
  });

  it('text sizes: Tiny to Huge, growing, Medium as written; an unknown one is Medium (ATM-691)', () => {
    expect(DOC_SIZES.map((s) => s.id)).toEqual(['tiny', 'small', 'medium', 'large', 'huge']);
    const scales = DOC_SIZES.map((s) => s.scale);
    expect([...scales].sort((a, b) => a - b)).toEqual(scales);
    expect(DOC_SIZES.find((s) => s.id === 'medium')?.scale).toBe(1);
    expect(knownDocSize('tiny')).toBe('tiny');
    for (const bad of ['gigantic', '', null, 2]) expect(knownDocSize(bad)).toBe('medium');
  });

  /** A fake root element: the dataset and the style properties applyAppearance writes */
  function fakeRoot() {
    const properties = new Map<string, string>();
    const style = {
      setProperty: (name: string, value: string) => properties.set(name, value),
      removeProperty: (name: string) => properties.delete(name),
    };
    return { root: { dataset: {}, style } as unknown as HTMLElement, properties };
  }

  it('applies theme, mode, text size, layout and board as attributes on the root element', () => {
    const { root } = fakeRoot();
    applyAppearance(root, 'default', 'light');
    expect(root.dataset).toMatchObject({
      theme: 'default',
      mode: 'light',
      docSize: 'medium',
      layout: 'project',
      board: 'cards',
    });
    applyAppearance(root, 'default', 'dark', 'large', 'tab', 'sticky-notes');
    expect(root.dataset).toMatchObject({ mode: 'dark', docSize: 'large', layout: 'tab', board: 'sticky-notes' });
  });

  it('a person’s own colors (ATM-964): the mode’s set on the root, the other mode’s not; none left once cleared', () => {
    const { root, properties } = fakeRoot();
    const overrides = { dark: { bg: '#112233', accent: '#445566' }, light: { bg: '#eeeeee' } };
    applyAppearance(root, 'default', 'dark', 'medium', 'project', 'cards', overrides);
    expect(Object.fromEntries(properties)).toEqual({ '--bg': '#112233', '--accent': '#445566' });
    applyAppearance(root, 'default', 'light', 'medium', 'project', 'cards', overrides);
    expect(Object.fromEntries(properties)).toEqual({ '--bg': '#eeeeee' });
    applyAppearance(root, 'default', 'light');
    expect(properties.size).toBe(0);
  });

  it('the layout (ATM-961): the app’s sidebar in the app, the web app’s page in the browser, no choice', () => {
    expect(layoutIn(true)).toBe('tab');
    expect(layoutIn(false)).toBe('project');
  });
});
