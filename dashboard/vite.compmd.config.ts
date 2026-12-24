import { readdirSync, rmSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { compmd } from '@compmd/vite';
import { defineConfig, type Plugin } from 'vite';
import { compmdVersion } from './build/compmd.ts';
import { writeCompmdPolicy } from './build/compmd-csp.ts';

const assets = fileURLToPath(new URL('./dist/assets/compmd/', import.meta.url));
const version = compmdVersion();

function freshVersionFolder(): Plugin {
  return {
    name: 'atm-compmd-version-folder',
    apply: 'build',
    configResolved(config) {
      if (!config.build.outDir.startsWith(assets)) return;
      let entries: string[];
      try {
        entries = readdirSync(assets);
      } catch {
        return;
      }
      for (const entry of entries) rmSync(assets + entry, { recursive: true, force: true });
    },
  };
}

export default defineConfig({
  root: fileURLToPath(new URL('.', import.meta.url)),
  publicDir: false,
  base: `/assets/compmd/${version}/`,
  plugins: [
    freshVersionFolder(),
    compmd({ out: `dist/assets/compmd/${version}/compmd`, source: 'compmd://localhost/' }),
    writeCompmdPolicy(assets),
  ],
  build: {
    outDir: assets + version,
    emptyOutDir: false,
    copyPublicDir: false,
    modulePreload: false,
    target: 'es2022',
    assetsInlineLimit: 0,
    reportCompressedSize: false,
    rollupOptions: {
      input: fileURLToPath(new URL('./compmd/entry.ts', import.meta.url)),
      preserveEntrySignatures: 'exports-only',
      output: {
        format: 'es',
        entryFileNames: 'compmd.js',
        chunkFileNames: '[name].js',
        assetFileNames: '[name][extname]',
      },
    },
  },
});
