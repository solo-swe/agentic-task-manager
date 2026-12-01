+++
id = "01a230e1-1e5a-74c4-a979-fa558fae74ca"
number = 223
title = "American English everywhere in atm"
status = "approved"
tasks = ["ATM-824"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T09:13:09Z
updated = 2026-12-01T15:24:18Z
+++

American English across atm: about 700 British spellings in 175 files became American ones (color, behavior, license, center, gray, canceled, labeled, utilization, harbor, judgment, recognized, …). It covers the UI, atm's output, `docs/agent/`, the docs (release notes and ADRs included), code, identifiers and tests.

**How:** a word-list script, run once, as you agreed. It changes whole words and words inside identifiers (`hasColour`, `labelled()`), keeping their case. It skips the review records, the task files, the frozen pre-port dashboard (`tests/legacy/`), lockfiles and binaries. Before applying, it listed every hit inside a string, an attribute, a key or a flag, and I read each one.

**Stored or matched names (the task's list):**
- **None stored changes.** No localStorage key, setting, JSON field, route or CLI flag had a British spelling; `prefs.ts`, `view-store.ts`, `state.svelte.ts` and the themes changed in comments only.
- **Renamed, not stored:** the graph's `data-labelled` attribute is now `data-labeled` (page and specs only). atm-cli's `labelled()` / `Labeller` are now `labeled()` / `Labeler` (internal Rust).
- **Output text that changes:** the CLI's "Gave N tasks labeled interactive…" (its scenario too). In the UI: "Its own color", "Pick Blog's color", About's "License MIT", "Gray out done tasks".
- **Kept:** GitHub Actions' `cancelled()` in `ci.yml` (their function). `docs/agent/compmd-llms.txt`, CompMD's guide copied as published.
- **CI:** one comment in `ci.yml` (Licences → Licenses). No step or permission changed.

**Kept that way:**
- `dashboard/tests/unit/american-english.test.ts`, beside `tokens.test.ts`, fails on a British spelling in the dashboard, crates, app, skills, docs, tests, packaging, branding, `.github` and the root's Markdown, names included. It splits identifiers, and uses a word list plus -ise stems so the American -ise words (advise, expertise, promise) pass. A line quoting outside text says `american-english: keep`. Cases of its own: a sentence, identifiers, case, American words left alone, the keep marker.
- `no-hardcoded-colours.test.ts` is now `no-hardcoded-colors.test.ts`.
- One line in `AGENTS.md` and each guide (Svelte, Rust, Tauri).

**Security:** `docs/agent/packs.md`'s example changed (harbour → harbor), wording only. So there's a written skill review in the security doc, with no sandbox run. No skill changed.

`pnpm run check`, unit tests (2370), the full functional e2e (691), `cargo test`, clippy, fmt and the CLI suite (943, 0 failing) pass. Screenshots whose text changed ("Its own color", About) get regenerated in the release task.
