+++
id = "01a22ec1-a49c-778b-b0e6-5092854db188"
number = 205
title = "Release 0.45.0"
status = "open"
tasks = ["ATM-801"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-30T23:19:32Z
updated = 2026-11-30T23:19:32Z
+++

The release of the sprint *Fixes, packs and the next designs* as **0.45.0**.

- **Version:** 0.45.0 in `Cargo.toml` (`Cargo.lock` follows).
- **`CHANGELOG.md`:** the 0.45.0 entry, every task of the sprint (ATM-782 to ATM-799, ATM-802, ATM-820).
- **`WHATS-NEW.md`:** five plain bullets: find in page, the Omniboard's colours and project choice, the inbox's outcomes, the new packs, more reliable reviews.
- **`docs/security-architecture.md` §3.3:** the 0.45.0 entry. No new entry point or CI permission; `task_states.sprint` shown only; the packs and dependencies as their own entries; the dev-only `dist/index.html`. The written skill review (no API key) covers `atm docs packs`, `tasks.md`, `atm-create-tasks`' *What renders*, `reviews.md` and the CompMD guide.
- **Screenshots:** the four All projects board baselines (dark, light, grouped), regenerated in the pinned container for ATM-795's colours and ATM-796's menu. Looked at: the stripes, the legend and the Projects menu show.
- **ATM-800** (the devtools spike) left the release's dependencies, since it was moved to the backlog (CR-199).

**Checks, all passing:** `pnpm run check`; unit tests with coverage (2208, lines 96.3%); `pnpm run build`; `cargo build`, `cargo test` (21 test binaries), `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo deny check` (advisories, bans, licences, sources ok); the CLI suite (927 pass); the functional e2e (664 pass); the screenshots (84 pass after the update).

Pushing, the release PR to `main`, merging, tagging and publishing are yours. Dependabot alert 5 still needs dismissing on GitHub (ATM-782).
