import { readFileSync } from 'node:fs';
import path from 'node:path';

const src = path.resolve(import.meta.dirname, '../../src');
export type Tokens = Record<string, string>;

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
  const page = mode === 'light' ? { ...palette(theme, 'dark'), ...palette(theme, 'light') } : palette(theme, 'dark');
  const t: Tokens = { ...page, ...inside(false), ...(mode === 'light' ? inside(true) : {}) };
  const resolve = (value: string): string => {
    const ref = /^var\(--([\w-]+)\)$/.exec(value);
    return ref ? resolve(t[ref[1]]) : value;
  };
  return Object.fromEntries(Object.entries(t).map(([name, value]) => [name, resolve(value)]));
}

type Paint = { hex: string; alpha: number };

function topLevel(args: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let start = 0;
  [...args].forEach((ch, i) => {
    if (ch === '(') depth++;
    else if (ch === ')') depth--;
    else if (ch === ',' && depth === 0) {
      parts.push(args.slice(start, i).trim());
      start = i + 1;
    }
  });
  parts.push(args.slice(start).trim());
  return parts;
}

function paint(value: string, t: Tokens): Paint {
  const ref = /^var\(--([\w-]+)\)$/.exec(value);
  if (ref) return paint(t[ref[1]], t);
  const mix = /^color-mix\(in srgb,(.*)\)$/s.exec(value);
  if (!mix) return { hex: value, alpha: 1 };
  const [first, second] = topLevel(mix[1]);
  const part = (text: string) => {
    const m = /^(.*?)(?:\s+([\d.]+)%)?$/s.exec(text)!;
    return { color: m[1].trim(), pct: m[2] === undefined ? undefined : Number(m[2]) / 100 };
  };
  const [a, b] = [part(first), part(second)];
  const pa = a.pct ?? 1 - (b.pct ?? 0.5);
  if (b.color === 'transparent') return { ...paint(a.color, t), alpha: pa };
  return { hex: tint(paint(a.color, t).hex, paint(b.color, t).hex, pa), alpha: 1 };
}

/** The app sidebar's colors (ATM-1383) for a theme in one mode, as tokens.css derives them from the base colors
 * (or the theme sets them), translucent ones painted over the sidebar: its background, a hovered row, the current row */
export function sidebar(theme: string, mode: 'light' | 'dark', base?: Tokens) {
  const page =
    base ?? (mode === 'light' ? { ...palette(theme, 'dark'), ...palette(theme, 'light') } : palette(theme, 'dark'));
  const derived = (sel: string) =>
    Object.fromEntries(
      Object.entries(tokens('tokens.css', (s) => s === sel)).filter(([name]) => name.startsWith('sidebar-')),
    );
  const ownSidebar =
    theme === 'default' ? {} : Object.fromEntries(Object.entries(page).filter(([name]) => name.startsWith('sidebar-')));
  const t: Tokens = {
    ...page,
    ...derived(':root'),
    ...(mode === 'light' ? derived(":root[data-mode='light']") : {}),
    ...ownSidebar,
  };
  const background = paint(t['sidebar-bg'], t).hex;
  const over = (name: string) => {
    const p = paint(t[name], t);
    return p.alpha === 1 ? p.hex : tint(p.hex, background, p.alpha);
  };
  return { background, hovered: over('sidebar-row-hover'), current: over('sidebar-row-current') };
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
