+++
id = "01a280f4-205c-702d-aa81-32c70288681e"
number = 436
title = "Task text renders like documents: its own frontmatter, files and packs"
status = "approved"
tasks = ["ATM-1102"]
author = "claude:04883633"
reviewers = []
created = 2026-12-16T22:23:32Z
updated = 2026-12-16T22:54:14Z
+++

Task text, notes, questions, a review's summary and its comments can now start with a frontmatter of their own, as a
document does: packs from the registry, data from the project's files (paths from the project's root) or the web, and
fields of their own. The dashboard merges it with the frontmatter it adds, so `md.data.task` is still the task.

## For you to decide

- **A new direct dependency: `yaml` 2.9.1** (pinned exactly). It was already in the lockfile, pulled in by another
  package. The merge has to read the text's YAML to merge it, because CompMD has no frontmatter merging (spec §2.1) and
  `frontmatterOf` drops what it doesn't model. It parses with the core schema, so every value is plain JSON.
- **What agents read changes:** `atm docs tasks`, the `atm docs compmd` header and the atm-create-tasks skill no longer
  say "never write a frontmatter". They say a text may have one when it uses what it names. The agent sandbox must
  run before the release, as the security checklist asks.
- **Guard 6 of the analysis is gone.** `docs/security-architecture.md` has a new paragraph that says what this lets a
  text do. Anyone who can change `tasks.json` or a review's files can now:
  - show the project's files in the details panel or a review (a reader can already open them in the viewer);
  - run a registry pack in CompMD's frames, as a document can.

  No entry point, command or field is added.

## What to check

- `dashboard/src/lib/compmd.ts`:
  - `ownFrontmatter` reads the text's YAML and the text after it;
  - `frontmatter(withTask, own)` merges it: the text's fields and `md` are kept, the version is the dashboard's, the
    data starts with `host:task`, and a text's own `task` entry is left out;
  - `textDocument` puts them together.
- `CompMd.svelte`: the extra pass (files, packs, remote data) also runs for a text with its own frontmatter, and only
  then. A text without one, which is nearly every text, does no extra work.
- `readText`:
  - the details panel gets it from `projectText` (the working copy, through the documents route), for its five texts;
  - the review page gets it from `ReviewsTab`;
  - comments get it through a context beside `documentLinks`, so a chain in a diff has it too.
- `compmd.helpers.ts`: the test module now has `frontmatterOf` and `sources`, as the served module does.

## Test report

`docs/test-reports/ATM-1102/report.md`:
- atm serve: the task and the review.
- The app on Linux: a local project and a project on box.
- The app on Windows: the task. The VM has no git, so no review could be opened there.

Each shows the registry pack, the project's CSV and `md.data.task` together.

## Checks

- `pnpm run check` passes, with 955 repository checks.
- Unit: 2128, the coverage floor held. Integration: 824.
- e2e of the details, documents and reviews areas: 179 passed.
