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
    svelte({ configFile: false, preprocess: vitePreprocess() }),
    svelteTesting(),
    changelogModule(WHATS_NEW),
    compmdModule(),
    compmd(),
    corridorModule(CARGO_LOCK),
    helpModule(help),
    pluginInfoModule(CARGO_TOML, CHANGELOG),
  ],
  resolve: { alias: { $generated: GENERATED } },
  test: {
    setupFiles: ['tests/unit/setup.ts', 'tests/unit/node-browser.ts'],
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
          setupFiles: ['tests/unit/setup.ts', 'tests/unit/node-browser.ts', '@testing-library/svelte/vitest'],
          include: ['tests/unit/**/*.component.test.ts', 'tests/unit/**/*.integration.test.ts'],
        },
      },
      {
        extends: true,
        test: { name: 'checks', environment: 'node', include: ['tests/checks/**/*.test.ts'] },
      },
    ],
    server: { deps: { inline: [/@compmd[+/]sandbox/, /@compmd[+/]textmate/] } },
    coverage: {
      provider: 'v8',
      include: ['src/**/*.{ts,js,svelte}', 'build/**/*.ts'],
      thresholds: { lines: 39 },
    },
  },
});
