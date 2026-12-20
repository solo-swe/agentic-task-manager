// The themes' tokens, read straight from their stylesheets, and the color arithmetic the theme checks use
// (theme-contrast.test.ts, project-palette.test.ts).
import { readFileSync } from 'node:fs';
import path from 'node:path';

const src = path.resolve(import.meta.dirname, '../../src');
export type Tokens = Record<string, string>;

/** Custom properties of every rule in a stylesheet whose selector matches `selector`. */
function tokens(file: string, selector: (sel: string) => boolean): Tokens {
  const css = readFileSync(path.join(src, file), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
  const out: Tokens = {};
  for (const [, sel, body] of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (!selector(sel.trim())) continue;
    for (const [, name, value] of body.matchAll(/--([\w-]+)\s*:\s*([^;]+);/g)) out[name] = value.trim();
  }
  return out;
}

/** The page's tokens of a theme in one mode */
export function palette(theme: string, mode: 'light' | 'dark'): Tokens {
  if (theme === 'default') {
    const dark = tokens('tokens.css', (s) => s === ':root');
    return mode === 'dark'
      ? dark
      : { ...dark, ...tokens('themes/default.css', (s) => s.includes("[data-mode='light']")) };
  }
  // The page's tokens: the :root rules only. A theme may set tokens inside an element too (the sticky-notes and
  // hand-drawn themes' board and cards, a `.class` in the selector); `scoped` reads those.
  return tokens(
    `themes/${theme}.css`,
    (s) => s.includes(`'${theme}'`) && !s.includes('.') && s.includes("[data-mode='light']") === (mode === 'light'),
  );
}

/** The tokens a theme sets inside `element` (e.g. `.kanban-board`), over the page's, for one mode. */
export function scoped(theme: string, mode: 'light' | 'dark', element: string): Tokens {
  const inside = (light: boolean) =>
    tokens(
      `themes/${theme}.css`,
      (s) => s.includes(`'${theme}'`) && s.endsWith(element) && s.includes("[data-mode='light']") === light,
    );
  // A light rule adds to the dark one, as in the browser; a token may name another (var(--note-ink))
  const page = mode === 'light' ? { ...palette(theme, 'dark'), ...palette(theme, 'light') } : palette(theme, 'dark');
  const t: Tokens = { ...page, ...inside(false), ...(mode === 'light' ? inside(true) : {}) };
  const resolve = (value: string): string => {
    const ref = /^var\(--([\w-]+)\)$/.exec(value);
    return ref ? resolve(t[ref[1]]) : value;
  };
  return Object.fromEntries(Object.entries(t).map(([name, value]) => [name, resolve(value)]));
}

/** A #rgb or #rrggbb color's channels, 0 to 1 */
export const rgb = (hex: string) => {
  const h = hex.replace('#', '');
  if (/^[0-9a-f]{3}$/i.test(h)) return [...h].map((c) => parseInt(c + c, 16) / 255);
  if (!/^[0-9a-f]{6}$/i.test(h)) throw new Error(`not a #rgb or #rrggbb color: ${hex}`);
  return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
};
const linear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const luminance = (hex: string) => {
  const [r, g, b] = rgb(hex).map(linear);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
/** WCAG contrast ratio */
export const contrast = (a: string, b: string) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};
/** `color-mix(in srgb, fg pct%, transparent)` painted over `bg`. */
export const tint = (fg: string, bg: string, pct: number) => {
  const [f, b] = [rgb(fg), rgb(bg)];
  return (
    '#' +
    f
      .map((c, i) =>
        Math.round((c * pct + b[i] * (1 - pct)) * 255)
          .toString(16)
          .padStart(2, '0'),
      )
      .join('')
  );
};

/** OKLab of a color */
const oklab = (hex: string) => {
  const [r, g, b] = rgb(hex).map(linear);
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
};
/** How far apart two colors look: their OKLab distance, ×100 (the dataviz validator's ΔE) */
export const distance = (a: string, b: string) => {
  const [p, q] = [oklab(a), oklab(b)];
  return Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]) * 100;
};
