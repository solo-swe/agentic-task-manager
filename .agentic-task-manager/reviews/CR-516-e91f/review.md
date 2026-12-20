+++
id = "01a294ba-cc2e-76bd-af36-16674e64e91f"
number = 516
title = "Docker scripts give their files back to the user"
status = "approved"
tasks = ["ATM-1162"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T18:33:19Z
updated = 2026-12-20T18:37:34Z
+++

The Docker scripts' containers ran as root on the mounted checkout, so on Linux everything they wrote there was root's: `dashboard/dist` (CompMD's runtime), `dashboard/test-results`, updated screenshots, `target/linux`, and a `.pnpm-store` at the repo root. The next local build and Playwright run then failed with EACCES until a `sudo chown`.

**The change**
- `dashboard/build/in-container.sh`: runs the command it is given. Then, however that command ended, it gives everything root owns in the checkout back to `HOST_ID` and exits with the command's code.
  - `.git` and `target/` are skipped, except `target/linux`, which the container builds into.
  - `-xdev` keeps it off the mounted volumes (`node_modules`, the cargo caches).
- `build:atm-linux`, `test:e2e:visual` and `test:e2e:visual:update` pass `-e HOST_ID="$(id -u):$(id -g)"` and run their command through the script. The container still runs as root, because its own steps need it (installing pnpm globally, root's volumes).
- `ci-workflow.test.ts` checks that every `docker run` script goes through it with the ids, and that the script gives back whatever the outcome and keeps the exit code.
- CHANGELOG entry under 0.52.0's Fixed.

**Checked**
- In a container on a scratch folder, a command that writes root files and exits 3: exit code 3 kept, files given back, `target/other` left as designed.
- On the checkout, `pnpm run test:e2e:visual` end to end: 86 screenshots passed, and `find -user root` finds nothing afterwards.
- `test:checks`: 1100 passed.

**To look at:** whether walking the whole checkout (minus `.git` and `target`) is acceptable on macOS bind mounts. It's a few thousand files; on a Mac the files are the user's already, so the step changes nothing there.
