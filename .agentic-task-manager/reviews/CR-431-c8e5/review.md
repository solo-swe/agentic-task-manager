+++
id = "01a27d87-1fce-72d7-b6ab-13197644c8e5"
number = 431
title = "About: a Remoting line for corridor, after Rendering"
status = "approved"
tasks = ["ATM-1096"]
author = "claude:04883633"
reviewers = []
created = 2026-12-16T06:25:37Z
updated = 2026-12-16T07:36:05Z
+++

Settings ▸ About gets a **Remoting** line right after Rendering. It says *corridor*, linked to github.com/solo-swe/corridor, with its version and license, laid out like CompMD's line.

## How
- `dashboard/build/corridor.ts`: a new `virtual:atm-corridor` module, like `virtual:atm-compmd`. The version is the one `Cargo.lock` builds atm with, read at build time (1.0.0 today).
- **Please check:** `Cargo.lock` holds no license or repository, so those two are constants in the build module. The dashboard also builds where cargo and its registry may not be (the screenshots' container), so they can't be read from the crate there. The comment says to check them when corridor moves to a new major version.
- It's wired into `vite.config.ts` and `vitest.config.ts`, with the module's types in `virtual-modules.d.ts`.

## Tests
- `corridor.test.ts`: the version among other packages, a name that only starts with corridor, none at all, and no version.
- `AboutSection.component.test.ts`: the line's text, that it comes right after CompMD's, and its link.
- `about.spec.ts`: the line and its link in the built page.
- `pnpm run check`: clean. Unit tests: 2107, coverage held. Integration tests: 817. Functional e2e: 758. The 67 screenshot tests fail locally outside Docker, as before. The "About and Help" baseline will need regenerating in the release task.
- Test report, Chromium and WebKit, dark and light: `docs/test-reports/ATM-1096/report.md`.
