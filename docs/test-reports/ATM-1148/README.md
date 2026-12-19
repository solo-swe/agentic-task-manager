# ATM-1148: the sidebar's project group labels are clipped when the open tabs fill it

Tested on 2026-12-19 in Chromium, against the build, in a 1200×500 window. The tabs are grouped by project, and Open
holds 21 tabs from two projects, more than it has room for.

## Cause

`.app-sidebar-section` is a flex column with a height limit that scrolls. Its children could shrink, as flex items do
by default. Once the tabs filled the section, the browser shrank the project headers before it scrolled: each header
has a fixed height and `overflow: hidden`, so its minimum size is 0, and it went from 24 px to 6 px. A tab's minimum
height is its content, so the tabs were not squeezed and the headers took all of the shrinking.

## Fix

The section's children no longer shrink (`flex-shrink: 0`): every header and tab keeps its height, and the section
scrolls.

## Before and after

| | Before | After |
|---|---|---|
| Minimal, dark | ![](before-minimal-dark.png) | ![](after-minimal-dark.png) |
| Minimal, light | ![](before-minimal-light.png) | ![](after-minimal-light.png) |
| Card tabs, dark | ![](before-card-dark.png) | ![](after-card-dark.png) |
| Card tabs, light | ![](before-card-light.png) | ![](after-card-light.png) |

Before, the "Standard Project" header under Open is a sliver. After, it is whole, and Open scrolls to the "Second
Project" group below.

## Test

`app.spec.ts`, *grouped, more tabs than the sidebar has room for: every project header keeps its height, Open scrolls
(ATM-1148)*, also runs in WebKit. Before the fix it failed (a header 6 px high where 24 px was expected); it passes
after.
