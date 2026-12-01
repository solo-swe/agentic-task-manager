// @vitest-environment node
// build/finish-page.ts (T-428): the static adapter's page becomes the shipped one, with the plugin's version, the
// favicon and the build ID over all of it
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { buildId } from '../../build/build-id';
import { devFallback, finishedPage, removeDevFallback, writeDevFallback } from '../../build/finish-page';

const PAGE = [
  '<!doctype html><html><head>',
  '<meta name="atm-dashboard-version" content="0.0.0" />',
  '<meta name="atm-dashboard-build" content="" />',
  '</head><body><script>start()</script></body></html>',
].join('\n');
const LOGO = '<svg><!-- a comment --><path fill="currentColor" d="M0 0"/></svg>';

describe('finishedPage', () => {
  it('stamps the version and the favicon, then the build ID of the result', () => {
    const page = finishedPage(PAGE, '1.2.3', LOGO);
    expect(page).toContain('<meta name="atm-dashboard-version" content="1.2.3" />');
    expect(page).toMatch(/<link rel="icon" type="image\/svg\+xml" href="data:image\/svg\+xml,[^"]+" \/>\n {2}<\/head>/);
    const id = /<meta name="atm-dashboard-build" content="([0-9a-f]{12})"/.exec(page)?.[1];
    expect(id).toBe(buildId(page));
  });

  it('gives the same page for the same input, and another build ID for another version', () => {
    expect(finishedPage(PAGE, '1.2.3', LOGO)).toBe(finishedPage(PAGE, '1.2.3', LOGO));
    expect(buildId(finishedPage(PAGE, '1.2.4', LOGO))).not.toBe(buildId(finishedPage(PAGE, '1.2.3', LOGO)));
  });

  it('refuses a page without the meta tags it stamps', () => {
    expect(() => finishedPage('<html><head></head></html>', '1.2.3', LOGO)).toThrow(/atm-dashboard-version/);
  });
});

// `cargo tauri dev`'s server answers an address that isn't a file with index.html: watch:page writes the page there,
// and a build removes it, so the app's bundle never embeds it
describe('the dev server fallback', () => {
  const dist = () => {
    const dir = mkdtempSync(join(tmpdir(), 'atm-dist-'));
    writeFileSync(join(dir, 'tasks-dashboard.html'), '<html>the page</html>');
    return dir;
  };

  it('is index.html beside the page, a copy of it, written again over an older one', () => {
    const dir = dist();
    expect(devFallback(dir)).toBe(`${dir}/index.html`);
    writeFileSync(devFallback(dir), 'an older page');
    writeDevFallback(dir);
    expect(readFileSync(devFallback(dir), 'utf8')).toBe('<html>the page</html>');
  });

  it('is removed, and removing none is fine', () => {
    const dir = dist();
    writeDevFallback(dir);
    removeDevFallback(dir);
    expect(existsSync(devFallback(dir))).toBe(false);
    expect(() => removeDevFallback(dir)).not.toThrow();
    expect(existsSync(join(dir, 'tasks-dashboard.html'))).toBe(true);
  });
});
