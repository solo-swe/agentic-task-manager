+++
id = "01a265c3-74b8-777a-87c2-f14d6099c119"
number = 331
title = "Customization: the Progress and Activity pills hidden, basic or advanced"
status = "approved"
tasks = ["ATM-906"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T15:40:37Z
updated = 2026-12-12T04:51:57Z
+++

Customization's **Progress and activity pills** (docs/ui-simplification-design.md §5.3): how the two at the right of the header show.

- **Hidden**: neither pill is drawn.
- **Basic** (a new user's): the ring with its share, and the sparkline, shown as a plain `span role=img`. Each is named for screen readers, and its tooltip says what it is (without "click for details"). It is not a button and opens no popup. It has no border and no chevron.
- **Advanced**: the buttons and popups as before. *Show everything* sets it.

**Model**
- atm-common's `PillStyle` (`hidden`, `basic`, `advanced`) is `Customization.pills`.
- The record reads it leniently: a style this atm doesn't name is basic.
- The PUT checks it through `deny_unknown_fields` and the enum.
- The route test that used `pills` as its example of an unknown field now uses `layout`.
- The API doc and the security table's I11 list the new field.

**Dashboard**
- `customization.ts` has `PILL_STYLES` and `pills`, defaulting to basic, with `everything()` advanced.
- `CustomizationSection` has a radio group, `#customize-pills`, with the design's labels.
- Each widget draws its picture through a snippet, used by both the basic `span` and the advanced `button`.
- `sparklineTitle` takes `opens` so a basic pill's tooltip leaves out the click.
- The Overview's activity pill (`OverviewActivity`) follows the same setting.

**Look at**
- With basic as the default, the e2e fixture's `EVERYTHING` (advanced) keeps the older specs' pills as buttons.
- `openCustomization` moved into the e2e helpers, shared by customization.spec and widgets.spec.

**Tests**
- atm-common: reading the pills by name, and the default.
- `Pills.component.test.ts`: each setting for both pills, and a change taking effect at once.
- `customization.test.ts`, `CustomizationSection`, and the insights tooltip.
- widgets.spec: basic and hidden, and choosing advanced in Customize….

**Results:** 166 e2e passed. vitest, coverage, svelte-check and eslint are clean, and so is clippy.
