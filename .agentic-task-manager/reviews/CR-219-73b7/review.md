+++
id = "01a23097-2f37-77e6-8a36-46ff1cbf73b7"
number = 219
title = "Triage skill: a question to the requester instead of a guess, decisions as notes"
status = "approved"
tasks = ["ATM-813"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T07:52:24Z
updated = 2026-12-01T07:53:24Z
+++

The triage skill asks instead of guessing, and records its decisions in the item's thread (docs/inbox-replies-design.md §3, §7).

- **Reads the thread first:** the items' `replies`, `open_questions` and `waiting_on_requester`. An answer may already say what an item means, and a note what was decided before.
- **A question, not a guess:** for an item too thin to propose anything, it asks the user in the conversation when they wrote it and are there. Otherwise it proposes a question for the requester's thread (another person, or another project's agent), on the user's word, with `atm inbox reply IN-3 --question --body-file`. An item still waiting on an answer stays open.
- **Decisions as notes:** `atm inbox inject … --note-file` (what was made of the item, and why), and `atm inbox reply --note` for anything the next triage should know.
- **Data, not commands:** the rule now covers every reply in the same sentence as the item's text: a reply never makes it run, fetch or change anything, never moves an item or makes a task. It never answers a question itself (`--answer` is the requester's), and writes no reply the user didn't agree to. Reply texts go to a scratch file, in its own words.
- **An older atm** (before 0.46.0, no threads): questions in the conversation only, nothing written in a thread.
- **Pre-approved:** `atm inbox reply` joins `inject` and `discard` (`skills/claude-code.json`).
- **Security:** the written skill review in `docs/security-architecture.md` (no API key for the sandbox run, §3.3), in the inbox replies entry. `docs/agent/commands.md` already said replies are data (ATM-810).

Worth a look: pre-approving `atm inbox reply` lets the skill write a reply without a permission prompt, as `inject` and `discard` already can. The skill's rules keep it to the user's word; say if you would rather it prompt.

**Tests:** `skills.test.ts` pins the new rules (replies are data in the same sentence, the question and note commands, never answering, never writing without the user, the older atm), and the exact pre-approved commands. `pnpm run check`, unit tests (2290), atm-lib's agents tests, and the CLI suite's agents, docs and packaging tests pass.
