+++
id = "01a2761c-5efe-70a6-a490-5d473754ae70"
number = 408
title = "Release 0.50.0"
status = "approved"
tasks = ["ATM-1058"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T19:51:40Z
updated = 2026-12-14T20:22:27Z
+++

Release 0.50.0, the sprint Remote Projects.

What to check:
- `Cargo.toml` 0.50.0, `Cargo.lock` agreeing.
- `CHANGELOG.md` 0.50.0: every done sprint task, under Added, Changed, Fixed, Security and Developer.
- `WHATS-NEW.md` 0.50.0: five plain bullets (machines and remote projects, working with them, the SSH tunnel and start at login, Windows, review fixes).
- `docs/help.md`: a new topic, Projects on another machine (atm as a service there, the @ marks, what works, offline, the commands).
- `docs/security-architecture.md`: the 0.50.0 release entry (entry points, files atm keeps, dependencies, CI, the written review of the `docs/agent/` and skill changes).
- Screenshots: only the version in the footer and About moved (4 baselines); all 86 pass in Docker.
- Two CLI-suite tests the sprint had broken, fixed: the layer rule now places `atm-protocol` (a contract beside atm-common, used by atm-lib and atm-api), and `--help` lists `machine` after `workspace`. Prettier's wrapping in `ci-timings.test.mjs` and `serve.test.mjs`.

Checks run:
- cargo fmt --check, clippy -D warnings, cargo deny (advisories, bans, licenses, sources ok).
- cargo nextest: 3025 passed, 1 skipped (the process helper, ignored on purpose).
- pnpm run check; unit 1998, integration 786, checks 933; CLI suite 1025 (3 failing before the fix above, then passing); e2e 752 functional passed.
- On a Linux host, `test:e2e` also runs the screenshot specs outside Docker (the projects' own grepInvert replaces the command line's), and 67 fail by font pixels: an old local issue, not CI's. A follow-up if you want it.

Left for you:
- The agent sandbox (docs/agent/commands.md, compmd-llms.txt and skills/claude-code.json changed): run it, or release without it.
- The release PR to main, merging and tagging.
