import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';
import { svelte, vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import { svelteTesting } from '@testing-library/svelte/vite';
import { changelogModule } from './build/changelog.ts';
import { compmd } from '@compmd/vite';
import { compmdModule } from './build/compmd.ts';
import { corridorModule } from './build/corridor.ts';
import { GENERATED } from './build/generated.ts';
import { helpModule } from './build/help.ts';
import { pluginInfoModule } from './build/plugin-info.ts';
import { CARGO_LOCK, CARGO_TOML, CHANGELOG, WHATS_NEW } from './build/workspace.ts';

const help = fileURLToPath(new URL('../docs/help.md', import.meta.url));

export default defineConfig({
  plugins: [
    // The components without SvelteKit (its options are vite.config.ts's, T-428): the same preprocessing
    svelte({ configFile: false, preprocess: vitePreprocess() }),
    svelteTesting(),
    changelogModule(WHATS_NEW),
    compmdModule(),
    // `virtual:compmd`, as the served runtime has it (compmd.config.json): tests process texts with the same packs
    compmd(),
    corridorModule(CARGO_LOCK),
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
    // reads of the browser and calls in other modules faked (tests/unit/browser.fakes.ts, dom.fakes.ts, a stub of the
    // module); `integration`, through the DOM (a component rendered in jsdom, `*.component.test.ts`; selectors matched
    // on a real page, `*.integration.test.ts`) or CompMD's real processor (`*.integration.test.ts`); `checks`, the
    // repository read to check something about it (`tests/checks/`). Coverage is the unit tests' (`--project unit`)
    projects: [
      {
        extends: true,
        test: {
          name: 'unit',
          environment: 'node',
          include: ['tests/unit/**/*.test.ts'],
          exclude: ['tests/unit/**/*.component.test.ts', 'tests/unit/**/*.integration.test.ts'],
        },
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
      // All the dashboard's code, components too, measured by the unit tests alone (ATM-918): nothing left out
      include: ['src/**/*.{ts,js,svelte}', 'build/**/*.ts'],
      // Where it stands (unit tests only, ATM-918), never lower: raised as unit tests are added
      thresholds: { lines: 39 },
    },
  },
});
