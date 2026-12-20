+++
id = "01a29206-1317-7606-a0fc-c9b02c91fe5b"
number = 491
title = "The threads sidebar: threads only there, each a mark in the document, collapsed by its header"
status = "approved"
tasks = ["ATM-1137"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T05:56:41Z
updated = 2026-12-20T06:08:51Z
+++

The threads sidebar (docs/review-page-design.md §5). Threads used to show twice, in the document and in the sidebar. Now they are read and answered only in the sidebar.

- **In the document**, each thread is a mark after its last line (or below the file, when its lines are folded away). The mark shows its comment count, who began the thread, a resolved or "Waits on you" look, and the first line on hover. Hovering a mark marks its lines. Clicking it opens the sidebar if it's closed, expands the thread, scrolls to it and keeps its lines marked. A submodule's comments and the rendered view get the same marks.
- **In the sidebar**, a thread collapses and expands by its header: who began it and when, plus, collapsed, its first line, its reply count and whether it waits on you. Enter or Space toggle it, and the header carries `aria-expanded`. Clicks on links, buttons and the reply box never toggle it. Resolved threads start collapsed. Which threads are collapsed is kept per review while the page stays open. **Collapse all** and **Expand all** sit by the Conversation heading.
- **`c` / Shift C** and Prev and Next comment go from mark to mark and open each thread in the sidebar. A link to a comment (`?comment=`) opens its thread and marks both the comment and the mark.
- "Waits on you" means the thread is open and its latest sent comment isn't yours (`threadGist`, unit-tested).

What to check: the marks' place and look (screenshots in `docs/test-reports/ATM-1137/`); a click on a mark with the sidebar closed; collapsing in a narrow sidebar (the first line gets a row of its own).

Not in this round: **Follow** (opening a thread jumps the document to it, and the sidebar follows what is being read) and a Jump button on each comment. The thread's place link still goes to its file. Say if you want them here or as a task of their own.
