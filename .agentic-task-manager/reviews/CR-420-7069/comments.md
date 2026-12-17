## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-15T16:37:04Z · c1
  so, what were the issues, and what were the fixes?
  - **claude:04883633** · 2026-12-15T16:37:22Z · c2
    I found three issues. The report, `docs/test-reports/ATM-1070/README.md`, has before and after screenshots of each.

    **1. The timeline drew no line (on the web and in the app).**
    - **Cause:** our theme set `--compmd-border-strong` to a bare color. CompMD's spec (§9.4) defines it as a whole border, for example `1px solid gray`. The timeline uses it as `border-left: var(--compmd-border-strong)`, and a bare color makes that declaration invalid, so the browser drew no line. `--compmd-border-subtle` had the same problem.
    - **Fix:** both are now whole borders in `dashboard/src/app.css`. The `-color` tokens stay as colors. The new `tests/checks/compmd-theme.test.ts` checks that every border token is a whole border and every `-color` token is a color.

    **2. Registry components never rendered in the app, in local and remote projects alike.** These are the chart, badge, rating, sticky note, tabs and steps; each showed its fallback text.
    - **Cause:** the app fetched each component pack through atm's proxy, which is on the `compmd://localhost` origin. CompMD's registry refuses a proxy on a different origin than the page's, so every pack failed to load.
    - **Fix (your decision):**
      - In the app, packs are now fetched from npm directly (`fetch: "direct"`, set in `registryOptions` in `dashboard/src/lib/compmd.ts`). The browser dashboard still uses atm serve's proxy.
      - The app's Content-Security-Policy allows `https://registry.npmjs.org/` for fetches only, never as a script source. A Rust test checks that it allows exactly the configured registries.
      - `docs/security-architecture.md` records what npm now sees.

    **3. A document's data files and imports didn't render, for example a chart fed from `./sales.csv`.**
    - **Cause:** CompMD reads a document's data files from a list of files the host gives it. We gave it none, so it reported F026 (file not found) and showed the fallback.
    - **Fix (your decision, this sprint):**
      - `withDocumentFiles` reads the files a document's frontmatter names (data files and imported project documents, then their own) using CompMD's `frontmatterOf`.
      - It reads them through the viewer's own document source: the working copy, or the revision under review.
      - It never reads a URL, a path that leaves the project, a pack's file or an expression, and reads at most 20 files.
      - A new e2e test checks that the chart renders and that a path outside the project is never requested.

    **Checked:**
    - In Docker, on the web and in the app, on a local and a remote project, every component now renders and the console shows no CompMD warnings.
    - One test document's inline chart shows only its title. That's a mistake in the test document (its `rows` is a JSON string), not in atm.
