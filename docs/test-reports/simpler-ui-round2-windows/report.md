# The sprint "simpler UI-round2" in the Windows app

The sprint's UI tried in the atm app on Windows 11 (WebView2, Edge 159), in the dockur VM, on 2026-12-30.

## How

- The app built from `simpler-ui-round2` (after 95ab697, then again with the fix below), cross-compiled with
  `cargo xwin`, with WebView2's remote debugging on so it could be driven over CDP from Playwright on the host.
- Data: the VM's existing "Mermaid test" project plus two made for this run, "Demo Alpha" (four tasks, one in review
  with a code review, CR-1, of three files, one blocked on a question) and "Demo Beta" (three tasks), added through
  the workspace's _Add a project_ with a typed path. Git for Windows was installed in the VM so the review could be
  read.
- The zoom shell turned on in Settings ▸ Features; motion not reduced (the View Transitions zoom runs).

## Results

| Task               | What was checked                                                                                       | Result                                                                                                           |
| ------------------ | ------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------- |
| ATM-1426           | Settings ▸ Keys: every row's key starts at one x, the groups under their headings                      | Pass: one x (895 px) for every row                                                                               |
| ATM-1408           | The crumbs in a bar of their own under the title bar                                                   | Pass                                                                                                             |
| ATM-1393, ATM-1394 | The workspace's cards and a project's tiles                                                            | Pass                                                                                                             |
| ATM-1421           | Down a level zooms in (a card, a tile), up zooms out (a crumb, Backspace)                              | Pass: `startViewTransition` asked for with `in`, `in`, `out`, `out`; Backspace walked view, project, workspace   |
| ATM-1419           | The chevron beside the view's crumb lists the project's views, the current one bold; a choice opens it | Pass                                                                                                             |
| ATM-1413           | The switcher at the bottom: All projects and each project, numbered, with what needs you               | Pass                                                                                                             |
| ATM-1414           | Alt+Shift+digit goes to that entry, the view kept                                                      | Pass, also from a review page (to Demo Beta's Code Reviews)                                                      |
| ATM-1420           | The switcher dragged along the bottom by its grip; docked into the bar and back                        | Pass: its center moved from 640 to 391 px; docked beside Needs you and the open tabs                             |
| ATM-1416           | Pin on a task's page; the pin goes back to it from another level                                       | Pass                                                                                                             |
| ATM-1423           | Ctrl+B (Show Sidebar's key on Windows) opens the open tabs; a click shows one; × closes one            | Pass: three tabs listed, the shown one bold; 3 → 2 after a close                                                 |
| ATM-1418           | Queue mode: Needs you · 2 walks CR-1 then ALP-3, Done next, Leave                                      | **Failed, then fixed**: on the review stop no bar showed (below)                                                 |
| ATM-1422           | On CR-1 the file crumb ("3 files", then the file's name); its tree; a file chosen scrolls to it        | Pass: the tree config/settings.toml, src/main.rs, src/settings.rs; choosing settings.toml showed it and named it |

### Found: no switcher or queue bar on a review page (fixed in 6686bea)

The app's review page (`reviewing && inApp` in `App.svelte`) mounted neither the project switcher nor the queue bar,
so queue mode's first stop, a code review, had no _Done, next_, _Skip_ or _Leave_, and the switcher was missing on
every review page. Both are now mounted there too (the browser's review page as well); the ATM-1422 e2e test now
checks the switcher on a review page.

Before: ![](1418-review-stop-before-fix.png)

After: ![](1418-queue-review-stop.png) ![](1418-queue-second.png) ![](1413-switcher-on-review.png)

### For Hakan to decide

- **A walk outlives its stop.** Left through the crumbs to another project, the queue bar still showed
  "1 of 2 · Demo Alpha · CR-1" over Demo Beta's BET-1, and the switcher stayed hidden, until _Leave_
  (screenshot `1416-pinned.png`). Leaving the walk when a page outside it is opened would avoid that.
- **The bars cover the page's bottom.** On a review the queue bar (as the switcher everywhere) lies over the last
  rows of the diff.
- The "8 h ago" times on the cards come from the VM's clock and timezone disagreeing with the files' times, not from
  the app.

## Screenshots

Settings ▸ Keys: ![](1426-keys.png) ![](1426-keys-bottom.png)

The workspace's level and a project's level: ![](ws-level-3.png) ![](4-project-level.png)

The view's siblings: ![](1419-views-menu.png)

The switcher dragged, and docked: ![](1420-dragged.png) ![](1420-docked-bar.png)

A pin (and the walk still showing): ![](1416-pinned.png)

The open tabs: ![](1423-open-tabs.png)

The review's files from the crumb: ![](1422-file-tree.png)
