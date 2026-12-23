// `node build/finish-page.ts`, after `vite build` (`pnpm run build`): the single-file dashboard (T-428). SvelteKit's
// static adapter writes the page last, once both of its builds are done, so no Vite hook of ours sees it: this step
// takes the adapter's fallback page (everything inlined, `output.bundleStrategy: 'inline'`), stamps atm's version,
// the favicon and the build ID into it, and writes it into dist/, where the Rust atm embeds it from (T-477).
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { setBuildId } from './build-id.ts';
import { faviconHref, setFavicon } from './favicon.ts';
import { setDashboardVersion } from './inject-version.ts';
import { readVersion } from './workspace.ts';

const at = (path: string) => fileURLToPath(new URL(path, import.meta.url));

/** The static adapter's output folder (not committed): vite.config.ts gives it to the adapter */
export const PAGES = at('../.svelte-kit/static');
/** What the build makes for atm to embed, never committed: the page, and CompMD's runtime under assets/ */
export const DIST = at('../dist');
/** The page: the binary embeds it (crates/atm-api/src/dashboard_page.rs), `atm serve` serves it */
export const TARGET = `${DIST}/tasks-dashboard.html`;
const LOGO = at('../src/assets/atm-logo.svg');

/** The served page from the adapter's: atm's version and the favicon in, then the build ID over all of it. */
export function finishedPage(html: string, version: string, logoSvg: string): string {
  return setBuildId(setFavicon(setDashboardVersion(html, version), faviconHref(logoSvg)));
}

/**
 * `cargo tauri dev`'s page for any address that isn't a file. The CLI's server falls back to `index.html`, so a reload
 * at one of the page's routes (`/projects/<id>/board`) would otherwise get an empty 404, a white window. Only
 * `watch:page` writes it; a build removes it, so the app's bundle (which embeds all of `dist/`) never has it.
 */
export const devFallback = (dist: string) => `${dist}/index.html`;

/** The page copied to the dev server's fallback (`watch:page`, after each build) */
export function writeDevFallback(dist: string) {
  copyFileSync(`${dist}/tasks-dashboard.html`, devFallback(dist));
}

/** The dev server's fallback removed, if a `watch:page` left one */
export function removeDevFallback(dist: string) {
  rmSync(devFallback(dist), { force: true });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const html = readFileSync(`${PAGES}/index.html`, 'utf8');
  mkdirSync(DIST, { recursive: true });
  writeFileSync(TARGET, finishedPage(html, readVersion(), readFileSync(LOGO, 'utf8')));
  removeDevFallback(DIST);
}
