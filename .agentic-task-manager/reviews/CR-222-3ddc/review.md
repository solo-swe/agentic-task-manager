+++
id = "01a230d1-8b8d-75d5-98ba-3dc7bce73ddc"
number = 222
title = "The Timeline page in Analysis"
status = "changes_requested"
tasks = ["ATM-817"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T08:56:08Z
updated = 2026-12-01T09:05:07Z
+++

A project's Timeline, Analysis's third sub-tab at `/projects/<id>/timeline` (docs/timeline-design.md §2, §3, §8.3), on ATM-816's route.

- **The lanes:** Sprints (a bar from start to close, to now while one runs; a planned one dashed), Releases (a diamond, its name over it; a planned one hollow), Tasks (a dot per start and per done, or, with a wide window, a bar per day or week, done and started stacked), Reviews (a bar from opened to decided, a tick per round; colored by its state), Inbox (a dot per item added, injected or discarded). Overlapping sprints and reviews go in rows (`packRows`).
- **Now:** a labeled line across every lane, and everything to its right dimmed. A preset puts now 85% across, so the planned sprints with dates show ahead.
- **The window in the address:** the presets (Week, Month, Quarter, Year, All) are `?range=` (Month, the default, is none), a new entry for Back. A zoom or pan writes `?from=&to=` to the minute, in place, once it stops moving (no entry per step, and no `replaceState` storm during a drag). A link with dates (`?from=2026-11-01&to=2026-11-30`) opens that window, its dates in UTC as atm reads them.
- **Zoom and pan:** `time-window.ts`'s zoom and pan: Ctrl/⌘ + the wheel (or a pinch) around the pointer, a sideways scroll, a drag (the click that ends a drag opens nothing), the buttons. The keys: ← → a fifth of the window, + − zoom, Home back to now; Tab walks the events, each a button whose hover text is its accessible name.
- **The bucket:** none to 45 days (each event), days to 200, weeks past it. A bucket's bar zooms to its day or week.
- **Clicks open it in place:** a task its details (Tab-focused, its page, as ATM-809 does; one not loaded, an archived one, by `?task=`), a sprint the Board on it, a release the Board on its sprint (else Progress), a review its page, an inbox item the Inbox.
- **Loading:** a preset or a link asks at once; a drag or the wheel once it pauses (150 ms). By `ETag`, and again every 30 s while in view.
- **Names are text:** each name is set as text and as an attribute, never as markup (a test with `<img onerror>` in a task's name).

Worth a look:
- The design's filters (who, which lanes) aren't here: atm's events don't say who, so a who filter needs ATM-816's answer to carry it. Left for a follow-up, if you want it.
- atm refuses a time with milliseconds (`2026-11-01T00:00:00.000Z`), which `toISOString()` writes. The page sends whole seconds. Should atm accept them too?
- A `?sprint=` from Progress stays in the address on the Timeline (as it does on the Inbox), unused there.
- The bundle is about 16 kB larger (minified, CSS included).

**Tests:**
- Unit (`project-timeline.test.ts`): the presets, the window from the address (dates, times, each refusal), writing it back, the buckets, zoom, pan and Home, row packing, the ticks (a month, a year, ten years), each event's text.
- The loader (`timeline-api.test.ts`): the route and the app's command, each kind read, what isn't one left out, a 304, an error.
- Component (`TimelinePage.component.test.ts`): what it asks for, the lanes, rows and rounds, a name as text, now and the dimmed future, each click, the buckets, the presets, the keys, the wheel, empty and failing.
- e2e (`timeline.spec.ts`, against `atm project timeline --json` in the fixture): the sub-tab, the address and Back, the keys, a drag, a click. And `@timed`: a year over 5,000 archived tasks, drawn in about 45 ms (budget 200).

`pnpm run check`, the unit tests (2366) and the full functional e2e pass. In the full run, one WebKit review-scroll test and one review timing test (165 ms on a long task, 48 ms alone) each failed once and pass alone; neither touches this change.
