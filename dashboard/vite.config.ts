import { fileURLToPath } from 'node:url';
import { defineConfig, searchForWorkspaceRoot } from 'vite';
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import { changelogModule } from './build/changelog.ts';
import { compmdModule } from './build/compmd.ts';
import { corridorModule } from './build/corridor.ts';
import { devApi } from './build/dev-api.ts';
import { PAGES } from './build/finish-page.ts';
import { GENERATED } from './build/generated.ts';
import { helpModule } from './build/help.ts';
import { pluginInfoModule } from './build/plugin-info.ts';
import { securityHeaders } from './build/security-headers.ts';
import { sizeReport } from './build/size-report.ts';
import { CARGO_LOCK, CARGO_TOML, CHANGELOG, readVersion, WHATS_NEW } from './build/workspace.ts';

const help = fileURLToPath(new URL('../docs/help.md', import.meta.url));
const ownTasks = fileURLToPath(new URL('../.agentic-task-manager', import.meta.url));

export default defineConfig({
  plugins: [
    sveltekit({
      preprocess: vitePreprocess(),
      compilerOptions: { hmr: false },
      adapter: adapter({ pages: PAGES, assets: PAGES, fallback: 'index.html', strict: false }),
      output: { bundleStrategy: 'inline' },
      router: { type: 'pathname' },
      version: { name: readVersion() },
    }),
    changelogModule(WHATS_NEW),
    compmdModule(),
    corridorModule(CARGO_LOCK),
    helpModule(help),
    pluginInfoModule(CARGO_TOML, CHANGELOG),
    devApi(ownTasks),
    securityHeaders(),
    sizeReport(),
  ],
  build: { assetsInlineLimit: (file) => (file.endsWith('.woff2') ? true : undefined) },
  resolve: { alias: { $generated: GENERATED } },
  server: { fs: { allow: [searchForWorkspaceRoot(process.cwd()), GENERATED] } },
});
