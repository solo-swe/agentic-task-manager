+++
id = "01a29076-08ac-72f2-8f97-0a73d60b18c8"
number = 483
title = "Projects have colors of their own, distinct in every theme"
status = "approved"
tasks = ["ATM-1075"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T22:39:44Z
updated = 2026-12-19T22:41:05Z
+++

Projects get a palette of their own, as you decided: `--project-1` … `--project-8`, set by every theme in both modes. The themes' status colors are untouched.

**What changed:**
- **Tokens:** `tokens.css` (Default dark), `themes/default.css` (Default light) and both modes of the other 12 themes set the eight colors. They follow the workspace colors' order: green, blue, purple, orange, pink, cyan, yellow, red.
- **Code:** `project-colors.ts` gets `PROJECT_PALETTE`, and `ownProjectColor(id)` gives a project the color its monogram has. `ProjectLogo` uses it. Sprint and label colors keep `PHASE_PALETTE`. Workspaces' colors move to the new palette by name, so a "blue" workspace is now `--project-2`.
- **Check:** a new `tests/checks/project-palette.test.ts` checks each theme and mode: every two colors are at least 15 apart (OKLab ×100), and each reads as a label (3:1, High contrast 4.5:1) on the surface and on its tint. The token parsing moved to a shared `tests/checks/theme-tokens.ts`, which `theme-contrast.test.ts` uses too.
- **Doc:** a *Project colors* section in `docs/theme-validation.md` says how the colors were found.

**To check:**
- **The colors:** the test report, `docs/test-reports/ATM-1075/README.md`, shows the color menu in all 26 theme modes.
- **One compromise:** Sublime Material light's orange is a dark rust-brown, the only orange that kept its palette's colors 15 apart there.
- **Screenshots:** the screenshots that show project colors (the projects overview, the board, a project's monogram) change, and are regenerated at the release.

**Checks:** unit tests (2327), component tests (903), repository checks (1066) and svelte-check pass. ESLint and Prettier pass on everything committed: only untracked local files fail formatting. All the functional e2e tests pass. Only the screenshot tests fail locally, because of the local font differences.
