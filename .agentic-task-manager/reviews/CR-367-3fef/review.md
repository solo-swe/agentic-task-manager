+++
id = "01a26ec4-0a92-7324-9717-4f4c8d943fef"
number = 367
title = "Linux builds in a pinned Debian 11 image: glibc 2.31"
status = "approved"
tasks = ["ATM-578"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T09:37:51Z
updated = 2026-12-13T19:51:49Z
+++

You chose option (a): atm's Linux builds support glibc **2.31** (Ubuntu 20.04, Debian 11 and newer). Before this, the floor was 2.35, from Ubuntu 22.04's runners, which GitHub retires around April 2027.

**One change from the plan:** `rust:1.99.0-bullseye` doesn't exist. The official image's bullseye variant stopped being updated when Debian 11's support ended (August 2026), and its own Rust is 1.98. So the builds use `rust:1-bullseye`, pinned by digest, and its rustup installs the toolchain that `rust-toolchain.toml` pins (1.99.0). The image's Debian packages no longer get security updates, but it is only used to build.

**Where**
- `release.yml`: both Linux builds run in that image on `ubuntu-24.04` and `ubuntu-24.04-arm`. macOS and Windows have no container (`container: ${{ matrix.container }}`).
- `ci.yml`: `atm for the e2e suite` uses the same image, on `ubuntu-24.04`.
- `package.json` `build:atm-linux` (the screenshots' atm): the same image, plus a volume for rustup's toolchains.
- `ci-workflow.test.ts`: a check that all four use one pinned `rust:1-bullseye` image and that no `ubuntu-22.04` runner is left.
- README (2.35 becomes 2.31), packaging/README, AGENTS.md, and `docs/ci-review.md` §2.6.

**Checked locally**
- atm builds in the image. The binary runs on `ubuntu:20.04` and `debian:bullseye-slim`.
- The current bookworm build fails on 20.04 (`GLIBC_2.32`, `2.33`, `2.34` not found).
- `pnpm run test:e2e:visual` with the changed `build:atm-linux`: all 86 screenshots pass with the Debian 11 binary in the Playwright container.

**Watch in CI:** the arm64 release build only runs at a release, so its first run in the container will be the next tag. `actions/checkout` and `setup-node` run inside the bullseye container (Node 24 needs glibc 2.28).

**Local note:** `target/linux/` was built as root by Docker with the old image, so I removed it. Cargo doesn't treat a glibc change as a reason to rebuild.
