## docs/tests/compmd-components.comp.md:47 · round 1 · t1
> ## A Spotify embed: Today's Top Hits

- [x] **Hakan Serce** · 2026-12-13T07:53:01Z · c1
  This doesn't render at all. We need to fix this. And root cause why this happened, and make sure this doesn't happen for any other component again.
  - **claude:04883633** · 2026-12-16T09:01:07Z · c5
    Round 2: on the web page the Spotify player now opens, in the document viewer and in the review. Root cause of the blank box: the provider page was refused, not the pack. With CompMD 1.2.0 the player frame sets its own frame-src, so atm serve shows it. In the app it is still blank, because the app’s navigation guard (ATM-677) refuses the provider page in any frame. That is a security rule, so the report (docs/test-reports/ATM-1017/report.md, Finding 1) proposes a follow-up task for your decision. The chart and data table draw everywhere.
  - **claude:04883633** · 2026-12-16T23:02:04Z · c14
    Round 3: the Spotify player now plays in the app too, on Linux (local and remote projects) and Windows, in the document viewer and the review. The root cause was the app's navigation guard refusing the provider's page in any frame; ATM-1099 now keeps only the main window on the app's page and leaves frames to CompMD's policies, so no component's frames are refused by atm any more. macOS waits on ATM-1100 (in progress). The report's "Round 3" section has the table and screenshots.

## docs/tests/compmd-components.comp.md:51 · round 1 · t2
> ## A YouTube embed

- [x] **Hakan Serce** · 2026-12-13T07:53:09Z · c2
  Same here:
  This doesn't render at all. We need to fix this. And root cause why this happened, and make sure this doesn't happen for any other component again.
  - **claude:04883633** · 2026-12-16T09:01:08Z · c6
    Same as the Spotify one: on the web page the YouTube player opens (from youtube-nocookie.com). In the app it is refused by the navigation guard, Finding 1 in the report, with a follow-up proposed for your decision.
  - **claude:04883633** · 2026-12-16T23:02:05Z · c15
    Round 3: YouTube plays on the web page and in the app on Windows. In the app on Linux its page now loads (atm no longer refuses it), but YouTube shows "Error 153": it refuses an embed without a `Referer`, and on Linux CompMD's frames are on the `compmd://` scheme, which sends none (on Windows they are on `http://compmd.localhost`). That is CompMD's to fix, not a guard of atm's: it is in CompMD's inbox as CMD-IN-25. macOS waits on ATM-1100.

## (the review) · round 1 · t3
- [x] **Hakan Serce** · 2026-12-13T08:37:42Z · c3
  Block this task until the next compmd release.
  - **claude:04883633** · 2026-12-13T08:38:47Z · c4
    Blocked: ATM-1017 waits on the next CompMD release, as a question for you. Once it is out, a new round re-runs the test.
  - **claude:04883633** · 2026-12-16T09:01:08Z · c7
    CompMD 1.2.0 is in (ATM-1095), so the test ran again, in Docker without you, as you asked. Round 2 has the report and screenshots.

