+++
id = "01a24493-64d5-7067-8617-1b4886118ef4"
number = 275
title = "CompMD 0.16.0: the basics (tabs) on, the packs at their newest"
status = "approved"
tasks = ["ATM-896"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-05T05:00:40Z
updated = 2026-12-05T06:47:43Z
+++

CompMD from 0.14.0 to its newest, 0.16.0, read from the published packages and crates.

**The pins**
- The four `@compmd/*` packages at 0.16.0 (`@compmd/host` and `@compmd/registry` follow), and `tauri-plugin-compmd` and `compmd-host` at `=0.16.0` (`compmd-pack` follows).
- The bundled packs at their newest: Mermaid and wireframe 0.4.0, card and columns 0.3.0.
- One package added: `@compmd/textmate` 0.4.0, the sandbox's own grammar for highlighting Markdown and CompMD. It has no dependencies.
- `minimumReleaseAgeExclude` now names `@compmd/*` and `@comp-markdown/*` whole, rather than a list of versions, so CompMD is always taken at its newest release.

**What changed for atm**
- **Tabs work now.** CompMD's basics (`foldable`, `steps`, `tabs`, `tab`) are on by default since 0.15.0, so every document gets them without importing anything. A new unit test renders tabs through the real processor.
- **License:** CompMD is under Apache 2.0 from 0.15.0. The About dialog shows it, and its test was updated. `cargo deny` passes.
- **Nothing atm calls changed.** No API that 0.15.0 or 0.16.0 broke (`highlightWith`, `Shikis`, `splitYaml`, `MountContext`, `HintSubject`) is used in atm.
- **The crates' code is unchanged.** `compmd-host` and `tauri-plugin-compmd` differ from 0.14.0 only in version and license.
- **Vitest:** the sandbox imports its grammar as JSON with an import attribute, which Vitest's module runner drops. `vitest.config.ts` now sends `@compmd/sandbox` and `@compmd/textmate` through Vite, as the build does.
- **The guide for agents** (`docs/agent/compmd-llms.txt`) is unchanged since v0.10.0. Only its header now names v0.16.0 (commit `c347c3e95a74`).
- **Security:** a CompMD 0.16.0 entry in `docs/security-architecture.md`.
- **Size:** the processor's WebAssembly grows from about 3.9 MB to 4.3 MB, mostly the time-zone database (0.15.0). It loads separately, and the single page is the same size.

The policy is unchanged here (`imports: "listed"`, packs strict). ATM-897 opens it up.

**Checks:** svelte-check, ESLint and Prettier; 2,788 unit tests; 777 functional e2e tests; `cargo build`, `clippy` and `deny`. The screenshots are regenerated in the release task.

**Please check:** the `minimumReleaseAgeExclude` wildcards, and the Vitest inline setting.
