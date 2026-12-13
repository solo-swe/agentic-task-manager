+++
id = "01a26ea0-f7c7-72ce-a25e-8435bbc8afcc"
number = 362
title = "The task folder tells agents to use atm through its skills"
status = "approved"
tasks = ["ATM-972"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T08:59:32Z
updated = 2026-12-13T09:01:26Z
+++

`.agentic-task-manager/README.md` tells agents that the folder's files are atm's and never to be read or edited directly. It lists atm's skills with what each is for, then `atm docs`.

- **Text:** atm-db's new `readme` module builds it from the skills embedded in atm. `Skill::summary()` (atm-common) takes each skill's frontmatter description up to its "Use when". atm never reads the file back.
- **Written by:**
  - `atm db migrate`: a new `readme` key in its JSON (`{was: missing|stale, staged}`) and a line in its report.
  - `atm db init`: `readme` in the JSON, and a line in the text.
  - Either way it is written only when the text isn't this atm's, and staged in git.
- **Dry run:** `atm db init --dry-run` plans the README too, the same way it plans everything else (ATM-971).
- **`atm doctor`:** warns when the README is missing or out of date.
- **Security doc:** a new entry for the task-folder file.

**Tests**
- Unit tests for the text, the write (missing, stale or current), an unwritable folder, the doctor warning, the skill summary, migrate's key and line, and init's lines and dry run.
- 32 CLI scenarios expected the old `doctor` and `migrate` output. Each one now also has the README line or warning, and nothing else changed. "already set up: nothing to do" is renamed, because a project set up by an older atm now gets its README.
- Results: CLI suite 962 pass; nextest 2111 pass; clippy and the repository checks clean.

**What to check**
- The README's wording.
- That `doctor` warning on every project without the file is acceptable. Every skill runs migrate first, which writes it.
- That this repo's own README arrives with the next release's migrate. I couldn't run the dev build on this repo.
