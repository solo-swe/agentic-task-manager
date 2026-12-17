+++
id = "01a27e27-4ac1-772b-a948-6665949c6955"
number = 433
title = "Analysis: removing the guards atm adds on top of CompMD"
status = "approved"
tasks = ["ATM-1098"]
author = "claude:04883633"
reviewers = []
created = 2026-12-16T09:20:33Z
updated = 2026-12-16T21:10:04Z
+++

The analysis of removing each guard that atm adds on top of CompMD (CR-359 c9), in `docs/compmd-guards-removal.md`. Each guard has what it does, what CompMD already does in its place (from its 1.2.0 READMEs and spec §15), the risk of removing it, detailed steps, and a recommendation. Nothing in the code changed.

**The four that limit what CompMD does** (recommended: remove or open)
- **1. The app's navigation guard:** blanks the players. Allow `https:` and `http:` in it.
- **2 and 5. `connect-src`, in the app and in atm serve:** blocks remote data, despite `origins: "any"`. Open it to the web, and let CompMD's gate decide, as `img-src` already does.
- **6. Task text gets no packs or files.** This needs task text's own frontmatter merged with the dashboard's, today forbidden by `atm docs tasks`. It is the largest of the four.

**Recommended to keep** (they don't limit CompMD)
- **4. Frames can't call the app's commands:** the app's side of CompMD's own `runCheck` rule, and the largest risk if removed.
- **3. `open_url`'s schemes:** the same set as CompMD's `safeUrl`.
- **9. New tab and `noopener` for external links.**
- **The rest of the page policies:** the page's only defense if script ever got into the page.

**Not real guards:** 7 (cost limits, with the server holding the project boundary), 8 (the server refuses anyway) and 10. Finding 2 (the player frame on the dashboard's origin) is CompMD's own design ("with the page's own origin").

**To decide:** which guards go. The doc ends with the implementation tasks, one per change, then ATM-1017 again.
