+++
id = "01a265be-0c63-75f1-be2d-5f52521ca5ca"
number = 330
title = "Customization: the chips task cards show, their order and look"
status = "changes_requested"
tasks = ["ATM-905"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T15:34:43Z
updated = 2026-12-12T04:59:22Z
+++

Customization's **Task cards** (docs/ui-simplification-design.md §5.2): which of a task's priority, kind, labels and components its cards show, in which order, and each as text or as color.

**Model** (`atm-common/customization.rs`)
- `Customization.card_chips`: `{chip, shown, look}` for each of `CARD_CHIPS`, with `ChipLook` `text` or `color`.
- The record reads it leniently: an unknown chip is left out, a repeat ignored, a malformed entry dropped, and a missing chip is added hidden as text. Not a list means the defaults.
- Unlike a view, showing none is allowed.
- `check` refuses an unknown chip or a repeat.
- The defaults show the priority only, as text.
- The API doc, the security table's I11 field list and the route's comment name the new field.

**Dashboard**
- `customization.ts` mirrors the model: the defaults, `everything()` (every chip as text, in the order cards had them), and `chipRows`, `withChipRows`, `withLook`, `setShown`.
- `ViewList` takes `keepOne` (false for chips) and a `control` snippet, the text-or-color select.
- `CardChips` draws Kanban's and the Task List's chips. `SummaryChips` draws the Omniboard's and All Projects' list's, from what a summary carries.
- As color, a chip is a `ChipSwatch`: `role=img`, its name as the label and tooltip.
- A label's or component's color is `tagColor(id)`, the same on every board.
- The state chips (sprint, stage, review, branch, with you, Next up) stay where they were.

**Look at**
- On the Task List the status badge now follows the chosen chips, so tests that indexed badges moved.
- The default leaves new users' cards with the priority alone. The e2e fixture's `EVERYTHING` keeps the old look for older specs.
- The screenshots change and get regenerated with the release.

**Tests:** atm-common chips tests (defaults, round trip, lenient reading, refusals, look by name), the API PUT keeping a chip, `customization.test.ts`, `CardChips`, `SummaryChips`, `CustomizationSection` and `TaskCard` component tests, `tagColor`, and an e2e test in `customization.spec.ts`. vitest passed 3122, the functional e2e suite passed apart from the screenshots, and webkit and timed passed 81. Clippy is clean.