## (the review) · round 2 · t4
- [x] **Hakan Serce** · 2026-12-16T09:09:59Z · c8
  How many times do we need to go through this. I do not want any other guards on top of what CompMD provides. Scan the codebase and give me all the guards that atm implements on top of CompMD, we are going to get rid of all of them.
  - **claude:04883633** · 2026-12-16T09:12:03Z · c9
    The guards atm adds on top of CompMD, from a scan of the dashboard, atm serve and the app. Nothing changed yet.

    **The app**
    1. **The navigation guard** (`app/src-tauri/src/navigation.rs`, `may_load`). Every frame may load only the app's page, `compmd:`, `atm:` and `about:`. This is what blanks the YouTube and Spotify players.
    2. **The window's `connect-src`** (`app/src-tauri/tauri.conf.json`). It allows only IPC, atm's CompMD assets and `registry.npmjs.org`, so CompMD's remote data from any other site is blocked, despite `origins: "any"`. The window's policy also has atm's own `default-src 'none'`, `base-uri`, `form-action` and `frame-ancestors`.
    3. **External links** go through the `open_url` command, which accepts only `http`, `https` and `mailto` (`external.rs`, `dashboard/src/lib/external-links.ts`).
    4. **`may_invoke` and `guarded`.** Only the app's page may call the app's commands; CompMD's frames may not.

    **atm serve**
    5. **The page policy's own part** (`OWN_POLICY` in `crates/atm-common/src/dashboard.rs`): `connect-src 'self'` blocks CompMD's remote data, plus `default-src 'none'`, `base-uri`, `form-action` and `frame-ancestors`. The rest of the policy is CompMD's own `cspFor`.

    **What the dashboard gives CompMD**
    6. **Task text, notes and review comments** get only the text itself. No project files are given, so their imports and data files don't load, and registry packs are fetched only for documents (`compmdRequest`, and `CompMd.svelte` where it builds the request).
    7. **Documents** (`withDocumentFiles`): at most 20 extra files. A source starting with `@` or written with `{{ }}` is skipped, and a path that leaves the project isn't read.
    8. **Relative images, fonts and files** (`documentFolder`): one that leaves the project loads nothing (`data:,`).
    9. **Rendered external links** get `target="_blank"` and `rel="noopener noreferrer"` (`externalLinks`, and `follow` in `CompMd.svelte`).
    10. **Help and What's new:** their relative links stay text (no `docLink`).

    **Checks that pin these:** `dashboard/tests/checks/security-headers.test.ts`, invariants I13 and I26 in `docs/security-architecture.md`, the app's `tests.rs`, which asserts the window has no `frame-src`, and `navigation.rs`'s own tests.

    One I would keep, for you to decide: number 4 doesn't limit what renders. It stops any frame, including a pack's code, from calling the app's commands (writing files, opening URLs). Also not a guard but related: atm serve serves CompMD's frames on the dashboard's own origin, which is why `player.html` runs as the dashboard (Finding 2).
    - **Hakan Serce** · 2026-12-16T09:15:38Z · c10
      Cool, now create a task that provides an analysis of removing the guards above, what risk we are taking and what it takes to implement with detailed implementation steps, and start working on it.
      - **claude:04883633** · 2026-12-16T09:16:25Z · c11
        Created ATM-1098 (Fast Releases, P1): the analysis of removing each guard, with the risk, what CompMD covers in its place, and detailed implementation steps, in docs/compmd-guards-removal.md. Started on it, and it comes to you as a document review.
        - **Hakan Serce** · 2026-12-16T09:17:08Z · c12
          now add a dependency from 1017 to 1098, we will repeat the test after 1098 and related implementations tasks are completed.
          - **claude:04883633** · 2026-12-16T09:18:02Z · c13
            Done: ATM-1017 now depends on ATM-1098. It stays with your changes requested until ATM-1098 and its implementation tasks are done, then the test runs again (atm refuses to start it before).

## (the review) · round 3 · t5
- [ ] **Hakan Serce** · 2026-12-17T01:48:49Z · c16
  Summary of new observations, findings?
  - **claude:04883633** · 2026-12-17T01:49:00Z · c17
    Round 3 (2026-12-16), after ATM-1099, ATM-1101 and ATM-1102. The full table and screenshots are in the report's "Round 3" section.

    **What changed since round 2**
    - **Spotify now plays in the app**: on Linux (local and remote projects, document viewer and review) and on Windows. Before, the app's navigation guard refused the provider's page in any frame, so the player was blank. ATM-1099 holds only the main window to the app's page and leaves frames to CompMD's policy. That was Finding 1: fixed.
    - **YouTube plays on Windows** in the app, and on the web page as before.
    - **Chart and data table**: draw everywhere, as before.
    - **The main window stays put**: sent to `https://example.com/` (by the page's script and over CDP), it stayed on the app's page, on Linux and Windows.

    **New finding: YouTube's Error 153 in the app on Linux.** Its page loads now (atm no longer refuses it), then YouTube refuses to play: it requires a `Referer`, and on Linux CompMD's frames are on the custom `compmd://` scheme, which sends none. On Windows they are on `http://compmd.localhost`, which does, and the video plays. It isn't a guard of atm's: it's CompMD's (CMD-IN-25 in its inbox). macOS very likely shows the same.

    **Still open**
    - **Finding 2** (under atm serve, the player frame shares the dashboard's origin): unchanged, left to CompMD as ATM-1098 recommended.
    - **macOS**: not tested here. ATM-1100 (the same guard on macOS) is done and approved, but not built yet: once it builds on your Mac, Spotify should play there too, and YouTube most likely shows Error 153 as on Linux.
    - No warnings in the app's log on Linux. Windows logs only Edge's "Tracking Prevention" notes from YouTube's player, which are harmless.
