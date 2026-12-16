# ATM-1093: a remote project's notice in the footer, and a footer of one line

Tested on 2026-12-16 against the built dashboard (`pnpm run build:page`) with the e2e fixture, in Chromium and WebKit
(the app's engine on macOS).

## What was checked

1. **A refused reorder says why in the status bar, not the sidebar.** In the app's layout, 900 px wide, with the
   fixture refusing every workspace change, the first project was moved down with Alt+↓. The reason shows in the
   status bar (`#workspace-notice`, an alert); nothing shows under the workspace switcher at the sidebar's foot.
2. **The status bar stays one line.** With a long notice, the bar keeps its height. The notice is cut with `…`, the
   copyright is cut to `© 2…`, the version and the links stay whole. Pointing at the notice or the copyright shows its
   whole text (its title, set only while it is cut).
3. **The web's footer stays one line when narrow.** At 560 px, the brand and the copyright are cut with `…`, each
   titled with its whole text; the version and the links stay whole.

## Screenshots

| | Chromium | WebKit |
|---|---|---|
| A refused reorder, the app | ![](01-chromium-app-refused.png) | ![](01-webkit-app-refused.png) |
| The status bar, close | ![](02-chromium-app-status-bar.png) | ![](02-webkit-app-status-bar.png) |
| The web's footer at 560 px | ![](03-chromium-web-footer-narrow.png) | |

## Automated

- `tests/unit/cut-title.test.ts`: when a part gets its title, and that it follows its box and its text.
- `tests/unit/Footer.component.test.ts`: the workspace notice is an alert in the footer, its parts can be cut.
- `tests/unit/WorkspaceSwitcher.component.test.ts`: the switcher no longer shows the notice.
- `tests/e2e/app.spec.ts`: the two ATM-1093 tests above (the app's in both engines), 3× each, all passed.
