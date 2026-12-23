+++
id = "01a2a0e2-1e5d-731a-8198-94e2319b8659"
number = 536
title = "Stores b: tolerant reads inside jsongit"
status = "approved"
tasks = ["ATM-1180"]
author = "claude:1e915263"
reviewers = []
baseline = "84bd84f1a824485046df4dde1ca477878c55d10b"
created = 2026-12-23T03:11:43Z
updated = 2026-12-23T03:13:47Z
+++

Tolerance is now the JSON-in-git store's own business: no `tolerant` flag is passed to open a store, a project or a scheme any more.

**What changed**
- `JsonGitStore` reads its files strictly first. When that refuses them, it falls back to reading them as far as they can be read, and what is wrong goes into `Store::problems`. If that read finds nothing wrong, the strict refusal itself becomes the problem, so a refusal is never silent. A file that can't be read at all is still an error. Writes still read strictly under the lock, so a write to a malformed file is refused and writes nothing.
- The `tolerant` argument is gone from all of these:
  - `JsonGitStore::open` (along with `JsonGitStore::tolerant`)
  - `open_store`
  - `Project::open`
  - `ProjectScheme::open` and `ProjectSchemes::open`
  - `AtmRuntime::open_project` and `ProjectRuntime::open_project`
  - `Workspace::project_tolerant` and `Member::project_tolerant` (both merged into `project`)
  - `WorkingFolder::open`
- **The CLI keeps "every atm command refuses a malformed file" (T-222 F5, the hostile tests).**
  - `WorkingFolder::project` and `project_as` refuse a project whose store reports a problem. The error is the first problem (the file's first, otherwise the first task's by ID), followed by "; run atm doctor". The vocabulary problems are the strict read's own messages, word for word.
  - `project_with_problems` (which replaces `tolerant_project`) reads the data as it is. It is used by the commands that show broken data: `atm doctor`, `atm db migrate`, `atm task list --derived --tolerant` and `atm project stats`.
- Docs: the tolerant-reads paragraph in `docs/layered-architecture.md`, and the two entries in `docs/security-architecture.md`.

**What to check**
- `crates/atm-db/src/jsongit.rs`: `read`, `read_strictly`, `read_as_far_as_it_can_be`. The snapshot is now always cached after a write.
- `crates/atm-cli/src/commands.rs`: `refused_for_problems` and the split between `project` and `project_with_problems`.
  - One consequence: every CLI command that opens a project now reads its task data in order to check it, including commands that never read tasks before. The JSON-in-git store caches what it read, so commands that do read tasks parse the files only once.
  - A project with no task data is left to the command's own read, which says why.
- Tests:
  - jsongit: a malformed file is read with its problems; a change to it is refused and writes nothing; the refusal is a problem when nothing else is found.
  - CLI: data with problems is refused unless shown, which problem comes first, and data with no problems is worked on.

**Checks run:** Rust tests (3687 pass), clippy, fmt, the CLI suite, and the repository checks (1110 pass).
