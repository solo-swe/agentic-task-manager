# ATM-1097: the default review mode is async

With nothing set (task, component, project), atm now gives a task the `async` review mode. The detail panel's review
chip shows a mode other than the default, as before: it was hidden for `none`, the old default, and is now hidden for
`async`, so a `none` task (here T-004, its own `review: none`) says it isn't reviewed. Taken in Playwright against the
built dashboard and this checkout's atm, in Chromium and WebKit, dark and light.

| | Chromium | WebKit |
|---|---|---|
| `none`, dark | ![](01-review-none-dark-chromium.png) | ![](01-review-none-dark-webkit.png) |
| `none`, light | ![](01-review-none-light-chromium.png) | ![](01-review-none-light-webkit.png) |
| `async` (default), dark | ![](02-review-async-dark-chromium.png) | ![](02-review-async-dark-webkit.png) |
| `async` (default), light | ![](02-review-async-light-chromium.png) | ![](02-review-async-light-webkit.png) |

What to see:
- T-004 shows `review: none` beside its sprint.
- T-005, with no mode set anywhere, has no chip: it is `async`, as atm derives it.
