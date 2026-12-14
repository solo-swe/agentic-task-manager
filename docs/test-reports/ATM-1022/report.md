# Test report: ATM-1022, the Submit and Poke popups' buttons

Tested on 2026-12-13 in Chromium (Playwright) against this branch's build, on the e2e fixture's review CR-2. The
screenshots come from the e2e test "the Submit and Poke popups' buttons look as the title row's". It compares each
popup button's computed corner radius, padding, font size and layout with the title row's Poke button.

## Results

| Check | Result |
|---|---|
| The Submit popup's buttons (Comment, Request changes, Approve) have the page's button look, not the browser's | ✅ |
| The Poke popup's buttons (Cancel, Poke) have the page's button look | ✅ |

## Screenshots

The Submit popup, opened from Submit review. Its three decisions are the page's rounded buttons, Request changes in
the danger color and Approve in the accent:

![The Submit popup](01-submit-popup.png)

The Poke popup, from the title row's Poke. Cancel and Poke look as the title row's buttons do:

![The Poke popup](02-poke-popup.png)
