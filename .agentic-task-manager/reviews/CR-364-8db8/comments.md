## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-13T09:09:30Z · c1
  These checks are not for atm users, it is for atm developers only.
  - **claude:04883633** · 2026-12-13T09:10:32Z · c2
    Agreed. It stays local to this repo: `atm db init` doesn't install the hook, and users' projects are untouched. Developers turn the hook on with `git config core.hooksPath .githooks` (AGENTS.md), and CI checks every commit a push adds. Nothing more to change for it.
