import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';
import { svelte, vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import { svelteTesting } from '@testing-library/svelte/vite';
import { changelogModule } from './build/changelog.ts';
import { compmd } from '@compmd/vite';
import { compmdModule } from './build/compmd.ts';
import { GENERATED } from './build/generated.ts';
import { helpModule } from './build/help.ts';
import { pluginInfoModule } from './build/plugin-info.ts';
import { CARGO_TOML, CHANGELOG, WHATS_NEW } from './build/workspace.ts';

const help = fileURLToPath(new URL('../docs/help.md', import.meta.url));

/** Unit tests that still need more of the browser than the Node fakes give (tests/unit/browser.fakes.ts: the
 * storages, the location and history): a `document`, `window`, `FileReader`, events. They run in jsdom; each leaves
 * this list once what it reads is given to it (a parameter, a stub of the module, a fake), and runs in Node with the
 * other unit tests (ATM-918) */
const UNIT_WITH_DOM = [
  'api-agents',
  'appearance',
  'changes',
  'compmd-runtime',
  'compmd',
  'context-menus',
  'external-links',
  'find',
  'http',
  'images',
  'inbox',
  'ipc',
  'links',
  'menu-actions',
  'navigation',
  'render-turns',
  'review-changes',
  'scroll',
  'shell',
  'unsent',
].map((name) => `tests/unit/${name}.test.ts`);

export default defineConfig({
  plugins: [
    // The components without SvelteKit (its options are vite.config.ts's, T-428): the same preprocessing
    svelte({ configFile: false, preprocess: vitePreprocess() }),
    svelteTesting(),
    changelogModule(WHATS_NEW),
    compmdModule(),
    // `virtual:compmd`, as the served runtime has it (compmd.config.json): tests process texts with the same packs
    compmd(),
    helpModule(help),
    pluginInfoModule(CARGO_TOML, CHANGELOG),
  ],
  // vite.config.ts's SvelteKit alias, without SvelteKit
  resolve: { alias: { $generated: GENERATED } },
  test: {
    // node-browser.ts: in Node, the browser's storages, location and history, faked (tests/unit/browser.fakes.ts);
    // under jsdom it leaves jsdom's own
    setupFiles: ['tests/unit/setup.ts', 'tests/unit/node-browser.ts'],
    // Three kinds (AGENTS.md, Testing conventions; ATM-918): `unit`, a module alone, in Node with no DOM, what it
    // calls faked; `integration`, through the DOM (a component rendered in jsdom, `*.component.test.ts`) or CompMD's
    // real processor (`*.integration.test.ts`); `checks`, the repository read to check something about it
    // (`tests/checks/`). Coverage is the unit tests' (`--project unit --project unit-dom`). `unit-dom`: the unit tests
    // that still need the browser's globals (UNIT_WITH_DOM), until they don't
    projects: [
      {
        extends: true,
        test: {
          name: 'unit',
          environment: 'node',
          include: ['tests/unit/**/*.test.ts'],
          exclude: ['tests/unit/**/*.component.test.ts', 'tests/unit/**/*.integration.test.ts', ...UNIT_WITH_DOM],
        },
      },
      {
        extends: true,
        test: { name: 'unit-dom', environment: 'jsdom', include: UNIT_WITH_DOM },
      },
      {
        extends: true,
        test: {
          name: 'integration',
          environment: 'jsdom',
          // Each test's components unmounted after it: svelteTesting() adds this to the root's setup files, which a
          // project's own list replaces
          setupFiles: ['tests/unit/setup.ts', 'tests/unit/node-browser.ts', '@testing-library/svelte/vitest'],
          include: ['tests/unit/**/*.component.test.ts', 'tests/unit/**/*.integration.test.ts'],
        },
      },
      {
        extends: true,
        test: { name: 'checks', environment: 'node', include: ['tests/checks/**/*.test.ts'] },
      },
    ],
    // CompMD's sandbox imports its grammar, @compmd/textmate's JSON, with `with { type: "json" }` (CompMD 0.16.0),
    // which Vitest's module runner drops on the way to Node: both go through Vite instead, as in the build
    server: { deps: { inline: [/@compmd[+/]sandbox/, /@compmd[+/]textmate/] } },
    coverage: {
      provider: 'v8',
      include: ['src/lib/**'],
      // The 90% is for the logic; the components (in src/lib/<area>/ since T-430) are covered by their component
      // tests and the e2e suite
      exclude: ['src/lib/**/*.svelte'],
      thresholds: { lines: 90 },
    },
  },
});
