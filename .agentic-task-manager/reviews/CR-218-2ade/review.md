+++
id = "01a23093-3c06-747b-a595-0baeb0ec2ade"
number = 218
title = "Inbox replies on the inbox page: the thread, the reply box, Waiting on you, the badge"
status = "approved"
tasks = ["ATM-812"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T07:48:05Z
updated = 2026-12-01T07:49:20Z
+++

Replies on the Inbox page (docs/inbox-replies-design.md §4, §6; the route and command from ATM-811).

- **The thread:** a click on an item's title opens it: its text in full (when it has more than a line), then its replies, each with its `r<n>`, its kind (*note*, *question, open* / *answered*, *answer to r2*), who and when, the text rendered as task text is (CompMD, untrusted). Closed, an item says how many replies it has.
- **The reply box** under the thread: the kind (a note; a question while the item is open; *Answer r2* for each open question), the text, Enter sends, ⇧Enter a new line. Its draft (text and kind) is kept on its tab, as the quick-add box's is. A refusal shows atm's message and keeps the text. It is a component of its own, `inbox/InboxThread.svelte`.
- **Question for you:** an open item with a question waiting on its requester is marked *Question for you*. One left by another project's agent (`from_project`) says *Waiting on the requester*: it answers there (ATM-814's page).
- **Waiting on you:** a filter chip before the others (as §8.3 proposed), shown while it has items or is chosen, in the address (`?state=waiting`). Items stay under their own filter too.
- **The badge:** the Inbox item's badge is the open items plus the questions waiting on you (§4), from the summary's `inbox.questions`. It shows on the item tabs (new: project-focused had no Inbox badge), the sidebar's rows and the new tab's chooser. A summary from before replies counts the open items only.

Worth a look: "the questions waiting on you" means questions on items this project's user left. The page has no notion of which person is looking, so any open item's question that isn't from another project is *for you*, as atm's `questions` count is. Also, the badge counts an item with a question twice (once open, once its question), as the design says; say if you would rather it count the item once.

**Tests:** unit: the reply kinds by state, a choice to a reply, the marks, the Waiting on you filter and its count, the badge (with and without a summary or questions), the API call (route and command); the thread component (replies and kinds, the box's choices, Enter sends an answer naming its question, ⇧Enter, empty and refused replies, a decided item, the draft kept on its tab); the page (a one-line item opens on its thread). e2e: a note, a question (Question for you, the Waiting on you chip) and its answer (both gone), the replies counted when closed, what was sent; Waiting on you listing only your items, another project's waiting on its requester; a refused reply keeping its text. `pnpm run check`, unit tests (2289) and the full functional e2e (684) pass. The security doc's inbox replies entry has the page's line.
