# Tasks: the fields of a task and of the project, as `--json` gives them

For reading `atm task details --json` and the other commands' JSON, not for editing the file.

- **Keys** (a project with task keys, `meta.format` 2): `id` is the task's UUID, never shown; `key` is how people and
  you name it (`ATM-527`: `meta.key` and its `number`), plain from the moment the task is made; `aliases` are keys it
  had (a number that moved when two branches gave the same one, an ID from before task keys), and they still find it.
  Before task keys, `id` is the ID (`T-527`) and there is no `key`. Name tasks by their key in commands, notes and
  commit messages.
- **Definition:** `id`, `name`, `type` (`feature`, `bugfix`, `test`, `infra`, `docs`, `refactor`, `polish` by default),
  `description` (Markdown), `dependencies` (the tasks' UUIDs, or IDs before task keys; `<project id>:<UUID>` is another
  project's task), `priority` (`P0`–`P3` by default; none counts as `P2`), `labels`,
  `sprint`, `release`, `components`, `review` (its review mode), `with` (`user`: done together with the user),
  `requirements`, `use_cases`, `files`, `related`.
- **Status:** `status` (with its kind), `created_at`, `updated_at`, `started_at`, `completed_at`, `skipped_at`,
  `review_requested_at`, `review_state` (`waiting`, `approved`, `changes_requested`, `rejected`); times are ISO 8601
  UTC.
- **Actors:** `created_by`, `updated_by`, `started_by` (the claim's owner), `completed_by`. An actor starting with
  `claude:` (or another agent prefix) is an agent; anything else is a person.
- **Blocked:** `waiting_on` (`user` or `agent`), `questions`, `blocked_at`.
- **Notes:** `notes`, a list of `{at, by, kind, text}`; the kinds: `handoff`, `outcome`, `review`, `rejection`,
  `failure`, `answer`, `note`.
- **Git:** `commit` (the latest commit recorded on the task, the one that shows), `commits` (every commit recorded on
  it, in order, each once; a task with only `commit` has that one), `pr` (`{number, url}`), `merged_at`. Done, In PR and Merged are derived from them
  and never affect dependencies. `atm task details --json` adds `commit_location`, where that commit is now, read
  from git and never stored: `branch` (a local branch holding it), `base`, `in_base` (merged into the base), `release`
  (the first tag holding it); absent when this clone hasn't the commit.
- **History** (a project on sidedb): `atm task details --json` adds `history`, `{revisions, more, trimmed}`, the
  task's latest revisions newest first, each `{name, author, at, changed}` (the fields it changed). One writer's
  changes close together can be one revision, so a revision isn't always one command. Absent where the store keeps
  none (the JSON store).
- **The project's `meta`:** `project`, `id`, `description`, `repository` (its web address), `statuses`, `types`,
  `priorities`, `default_priority`, `labels`, `sprints`, `releases`, `components`, `workflow`
  (`{type: direct|pull-request, base, verify, max_rounds, commit_template, trailers}`), `lease_minutes`, `archive`,
  `archived`, `next_id` (before task keys); with task keys `format`, `key`, `key_history` (earlier prefixes) and
  `next_number`.

## Task text
Descriptions, notes and questions render on the dashboard as Markdown with CompMD: tables, task lists, ` ```mermaid `
diagrams, ` ```wireframe ` screen sketches, cards and columns (`atm docs packs`), and the task's
own data as `md.data.task`. A text may start with a frontmatter of its own, as a document does: its packs from the
registry (`md.import`), data from the project's files (paths from the project's root) or the web (`md.data`), and fields
of its own (`md.doc`). The dashboard merges it with its own, so `md.data.task` stays the task; an entry of yours named
`task` is left out. Most texts need none: write one only when the text uses what it names. Link a file of the project
with a relative link from its root (`docs/x.md#routes`, `src/app.ts#L40`), and a requirement or a place in a document
with a text fragment (`docs/x.md#:~:text=SR%2D2.1`, with `-`, `,` and `&` in the text as `%2D`, `%2C`, `%26`); the
dashboard opens them in its document viewer. A path of the project written in inline code or as a link's target, inline
or in a reference's definition (not in a fenced code block), counts among the task's files: `atm task details` lists
it after its `files`, and atm suggests components and tells whose a file is in a review by it; `--json`'s `files`
stays the list as written.
