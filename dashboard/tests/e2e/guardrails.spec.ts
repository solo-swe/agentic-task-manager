import { readFileSync } from 'node:fs';
import { TARGET } from '../../build/finish-page';
import { readVersion } from '../../build/workspace';
import { expect, test } from './helpers';

const BUILT = TARGET;
const MAX_BYTES = 1.75 * 1024 * 1024;

test.describe('shipped dashboard file', () => {
  const html = () => readFileSync(BUILT, 'utf8');

  test('is a single self-contained file', () => {
    const h = html();
    expect(h).not.toMatch(/<script[^>]+\bsrc=/i);
    expect(h).not.toMatch(/<link[^>]+rel=["']?(stylesheet|modulepreload)/i);
    const icons = [...h.matchAll(/<link[^>]+rel=["']?[^"'>]*icon[^>]*>/gi)].map(([tag]) => tag);
    expect(icons).toHaveLength(1);
    expect(icons[0]).toMatch(/\shref="data:image\/svg\+xml,/);
    expect(h).not.toMatch(/url\(\s*["']?https?:/i);
    expect(h).not.toMatch(/@import/i);
  });

  test(`stays under ${MAX_BYTES / 1024} KiB (${MAX_BYTES.toLocaleString('en-US')} bytes)`, () => {
    expect(Buffer.byteLength(html())).toBeLessThan(MAX_BYTES);
  });

  test("carries atm's version", () => {
    expect(html()).toContain(`<meta name="atm-dashboard-version" content="${readVersion()}"`);
  });

  test("SvelteKit's app version is atm's, not the build time: the same sources build the same page (T-428)", () => {
    const version = readVersion();
    expect(html()).toMatch(new RegExp(`version: "${version.replace(/\./g, '\\.')}"`));
  });
});
