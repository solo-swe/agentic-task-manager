+++
id = "01a275d1-7054-7770-9efc-40ca6ea1c7cd"
number = 402
title = "The CLI takes a machine's or a remote project's name"
status = "approved"
tasks = ["ATM-1056"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T18:29:49Z
updated = 2026-12-14T19:13:43Z
+++

ATM-1049's F6: `atm machine projects|rename|remove` and `atm workspace add-project --machine` took a machine's ID only, and a remote project's ID only, though the name is what `--name` gave and what `atm machine projects` prints.

## The change
- `by_id_or_name` (atm-lib `machines.rs`): the item whose ID it is, else the one whose name it is, case aside; none when it names none; a name several items share is refused with their IDs, to name one by.
- `Machines::named(given)`: a machine's ID from its ID or its name; `NotFound` as before when it names none.
- The CLI's machine commands and `add-project --machine` use it, for the machine and for the project there. The help and `atm docs commands` say so.

## Left as it is, for you to decide
The task also named the doubled space in *all projects of default  on alt*. That is the CLI's column gap, the same two spaces as `T-4  Four  on user` in `atm project status` and `atm  ATM  on Build box` on the line above it, so I left it. Say if you want it changed anyway.

## To check
- The ID comes first: a machine whose ID is another's name is still found by its ID.
- Tests: the rule's table (ID, name, case, no name, none, empty, ambiguous), `Machines::named`, and the CLI naming a machine and its project by name through projects, add-project, rename and remove.
- `docs/agent/commands.md` changed one line (wording only), so the release PR's agent sandbox run covers it.
