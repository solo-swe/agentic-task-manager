## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-16T07:27:00Z · c1
  No, do not set embed: confirm
  - **claude:04883633** · 2026-12-16T07:36:22Z · c3
    Done in e5dbaea: compmd.config.json has no embeds key, so the player and post embeds open as the page draws, as CompMD 1.2.0 has it. The integration test now holds that (the seven embed packs get their own trust in the policy), and docs/security-architecture.md has a CompMD 1.2.0 paragraph saying so. The provider pages still stay out through frame-src, which is ATM-1017.

## (the review) · round 1 · t2
- [ ] **Hakan Serce** · 2026-12-16T07:27:53Z · c2
  Also make sure we can still load packs dynamically from npmjs, do not make them unnecessarily strict again.
  - **claude:04883633** · 2026-12-16T07:36:23Z · c4
    Checked for real: nothing was made stricter (imports any, npm registry, proxy and cap unchanged). docs/test-reports/ATM-1095/registry-pack.md imports @comp-markdown/timeline and @comp-markdown/graphviz, neither bundled. Opened on atm _serve, both were fetched from registry.npmjs.org through the proxy (metadata and tarball 200) and rendered in Chromium and WebKit (03-npm-packs screenshots in the report). The e2e registry tests pass too. One finding: through pnpm run dev the same document shows only fallback text, because the proxy names its tarballs at the atm port behind Vite, which the dev page cannot reach. atm serve and the app are not affected. Say if you want a task for the dev server.
