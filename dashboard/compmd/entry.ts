// The CompMD runtime the details panel loads from atm serve's asset folder (docs/compmd-rendering-design.md §2, §3c),
// built by vite.compmd.config.ts into dist/assets/compmd/<version>/: one module, with the processor's WebAssembly
// beside it, and @compmd/vite's `request` (the packs compmd.config.json lists, ambient, with their policy), `sandbox`
// (where its frames and the packs' built modules are, with their hashes) and `registry` (the registries a document's
// other packs come from, through the host's proxy), with @compmd/registry's `resolvePacks`. Only what
// src/lib/compmd.ts uses (CompmdModule there): `frontmatterOf` names the files a document reads (ATM-1070), `sources`
// the remote data it reads, which the page fetches (ATM-1101).
export { frontmatterOf, init, OpenDocument, sources } from '@compmd/processor';
export { createSandbox } from '@compmd/sandbox';
export { defaultCache, resolvePacks } from '@compmd/registry';
export { registry, request, sandbox } from 'virtual:compmd';
