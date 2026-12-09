import { describe, expect, it } from 'vitest';
import {
  applyAppearance,
  DEFAULT_DOC_STYLE,
  DEFAULT_LAYOUT,
  DOC_SIZES,
  DOC_STYLES,
  isModePref,
  knownDocSize,
  knownDocStyle,
  knownLayout,
  knownTheme,
  LAYOUTS,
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

  it('applies theme, mode, text size and layout as attributes on the root element', () => {
    // The root element is the function's parameter: a fake one with the dataset it writes
    const root = { dataset: {} } as HTMLElement;
    applyAppearance(root, 'default', 'light');
    expect(root.dataset).toMatchObject({ theme: 'default', mode: 'light', docSize: 'medium', layout: 'project' });
    applyAppearance(root, 'default', 'dark', 'large', 'tab');
    expect(root.dataset).toMatchObject({ mode: 'dark', docSize: 'large', layout: 'tab' });
  });

  it('layouts (ATM-803): Project-focused first and the default, then Tab-focused, each with its line', () => {
    expect(LAYOUTS.map((l) => l.id)).toEqual(['project', 'tab']);
    expect(DEFAULT_LAYOUT).toBe('project');
    for (const layout of LAYOUTS) expect(layout.note).not.toBe('');
    expect(knownLayout('tab')).toBe('tab');
    for (const bad of ['sidebar', '', null, 1]) expect(knownLayout(bad)).toBe('project');
  });

  it('the layout shown: the choice in the app, project-focused on the web whatever was chosen', () => {
    expect(layoutIn('tab', true)).toBe('tab');
    expect(layoutIn('project', true)).toBe('project');
    expect(layoutIn('tab', false)).toBe('project');
    expect(layoutIn('project', false)).toBe('project');
  });
});
