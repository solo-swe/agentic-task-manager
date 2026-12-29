import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { FAVICON_COLOR } from '../../build/favicon';
import {
  ACCENT,
  appIcon,
  avatar,
  brandLogo,
  CHECK_PATH,
  FRAME_RING,
  MARKS_PATHS,
  iconPages,
  marksLayer,
  squircle,
} from '../../../branding/generate.mjs';

const file = (path: string) => new URL(path, import.meta.url);
const read = (path: string) => readFileSync(file('../../../' + path), 'utf8');

describe('the branding files', () => {
  it('are up to date with the logo source (run `pnpm run branding` after changing it)', () => {
    const logo = read('branding/atm-logo.svg');
    expect(logo).toBe(brandLogo(read('dashboard/src/assets/atm-logo.svg')));
    expect(logo).toContain(`stroke="${FAVICON_COLOR}"`);
    expect(ACCENT).toBe(FAVICON_COLOR);
  });

  it('head the README, with the PNGs next to the SVG', () => {
    expect(read('README.md')).toContain('src="branding/atm-logo.svg"');
    expect(existsSync(file('../../../branding/atm-logo.png'))).toBe(true);
    expect(existsSync(file('../../../branding/social-preview-dark.png'))).toBe(true);
    expect(existsSync(file('../../../branding/social-preview-light.png'))).toBe(true);
    expect(existsSync(file('../../../branding/social-preview.png'))).toBe(false);
    expect(existsSync(file('../../../branding/app-icon.png'))).toBe(true);
    expect(existsSync(file('../../../app/src-tauri/icons/icon.icns'))).toBe(true);
  });
});

describe('the app icon and the avatar (T-504)', () => {
  const points = (path: string) =>
    path
      .replace(/^M|Z$/g, '')
      .split('L')
      .map((p) => p.split(' ').map(Number));

  it('the body is a squircle filling its box, its corners cut further in than a circle’s and less than a square’s', () => {
    const shape = points(squircle(100, 100, 824));
    const xs = shape.map(([x]) => x);
    const ys = shape.map(([, y]) => y);
    expect(Math.min(...xs)).toBeCloseTo(100, 0);
    expect(Math.max(...xs)).toBeCloseTo(924, 0);
    expect(Math.min(...ys)).toBeCloseTo(100, 0);
    expect(Math.max(...ys)).toBeCloseTo(924, 0);
    const diagonal = shape[Math.round(shape.length / 8)];
    const reach = (diagonal[0] - 512) / 412;
    expect(reach).toBeGreaterThan(0.8);
    expect(reach).toBeLessThan(0.95);
  });

  it('the layer: the whole logo in the accent blue, its frame close to the shape’s edge', () => {
    const logo = brandLogo(read('dashboard/src/assets/atm-logo.svg'));
    const layer = marksLayer(logo);
    expect(logo).toContain('<rect x="3" y="4" width="26" height="24" rx="5" />');
    expect(logo).toContain(`d="${MARKS_PATHS}"`);
    expect(logo).toContain(`d="${CHECK_PATH}"`);
    expect(layer).not.toContain('stroke');
    expect(layer).toContain(`<g fill="${ACCENT}">`);
    expect(layer).toContain(FRAME_RING);
    expect(FRAME_RING).toContain('M8 2.75H24A6.25 6.25 0 0 1 30.25 9');
    expect(FRAME_RING).toContain('M8 5.25H24A3.75 3.75 0 0 1 27.75 9');
    expect(layer.match(/<path /g)).toHaveLength(6);
    expect(layer).toContain(
      '<path d="M8.750 10.000L8.750 22.000A1.25 1.25 0 0 0 11.250 22.000L11.250 10.000A1.25 1.25 0 0 0 8.750 10.000Z" />',
    );
    expect(layer).toContain('width="1024" height="1024" viewBox="-0.964 -0.964 33.929 33.929"');
  });

  it('the icon keeps Apple’s grid: a 1024 canvas, the body 824 in its middle, the marks on it', () => {
    const logo = brandLogo(read('dashboard/src/assets/atm-logo.svg'));
    const icon = appIcon(logo);
    expect(icon).toContain('viewBox="0 0 1024 1024"');
    expect(icon).toContain(`d="${squircle(100, 100, 824)}"`);
    expect(icon).toContain(`href="data:image/svg+xml,${encodeURIComponent(marksLayer(logo))}" x="100" y="100"`);
    expect(avatar(logo)).toContain('<rect width="512" height="512" fill="url(#face)" />');
    expect(avatar(logo)).toContain(encodeURIComponent(marksLayer(logo)));
    expect(iconPages(logo).map((p) => [p.file, p.width, p.transparent])).toEqual([
      ['app-icon.png', 1024, true],
      ['atm-logo.png', 512, true],
    ]);
  });
});
