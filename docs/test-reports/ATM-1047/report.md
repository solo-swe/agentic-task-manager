# Test report: ATM-1047, a comment being written is kept as a draft

Tested on 2026-12-14 in Chromium (Playwright) against this branch's build, on the e2e fixture's review CR-2, file
`src/a.rs`. The screenshots come from the e2e test "a comment being written becomes a draft when other lines are
picked; the box opens empty there", which checks the same steps through the requests the page sends.

## Results

| Check | Result |
|---|---|
| A comment written on line 2, then line 4 picked: the comment is sent as a draft on line 2 (not an unfinished one) | ✅ |
| The box opens at line 4, empty | ✅ |
| The draft shows on line 2, marked Draft, once atm serves it | ✅ |
| An empty box picked away from sends nothing | ✅ |
| Shift-press only extends the pick; the text stays in the box (component test) | ✅ |
| Cancel still throws the text away (component test) | ✅ |
| Where drafts can't be kept (an ended review), the box opens empty as before (component test) | ✅ |

## Screenshots

A comment being written on line 2, not sent:

![Writing on line 2](01-writing.png)

Line 4 picked: the box is now on line 4 and empty. The comment went to the review as a draft:

![Line 4 picked](02-other-lines-picked.png)

The page refreshed: the draft is on line 2, marked Draft, with Edit and Remove. The new box's main action is now
*Add to my review*, as it is whenever there are drafts:

![The draft on line 2](03-draft-shown.png)

## Not changed

A click anywhere else that picks no lines leaves the box open with its text, as before. Leaving the page already kept
the comment (ATM-883): it comes back in its box when the page is opened again. A reply box doesn't close when
another part of the page is clicked, so its text was never lost.
