+++
id = "01a2452b-931b-7686-aca7-2c8b78a465a7"
number = 277
title = "Documents import any pack: from the registry through atm’s proxy when atm doesn’t bundle it"
status = "approved"
tasks = ["ATM-897"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-05T07:46:53Z
updated = 2026-12-05T07:47:22Z
+++

A project's document now renders whatever packs it imports. A pack atm bundles comes from the bundle, as before. Any other comes from the npm registry, through atm's proxy, as CompMD designs it. This is ADR-010's decision, made with what CompMD 0.16.0 ships rather than code of atm's own.

**Configuration** (`dashboard/compmd.config.json`)
- CompMD's defaults instead of atm's limits: `imports: "listed"` is gone (`any` is the default), and `registries: {"*": "https://registry.npmjs.org/"}` is added. `fetch` stays at its default, `"host"`.
- The bundled packs are unchanged: ambient and strict. A registry pack is strict as well.

**The proxy** (`atm serve`)
- `/assets/compmd/<version>/compmd/registry/`, answered by `compmd-host`'s `registry::Proxy`, built from the bundle's manifest exactly as CompMD's Tauri plugin builds it.
- It runs on a blocking thread, accepts GET and HEAD only, and gets the assets' headers policy.
- It needs `compmd-host`'s `client` feature. That adds no new crate: the app's plugin already turns it on, and `ureq` is already in the lockfile.
- In the app, CompMD's plugin already serves `registry/` on its own scheme. atm only adds that folder to the app's `connect-src`, never to `script-src`.

**The page** (`compmd.ts`, `CompMd.svelte`, `compmd/entry.ts`)
- `withRegistryPacks` runs `@compmd/registry`'s `resolvePacks` before a text is processed, with one cache per page, following @compmd/vite's README.
- The page's single shared sandbox gets each fetched pack's checked module, and the bundle's otherwise.
- `loadCompmd` writes `globalThis.__COMPMD__` (the bundle's origin) under atm serve, as the plugin does in the app, so the runtime finds the proxy.
- `@compmd/registry` is now a direct dependency, at the same 0.16.0 that `@compmd/vite` already pulled in.
- The runtime now carries `compmd_host_wasm_bg.wasm`. atm serve embeds it, and the app's `atm:` scheme now does too.

**Tests**
- atm-api: the route against CompMD's `LocalRegistry`. Metadata comes back with its tarballs on the proxy, and the registry's own URLs are never passed on. A tarball passes through. A missing pack or version is a 404, an unreachable registry a 502, no registries a 404, and a write is refused without reaching the registry.
- Unit tests: `withRegistryPacks` (resolved, without registries, failing), and the sandbox finding a fetched module.
- e2e: a document importing an `@e2e/note` pack atm doesn't bundle renders through the proxy (played by the test, with a real tarball and its integrity). A missing pack or a registry that can't be reached shows the fallback text.
- The app's CSP and embedded-files tests, and the headers table, which now names Mermaid's version instead of 0.1.2.

**Docs:** the security doc (I11, and a new entry: atm's first outbound requests and the new entry point), the viewer design's §5, and the ADR-010 reference.

**Please check:**
- the proxy route and its tests;
- the app's `connect-src` addition;
- that ADR-010's on/off switch and its disk cache are left for later, as the security entry says;
- registry packs in the app. I couldn't run the app; in the browser, everything is covered by e2e.
