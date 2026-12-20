+++
id = "01a2928d-6da1-7256-a999-fe11d3572119"
number = 502
title = "A pin button on each sidebar tab, shown on hover"
status = "approved"
tasks = ["ATM-1152"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T08:24:31Z
updated = 2026-12-20T08:26:29Z
+++

Every Pinned and Open tab in the sidebar now has a pin button. Like the snowflake and ×, it shows on hover or while the row has focus. Clicking it does what the menu's **Pin** / **Unpin** does (`tabs.place`). An open tab shows a pin icon and gets pinned; a pinned tab shows a crossed-out pin (Lucide's `pin-off`) and gets unpinned. Its tooltip says "Pin" or "Unpin", and its accessible name is "Pin <title>" or "Unpin <title>". Clicking it never changes which tab is shown.

**To check**
- Hover a tab: the pin sits left of the snowflake, then ×.
- Projects rows have none, as they have no × or snowflake either.
- In the hidden sidebar (rail) the pin is hidden too.

**Keyboard:** like the snowflake and ×, the button stays out of the tab order (`tabindex=-1`), and the keyboard pins through the tab's menu. I left the task's "reachable by keyboard" at that, so the three buttons behave the same. Making all three focusable would be a separate change.

**Tests:** a component test (pin, unpin, labels, and the tab shown stays), the Projects row test (no pin there), and the ATM-807 e2e spec (hidden until hover, pins, unpins), in svelte and webkit. The sidebar screenshots change, and are left for the sprint's end.
