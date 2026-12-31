# The multi-project server: routes and formats

**Status:** agreed format for phase 15 (T-165) · **Design:** [the proposal](multi-project-dashboard-proposal.md)

One `atm service` per user serves the dashboard and every registered project. This page fixes what the server answers
and what it stores, so atm-cli (the registry and the server) and the dashboard (which reads them) can be built in
parallel. The e2e `tasksServer` fixture and the dev server (`dashboard/build/dev-data.ts`) implement the same routes.

## 1. Rules for every request

- The server binds to `127.0.0.1` only.
- **Host check.** A request whose `Host` header isn't `localhost:<port>` or `127.0.0.1:<port>` (the server's own port)
  gets `403` with `{"error": "unexpected Host header"}`, whatever the path. This blocks DNS rebinding.
- `GET` and `HEAD`; `POST`, `PATCH`, `PUT` and `DELETE` only on a project's reviews and tasks (§2.9, §2.10), the
  workspaces (§2.8) and the customization (§2.11), from atm's own page. Anything else gets `405` (`OPTIONS` too: no
  CORS preflight is answered).
- Every response has `Cache-Control: no-store`, except a project's logo (§2.3). No CORS headers are sent.
- Error responses are JSON, `{"error": "<what went wrong>"}`, with `Content-Type: application/json`.
- **Conditional requests.** Responses marked *ETag* below carry a strong `ETag`. A request with a matching
  `If-None-Match` gets `304` with no body. The dashboard always sends the last ETag it got.
- **Over corridor** (ATM-1033, [remote access](remote-access-design.md) §5.4): on Linux and macOS, the server of the
  platform's state folder also listens on `~/.local/share/atm/corridor.sock` for the atm app's remote projects. Each
  call there is one of these requests, made as from the server's own page (its Host, `Origin` and session token filled
  in), so every rule here applies to it; its response goes back whole, up to `atm-protocol`'s `MAX_BODY`.

## 2. Routes

| Route | Answer | ETag |
|---|---|---|
| `GET /` and the dashboard's other pages (§2.7) | the dashboard (`text/html`), from the plugin, held in memory since the server started | no |
| `GET /api/projects` | the registered projects with their summaries (§3) | yes |
| `GET /api/search?q=<text>` | the tasks matching a search, in every project (§2.4) | no |
| `GET /p/<id>/claims.json` | that project's live claims, from every worktree (§2.1) | yes |
| `GET /p/<id>/worktrees.json` | that project's git worktrees and their changed tasks (§2.2) | yes |
| `GET /p/<id>/logo` | that project's logo image (§2.3) | yes |
| `GET /api/v1/projects/<id>/tasks` | that project's tasks, each with what atm derives for it (§2.5) | yes |
| `GET /api/v1/projects/<id>/kanban` (and v2's) | the Kanban tab in one answer: its heading and its columns' first pages (§2.5k, ATM-1352) | no |
| `GET /api/v1/projects/<id>/list?by=&group=` (and v2's) | the List tab in one answer: its heading and its groups' first pages as rows (§2.5l, ATM-1352) | no |
| `GET /api/v1/projects/<id>/graph-page` and `…/progress-page` (and v2's) | the Graph and Progress tabs in one answer each: the heading with the graph, or with the release notes and the history (§2.5m, ATM-1352) | no |
| the four routes above with `?since=<cursor>` | a tab's refresh: only what changed since its page, or the whole page when the store can't say (§2.5n, ATM-1354) | no |
| `GET /api/v1/projects/<id>/documents?path=<p>` | a file of that project, for the document viewer (§2.6); `&at=<rev>` as a commit or tree has it | yes (with `at`, only at a full object ID, kept by the browser) |
| `GET /api/v1/projects/<id>/documents` (no `path`; `?q=`) | the project's documents, for the Documents page (§2.6, ATM-765) | yes |
| `GET /api/v1/projects/<id>/files?path=<p>` | an image file of that project, its bytes (§2.6) | yes |
| `GET /api/v1/projects/<id>/reviews?q=&status=&…` | that project's code reviews (§2.9) | no |
| `GET /api/v1/projects/<id>/reviews/<CR>?round=&against=` | a review's page for one view of it (§2.9) | no |
| `GET /api/v1/projects/<id>/reviews/<CR>/files?round=&against=&path=…` (and v2's) | the view's files asked, with their patches: the review page's diffs it nears (§2.9, ATM-1403) | no |
| `GET /api/v1/projects/<id>/reviews/<CR>/changes?since=<version>` (and v2's) | `{review, version}` as soon as the review is at a version other than `since` (at once without one), or 204, no body, after 25 s with no change: the review page's long poll, after which it reads the review again (§2.9, ATM-1358) | no |
| `GET /__atm/whoami` | who this server is (§4) | no |
| `GET /_app/version.json` | `{"version": …}`, the page's own version: SvelteKit's check for a new deployment, which it makes when the tab regains focus (atm's reload offer comes from whoami) | no |
| `GET /api/v2/workspaces` | the workspaces (§2.8) | no |
| `GET /api/v2/workspaces/<w>/projects` | that workspace's projects with their summaries (§3); opens it | yes |
| `GET /api/v2/workspaces/<w>/search?q=<text>` | the tasks matching a search, in its projects (§2.4) | no |
| `GET /api/v2/workspaces/<w>/changes[?project=<p>]` | 204, no body, as soon as the workspace's list or project `<p>` changes, or after 25 s with no change: the page's long poll, after which it reads again (ATM-1213) | no |
| `GET /api/v2/workspaces/<w>/projects/<id>/tasks` | as `api/v1/projects/<id>/tasks`, in that workspace | yes |
| `GET /api/v2/workspaces/<w>/projects/<id>/documents?path=`, `files?path=` | as the v1 file routes (§2.6) | yes |
| `GET /api/v2/workspaces/<w>/projects/<id>/documents` (no `path`; `?q=`) | as v1's documents listing (§2.6) | yes |
| `GET /api/v2/workspaces/<w>/projects/<id>/claims`, `worktrees`, `logo` | as `/p/<id>/claims.json`, `worktrees.json`, `logo` | yes |
| `GET /api/v2/workspaces/<w>/projects/<id>/reviews`, `reviews/<CR>` | as the v1 review routes (§2.9) | no |
| `GET /api/v2/workspaces/<w>/projects/<id>/annotations?path=<p>` | what is behind a file's lines: their tasks, review rounds and comments (§2.6a, ATM-1133); `&at=<commit>`, `&lines=<first>-<last>` | no |
| `POST`, `PATCH`, `PUT` `/api/v2/workspaces/<w>/projects/<id>/reviews/…` | a change to that project's code reviews, from atm's own page (§2.9) | no |
| `POST`, `PATCH`, `PUT` `/api/v2/workspaces/<w>/projects/<id>/tasks…` | a change to that project's tasks, the inbox's items among them, from atm's own page (§2.10) | no |
| `GET /api/v2/workspaces/<w>/projects/<id>/inbox/asked` (and `api/v1/projects/<id>/inbox/asked`) | *Asked of you* (§2.10) | yes |
| `GET /api/v1/customization` | the user's customization: which tabs their pages show (§2.11) | yes, its revision |
| `PUT /api/v1/customization` | the user's customization replaced, from atm's own page, if still at `If-Match` (§2.11) | yes, its new revision |
| anything else | `404` | |

The routes without a workspace (`api/projects`, `api/search`, `api/v1/…`, `/p/…`) are the `default` workspace's
(ADR-003 §5), until the dashboard has moved to the v2 ones (T-457).

- `<id>` is a project id from `/api/projects` (§3.1). An unknown id gets `404` with `{"error": "unknown project"}`.
- Only those names are answered for a project: `claims.json` and `worktrees.json`, computed through atm-lib, and
  `logo`. The task files themselves (`tasks.json`, `tasks-archive.json`) are never served: their tasks come through the
  v1 route (§2.5), read by atm-lib (T-374; before, the server sent the files as stored). There is no other name, no
  directory listing, no path segments after the name; anything else gets `404` with `{"error": "not found"}`.
- A missing project (§3.1 `missing: true`), or one whose task folder atm refuses (a symlink, docs/security-review.md
  F7, F8), answers `404` for all of these.
- An ETag is a hash of what the answer depends on (the store's stamps: its files' sizes and nanosecond mtimes, and the
  query), so two atm changes in the same second are two ETags.
- Query strings are ignored, except `q` on `api/search`, the filters on the v1 route, `path` (and `at`) on the file
  routes, and the reviews' filters and a review's `round` and `against` (§2.9).
- The Projects Overview reads every listed project's tasks and archive (the v1 route, with `?archived=true` for the
  archive, T-355) and `claims.json` while it is shown, conditionally on each refresh (an unchanged answer is `304`),
  for its views across projects: the Agents tab (T-333), the title bar's Activity (T-328) and the Progress tab (T-329).
  There is no route of their own.

### 2.1 `claims.json`: claims from every worktree

The claims of all a clone's worktrees are in one store, in the git common directory (`.git/atm/claims.json`; outside
git, `claims-store.json` in the task folder). The server answers from it, as `{generated_at, claims: [...]}` sorted by
task, so an agent at work in a linked worktree shows on the project's board. Only the claims held now are listed: an
expired lease is left out by atm's clock (ATM-724, the loop's rule), so the dashboard doesn't judge leases by the
browser's. Its ETag changes with the store and with which claims are held, so a lease running out is a new version.
Before the first claim there is no store yet, and the answer is an empty list.

### 2.2 `worktrees.json`: the project's git worktrees

```json
{
  "generated_at": "2026-10-26T04:30:00Z",
  "worktrees": [
    { "path": "/Users/me/workplace/agentic-task-manager", "branch": "main", "main": true },
    {
      "path": "/Users/me/workplace/atm-agent-2",
      "branch": "agent-2",
      "main": false,
      "tasks": [
        {
          "task": { "id": "T-179", "status": "in_progress", "...": "the task as that worktree's tasks.json has it" },
          "derived": { "kind": "active", "ready": false, "waiting_for": [], "...": "as the v1 tasks route's (§2.5)" }
        }
      ]
    }
  ]
}
```

- The worktrees are those `git worktree list` shows, main first, read from the git directory (`.git/HEAD`,
  `.git/worktrees/*/gitdir` and `HEAD`). A linked worktree whose folder is gone is left out. `branch` is the checked-out
  branch, the short SHA of a detached HEAD, or `null`. Outside git the list is empty.
- Each linked worktree lists the tasks of its own `tasks.json` that differ from the main worktree's copy, or that only
  it has; the main worktree's tasks are `tasks.json` itself. A task blocked or in review there but already decided in
  another worktree (the claims store's `resolved`) is left out: that copy is stale until atm runs there next.
- Each is a view, `{task, derived}`, like the v1 tasks route's (`TaskView`, §2.5): the derived values worked out on
  that worktree's own data, as `atm loop next` there would (a dependency done in another worktree counts once the branches
  merge; T-387). The dashboard takes them as they are and applies no rule of its own to a copy.
- The ETag changes when a worktree is added or removed, switches branch, its `tasks.json` changes, or the claims
  store does.
- Each linked worktree also says which tasks the board shows from it, `shown` (IDs, ATM-724): a task's copy that
  got further than every other, by the merge driver's ranking (atm-common's `Progress`: to do; then active, blocked or in review;
  then done or skipped), the first listed on a tie, the main worktree's first; a task only linked worktrees have, from
  the first of them. The dashboard shows all of them on one board as `shown` says, with that worktree's branch on its
  card, and ranks nothing itself: from the tasks route's answer below, merged by atm (ATM-1218: the page no longer
  reads this file).
- The v1 tasks route and the tally (§2.5) serve the project's tasks merged so already (ATM-1242, API 4.1): each
  shown copy in place of the main worktree's, those only linked worktrees have after the rest, each with the branch
  it is from (its path when detached or unknown) in `derived.from_worktree`; filtered, grouped, ordered, counted and
  paged as the main worktree's tasks are. The archive and the inbox's items are not merged.

### 2.3 `logo`: the project's logo

- **Which file.** `meta.logo` in the project's `tasks.json`: a path relative to the project root, set with
  `atm project logo set <path>` (and removed with `atm project logo unset`). Without it, the first usable file of `logo.svg`,
  `logo.png`, `.github/logo.*`, `public/favicon.*`, `assets/logo.*` (each `.*` tried as `.svg`, `.png`, `.webp`,
  `.ico`). A `meta.logo` that is unusable means no logo: nothing is searched for then.
- **Usable** means an SVG, PNG, WebP or ICO file (by its extension), inside the project folder once symbolic links are
  followed, and at most 512 KB. `atm project logo set` refuses anything else; the server answers `404` with
  `{"error": "no logo"}` for a project without a usable logo.
- `Content-Type` is the image type (`image/svg+xml`, `image/png`, `image/webp`, `image/x-icon`). Unlike the other
  routes it has `Cache-Control: no-cache`: the browser may keep it but asks again, and gets `304` while it is unchanged
  (the ETag is the file's size and mtime). It also has `Content-Security-Policy: default-src 'none';
  style-src 'unsafe-inline'; sandbox` and `X-Content-Type-Options: nosniff`, so an SVG opened on its own never runs a
  script.

### 2.4 `api/search`: tasks across projects

For the All projects board's search box (T-258): `{ "<project id>": ["T-001", ...] }`, the IDs (in file order) of
each project's `tasks.json` tasks, not the archive's, in which every word of `q` appears, case-insensitively, as the
dashboard's own search finds them: in the ID, name, description, type, labels or note texts, or the project's name
(so a project's name finds all its tasks). Projects without a match are left out; an empty `q` gives `{}`.

Only the first 200 characters of `q` count, and at most 200 IDs come back per project. Like every route it is
read-only and answers only on loopback with a matching Host (§1); other parameters are ignored. The Vite dev server
answers the same.

### 2.5 `api/v1/projects/<id>/tasks`: tasks with what atm derives

The first of the v1 routes (docs/layered-architecture.md §6.2), answered by atm-lib (`task_views`): the dashboard
takes atm's rules from here instead of applying them itself. `{ "generated_at", "tasks": [{ "task", "derived" }] }`,
typed by `api.schema.json` (`TaskViewList`, generated into `dashboard/src/lib/generated/types.ts`): `task` as stored,
`derived` with its `kind`, `ready`, `waiting_for` (a to-do task's unfinished dependencies), `waiting_on` (a blocked
task's), `priority` (or the default), `effective_review`, `effective_release`, `stage` (a done task's: `done`,
`in_pr`, `merged`) and `archived`; what doesn't apply is left out.

- **Its links and how it ended** (ATM-719): `resolution` (a finished task's, the default filled in: `done`, or
  `wont_do` for a skipped one), `required_by`, `related_by` and `duplicated_by` (the working tasks pointing at it, for
  an archived task too; `related_by` leaves out those in its own `related`), and `in_closed_sprint` (an unfinished
  task left in a closed sprint, which the loop never takes). Every task the dashboard has comes with them, archived
  ones and a worktree's copies too, so it works none of them out. `linked` (ATM-1239): each task of the project it
  links (its dependencies, the tasks depending on it, those related to it either way, the one it duplicates, those
  duplicating it), once, in that order, as `TaskLink`: its `id`, `key`, `name`, `status`, `kind` and whether it is
  `archived`; one that is in neither the working tasks nor the archive is left out, another project's is in
  `derived.foreign`. So a card or the details show a task's links with no other task loaded.
- **Where its work is** (ATM-1165, ADR-017 §2): `commit_location`, its recorded commit placed by git's refs as they are
  now: `branch` (a local branch holding it), `base` and `in_base` (merged into the base branch, locally or as `origin`
  has it), `release` (the first tag holding it). Derived, never stored; read for all the listed tasks at once (three
  `git name-rev` runs, whatever their number). Absent without a commit, or for one this clone doesn't have.
- **Where it is shown from** (ATM-1242, API 4.1): `from_worktree`, the branch (or path) of the linked worktree whose
  copy of it got furthest, as §2.2's `shown` says, on the tasks route's and the tally's merged tasks; absent for a task
  shown from the main worktree. The card's and the details' branch chip shows it.

- **Its code reviews' statuses** (ATM-621): a task with code reviews (`code_reviews`) has `derived.review_statuses`,
  by review ID: each review's status (`draft`, `waiting`, `live`, `changes_requested`, `approved`, `closed`), or
  `unreadable` for one atm can't read (ATM-617). They're read from the project's reviews once for all the views. A
  review this working copy doesn't have is left out. The tasks' `ETag` already moves with the reviews' files
  (ATM-606), so a decision shows on the next refresh. The task cards' and the details' review badges show them.

- **Who it waits on** (ATM-717, atm-lib's `waiting`, one rule for every front end and the summary's needs-you count;
  docs/dashboard-derived-state.md):
  - `derived.waiting` `{ on, since?, questions? }`: `on` is
    - `reviewer` while its review waits (since the request);
    - `agent` once approved or sent back (since the decision), or blocked on an agent;
    - `user` when blocked on them, rejected, or to do together;
    - `dependencies` when to do and not ready;
    - `unknown` when blocked by hand.

    Absent when it waits on nobody.
  - `derived.needs_you`: `review`, `blocked` or `together`, or absent.
  - `derived.agent_work`: whether agent work is left on it. An approved or sent-back task's is.
  - `derived.review` `{ id, ref, status? }`: the code review it waits on. That is the latest one still open, else the
    latest, never simply the latest link. A review this working copy doesn't have (another branch's) comes without
    its `status`.

  The cards' waiting line, the needs-you chips, the forecast, the burndown, the component table and the "waiting on
  you" time read these, and work none of it out.

- **The vocabulary** (ATM-718, atm-lib's `vocabulary`): the response's `vocabulary` (`ProjectVocabulary`) is the
  project's vocabulary as atm resolved it:
  - `statuses` `{ id, label, kind }`, `types` and `priorities` `{ id, label }` (most urgent first), `default_priority`;
  - `labels` (`meta.labels`, each with its text);
  - `components` `{ id, label, paths, review? }`;
  - `workflow` (with its defaults filled in, or null);
  - `review` (the project's review mode).

  The dashboard reads it, and each task's `derived.kind`, instead of parsing `meta`. A list a tolerant read can't use
  is its default here (below).

- **The sprints and releases** (ATM-720; atm-lib's `sprints::sprint_views` and `releases::release_views`), served on
  routes of their own since API 5.0 (ATM-1256, §2.5j; it took them out of this response, so the major moved), so a
  page of tasks reads none of the others for them; an atm before 5.0 serves them in this response:
  - `sprints` is `{ sprints, backlog }`: every sprint in the project's order, closed ones
    too, with its stored fields and its figures over the working tasks and the archive:
    - `done`, `total` and `percent`: the summary's one rule, done of the tasks but the skipped, 100 with none;
    - `added`, `carried` and `review_pending`;
    - `days_left` and `due_end`: the days to its due date by the project's day (today, local, by atm's clock) and when
      it has passed, while it is open.

    `backlog` is the unfinished tasks in no sprint, as `atm sprint list` counts them. A task's phase from before
    sprints puts it in no sprint, until `atm db migrate` makes the phases sprints (API 6.0, ATM-1340).
  - `releases` lists every release, archived ones too, with its `sprints`, its tasks by stage (`total`,
    `done`, `in_pr`, `merged`) and its `notes` (`{ groups, open }`, as `atm release notes` drafts them, with task keys).
  - Each task's `derived.sprint` is the sprint it is in, and `derived.carried` how many sprints it was carried through
    before it.
  - The summary's sprints (`recent_sprints`, `active_sprint`) carry `days_left` and `due_end` by the same rule.

  The scope bar, the overview's card and Progress tab, the burndown, the velocity, the Project tab's counts and the
  release view read these, and count none of it.

- **Its work** (ATM-721; atm-lib's `work`): `derived.work` `{ minutes, live, spans: [{ from, to, by? }] }`. That is every
  attempt (`attempts`) and its current one, less its review rounds and blocks, by one rule; `live` while an agent is at
  it. The summary's agent time is made of the same spans. The cards' "took", the details' duration, the Agents tab's
  bars, the time per task, the cycle times, the forecast's pace and the time-use split read it. "Done with you" is
  `with: user` alone; `atm db migrate` moved the old `interactive` label to it, once.

- **Other projects' tasks** (T-549, ADR-007 §7): a task that names another project's task (`<project id>:<UUID>` in
  `dependencies`, `related` or `duplicate_of`) has `derived.foreign`, by reference (`ForeignTask`): `{ project,
  found }`, and when found, the project's `project_name` and `places` (`[{ workspace, project }]`, where it is
  registered, for a link to its page), and the task's `name`, `status`, `kind` (done when archived), `archived`, and
  in a project with task keys its `key`, `key_final` and `ambiguous` (another registered project uses the same key:
  show the UUID instead, ADR-007 §8). Not found, `reason`: `unregistered` (no registered project has that ID, or its folder is
  gone) or `missing` (the project has no such task; its name and places then too). Read from the registered projects
  only, read only (docs/security-architecture.md). The app's `project_tasks` and `atm task list --derived` answer the
  same. The ETag also follows the task data of the projects this project's tasks name (T-554), so a poll sees their
  changes (below).

- **A malformed task file is shown, not refused** (T-377): the route reads it tolerantly, as far as it can be read,
  where every `atm` command refuses it (`atm task list --derived --tolerant` prints the same). An entry that isn't a task
  is left out; a task with an ID atm doesn't allow is kept, one whose `dependencies` aren't a list of IDs with the IDs
  that can be read; a vocabulary `meta` can't use falls back to its default (left out of the `meta` sent). Each
  problem is said, in `atm doctor`'s words: a task's in its `derived.problems` (it isn't `ready` then), the file's in
  the response's `problems`. The dashboard shows a notice and each task's problems in its details. A file that isn't
  a task file at all still gets an error.
- **The archive** (T-372): `?archived=true` gives the archive's tasks, as views; the dashboard loads its archive from
  here, no longer from `tasks-archive.json` (a project without one: `404`, an empty archive). Without it, the response
  carries `archive_hint` when atm suggests archiving (its `bytes`, `finished`, `archivable`, `auto` and `text`, as
  `atm project status --json` has it): the dashboard's footer notice.
- **Filters**, as the page's filters and `atm task list` take them (ATM-1234): the groups `sprint`, `release`,
  `component`, `type`, `status`, `priority`, `stage` (`done`, `in_pr`, `merged`), `label` and `agent`, each repeatable
  (`?status=todo&status=blocked`) and keeping a task with any of its values, every group together (a task's release
  and priority its effective ones; an empty value none; a task's sprint as `derived.sprint` says it, a project not
  migrated to sprints filtered by the sprints its phases make, `Phase 1`…: ATM-1240); `backlog` adds the tasks in no
  sprint (or one the project doesn't have) to the `sprint` group; the flags `backlog`, `ready`, `blocked`, `in_pr`,
  `with_user`, `question_for_you` (ATM-1240: to do, an open issue in its conversation, left by no other project: the
  inbox's Waiting on you) and `archived` (`true` or `1`); `only` (repeatable, ATM-1235), the tasks these name, each by its ID or any reference people use
  (ATM-1239: a key, an earlier key, an alias), one naming no task keeping none (the List asks for the task whose key
  the search box holds whole, as the search can't find a key); `search`, a search as `atm task list --search` takes it (ATM-1166, ATM-1214: words of
  the names, descriptions, labels and notes' texts (ATM-1229: a list one text, a phrase within one entry), `word*`, quotes, `OR`, `NOT`), answered from sidedb's full-text index on a project on
  sidedb and by the same syntax in memory on files; the dashboard's search box asks it. Other parameters are ignored.
  A filter naming no such sprint or release, or a text that isn't a search, gets `400` with what is wrong.
- **A page** (ATM-1220): `sort` (`key`, by number, before task keys by ID read as a prefix and a number; `phase`
  (ATM-1240: the board's other columns), by the phase a task named before sprints, one without last, then by key;
  `recently_updated` or `recently_created`, newest first, a task
  without the time last; ATM-1237's for the List and the board: `priority`, the most urgent effective priority first,
  then by number; `ready_first`, the ready tasks first, then by priority and number; `recently_started` and
  `recently_completed`, newest first), `offset` (how many to skip) and `limit` (0 to 1,000; 0, API 4.2, ATM-1218: no
  task, what comes with them and their count alone, which a project's page loads, its views asking for their own
  pages; an atm on an older API, refusing it, is asked the whole answer) cut what the filters keep,
  and the answer's `total` counts it before the cut: a filter's "12 tasks match"; its `kinds` (ATM-1237) counts those
  tasks by the kind of their status (`todo`, `active`, `review`, `blocked`, `done`, `skipped`): a list group's "3 of 8
  done". In the `label` and `component` groups `:none` keeps the tasks with none (the List's No label and No component
  groups). Without them, every match in the store's
  order, as before. Cut in atm-lib after the filters, on both stores, so only the page's tasks are worked out; a
  project on sidedb still reads its tasks whole when it opens (paging from the database is a follow-up). An order atm
  doesn't know, an offset that isn't a count or a limit out of range gets `400`. Each page is its own `ETag`.
  The List asks this way (ATM-1235, `lib/tasks/list-source.svelte.ts`): the tally with its filters says its groups
  and their counts (§2.5d's facets), and each group asks for its own pages of 50 (its value in place of the filter's:
  a sprint or `backlog`, a label or component or `:none`), more as its end scrolls into view; with Include archived,
  the archive's pages after the working ones. The board too (ATM-1236): each column asks for its statuses (in place of
  the status filter's; none when that filter leaves it empty) in its order (`ready_first`, `recently_started`,
  `recently_completed`, else `phase`), its count the answer's `total`, its tasks as cards (`fields=card`, ATM-1360:
  each view without its description, files, requirements, use cases, sprint history, linked tasks and work, its notes
  only the latest review note, which its details ask for whole; any other `fields` gets `400`); grouped by sprint, each lane's columns with the
  lane's sprint, asked once the lane is on screen. The Inbox page's board and list ask the same way with
  `collection=inbox`, and its Waiting on you with `question_for_you` (ATM-1240). A remote project's are asked of its
  machine through the app's `remote_request`, the same queries on its v2 route (ATM-1241), once atm there said a
  change API that fits the page's; before it says, nothing is asked, and of an older or newer one the board and the
  list say that the machine's atm (or the app) needs an update (ATM-1243).
- **The collection** (ATM-1172): `?collection=inbox` gives the inbox's items as task views (the Inbox page's board
  and list), `tasks` (the default) the project's tasks; any other name gets `400`. The answer says its `collection`
  and the `features` its policy turns on (`claims`, `sprints`, `reviews`, `types_and_priorities`; none for the
  inbox), which the dashboard's cards and details follow, and an item's view the tasks made from it
  (`derived.made_into`). Its ETag follows the inbox too.
- **The archive** (ATM-1216): the answer's `archive` says whether the project's store keeps one, `kept` or
  `not_needed` (a project on sidedb: finished tasks stay, ATM-1083). The dashboard shows the archive's count, toggle
  and history only where one is kept, whatever a project moved to sidedb still has in `meta.archived`.
- The ETag changes with the project's `tasks.json`, its archive, the query, its working copies' task data and, with
  a linked one, the claims (ATM-1238: a task is shown from the linked copy where it got furthest, unless the claims
  say it was decided elsewhere, ATM-1242), and the task data of the other projects its tasks name in `dependencies`, `related` or `duplicate_of`, the archive's too (T-554,
  [the freshness design](cross-project-freshness-design.md) §5.3 D): a poll sees another project's change that shows
  here, and still gets a `304` for a change in a project it doesn't name. Which projects it names is worked out once
  per stamp of its own data. A `tasks.json` over the size limit gets `413`, as the raw file does; an unknown project
  `404`.

### 2.5a `api/v1/projects/<id>/stats`: stats, progress and the forecast

atm-lib's `stats::project_stats` (ATM-722, docs/dashboard-derived-state.md group F): what the Progress tab, the Progress
widget and the Project tab show, by atm's rules, so the dashboard draws them and works none of them out. The query:
`tasks` a slice (IDs or keys, comma-separated or repeated; none, the whole project) and `from`, `to` a period (ms since
1970; a `to` before `from` is `400`). The answer (atm-lib's `ProjectStats`, in the generated `api.ts`), times in ms:

- of the slice: `progress` (`overall`, `archived`, `by_status`, `by_type`, `by_sprint`, archived tasks counted as what
  they are), `forecast` (`pace`, `sprints` in the loop's order with their counts and estimates, the whole project's
  estimates on a slice's rows, and `next`, the row the loop works on next) and `time_use` (working, waiting on you,
  idle, agent time, over the period);
- of the whole project: `stats` (its numbers), `histogram` (the time per done task) and `actors` (people and agents).

Never cached (no `ETag`): the figures run to now. The app's command is `project_stats`; the CLI's `atm project stats`,
and `atm project status` prints the forecast.

### 2.5b `…/timeline`: what happened in a window, and what is planned in it (ATM-816)

atm-lib's `timeline` (docs/timeline-design.md §2, §4): one read, so the page never reads every task, review and inbox
item itself. `from` and `to`: a date (`2026-11-01`, its day's start; for `to`, its last second) or a time (ISO 8601);
without `to`, now; without `from`, the 30 days before `to`; a window that ends before it starts, or a date that isn't
one, is `400`.

| Route | Query | Answer |
|---|---|---|
| `GET api/v2/workspaces/<w>/projects/<p>/timeline` (and `api/v1/projects/<p>/timeline`) | `from`, `to`, `bucket` (`day` or `week`) | `{from, to, bucket, sprints, releases, tasks, reviews, inbox}`: sprints overlapping the window (one going runs to now; a planned one only with dates), releases made or planned in it, tasks started and done (the archive's too; with a bucket, `{start, started, done}` per bucket), reviews open in it with their rounds and decision, inbox items added and decided |
| `GET api/v2/workspaces/<w>/timeline` (and `api/timeline`, the default workspace's) | `from`, `to` (no bucket: `400`) | All projects': `{from, to, projects: [{id, name, sprints, releases}]}`, each listed project's (its key, else its name), a missing or unreadable one left out |

Read only, with an `ETag` (`304` while unchanged). *Now* is to the minute, so a sprint or review still going moves the
answer once a minute, not on every poll. The app's commands are `project_timeline` and `timeline`; the CLI's
`atm project timeline [--from --to --bucket] [--json]`, a plain list, oldest first.

### 2.5c `…/sync`: how the project's syncing has gone (ATM-1215)

atm-lib's `sync_line::sync_answer`, for the page's sync line: `GET api/v2/workspaces/<w>/projects/<p>/sync` (and
`api/v1/projects/<p>/sync`), no query. The answer is `{sync}` (atm-lib's `SyncAnswer`): `null` for a store that doesn't
sync (files, shared through git), else atm-common's `SyncStatus`, from sidedb's record of its replica's syncing:

- `state`: `synced`, `never_synced`, or, when the last failure is later than the last success (or there is a failure
  and no success), the kind sidedb gives it (ATM-1381): `offline` (the remote couldn't be reached), `refused` (it
  answered and won't hold the data, ATM-1372) or `failing` (any other failure);
- `last_success` and `last_failure` (`{at, message}`, the message as sidedb gives it), times in ISO 8601, to the second;
- `writes`: `waiting` while changes made here haven't gone out, else `empty` (sidedb says whether, not how many).

Never cached (no `ETag`): it moves with every sync, which changes no task, so the page reads it on each load, which the
long poll brings at least every 25 s. The app's command is `project_sync`; the app's page reads it when a change comes.
A sync that fails, and the next that works, are told as a change is (ATM-1228, sidedb 0.5's feed, SDB-IN-12): the long
poll answers and the app's subscription fires, once for a failure however long it lasts and once when it ends, so the
line moves at once.

### 2.5d `…/tally`: the tasks counted, and the values each filter offers (ATM-1221)

atm-lib's `tally::task_tallies`, for the page's header, scope bar and filters, which no longer count the loaded tasks:
`GET api/v2/workspaces/<w>/projects/<p>/tally` (and `api/v1/projects/<p>/tally`); `?collection=inbox` tallies the
inbox's items, as the tasks route's `collection` (any other name: `400`). The answer (`TaskTallies`) is `{working,
archived}`, the working tasks' tally and the archive's (empty where no archive is kept), each a `TaskTally`:

- `tasks`: how many;
- `sprints`: each sprint holding some (`sprint` its ID, by name; `null` the backlog, last) with its `tasks`, its
  `open_in_closed` (open tasks left in a sprint that closed: the scope bar's leftovers) and its `kinds` (`todo`,
  `active`, `review`, `blocked`, `done`, `skipped`; a status without a kind counts as `todo`);
- `values`: the values each filter can choose (`release`, `component`, `type`, `status`, `priority`, `label`, `agent`,
  `stage`), each once, sorted by name, as each task's view says them (its effective release and priority, who worked on
  it, its stage), each a `{value, tasks}`: the value and how many tasks have it (ATM-1230: the project tab's counts).
  The page orders and labels them by the vocabulary, and checks a link's or a saved view's filters against them;
- `resolutions`: the finished tasks counted by resolution (`{value, tasks}`, in the order first met: ATM-1230, the
  progress widget's "ended without being done");
- `first_created`: when its first task was created (ATM-1225: where the timeline's All starts), left out without one;
- `problems`: how many problems a tolerant read found in its tasks (T-377: the status bar's count, with the file's own);
- `facets` (ATM-1234): the tasks route's filters, given in the same query (§2.5; `archived` and the page left out, as
  each list is tallied whole), counted group by group: for `sprint`, `release`, `component`, `type`, `status`,
  `priority`, `stage`, `label` and `agent`, `{tasks, values, none}`, how many tasks the other groups (and the search
  and the flags) keep, each of the group's values among them (`{value, tasks}`, sorted), and how many of them have no
  value in it (ATM-1237: No label, No component; the sprint's, the backlog); and `matching`, how many tasks every group
  keeps (the filters' "N of M tasks"). Without filters each facet counts the whole list. A filter naming no such sprint or release: `400`.

Worked out in atm-lib from the views, on both stores (from the database on sidedb: ATM-1223). Never cached, as the
stats aren't; the page asks with each load of the tasks, and waits for it, so a view is checked against it. Task data
over the size limit: `413`. The app's command is `project_tally`, with the `filters` `project_tasks` takes (their
`collection` the list tallied). What needs the user comes
from the project's summary (`needs_you_tasks`, §3.2), not from here.

### 2.5e `…/tasks/<key>`: one task, for the details (ATM-1222)

atm-lib's `task_detail::task_detail`, for the details panel and a task's page, which no longer look their task up among
the loaded tasks: `GET api/v2/workspaces/<w>/projects/<p>/tasks/<key>` (and `api/v1/projects/<p>/tasks/<key>`), the key
any reference people use (a key, an earlier key, an alias, the UUID; an ID before task keys). `?collection=inbox` reads
an inbox item, as the tasks route's `collection` (any other name: `400`). The answer is the task's view as the tasks
route serves it (`{task, derived}`, API 4.0: `{task, linked}` before), from the working tasks or else the archive
(`derived.archived`). The tasks it links are its view's `derived.linked` (ATM-1239), as every view carries them.

A key that names no task of the collection: `404`. Task data over the size limit: `413`. The page asks again with each
change atm tells of, sending back the answer's `ETag` (ATM-1474: a hash of the answer itself, so whatever the view
shows moves it, a merge, a tag or a review's status too): `304` when nothing changed, and the page shows what it had. The app's command is `project_task`
(`key`, `collection` optional).

**`…/tasks/<key>/changes`** (API 4.3, ATM-1246): a working task's history and undo for its details, atm-lib's
`undo::task_changes`: `{history, undo, redo}`, `history` its latest revisions newest first (`{revisions, more,
trimmed}`, each `{name, author, at, changed}`; `null` where the store keeps none: only the sidedb store does), `undo` and
`redo` the change an undo or a redo would take back or make again now (`{kind: "edit"}` or `{kind: "status", command}`;
`null` for none). `?limit=` 1 to 100 (10 by default; any other: `400`), `?collection=` as above. A key of no working task:
`404`. Never cached. The app's command is `task_changes` (`key`, `collection` and `limit` optional).

### 2.5f `…/graph`: the tasks as the dependency graph draws them (ATM-1224)

atm-lib's `task_graph::task_graph`, for the Graph tab, which no longer draws the tasks loaded into the page:
`GET api/v2/workspaces/<w>/projects/<p>/graph` (and `api/v1/projects/<p>/graph`), no query. The answer (`TaskGraph`) is
`{working, archived}`, the working tasks' nodes and the archive's (none where no archive is kept), each a `GraphNode`:
what the graph and the page's filters and search read of the task's view, and nothing of its text (no description,
notes, conversation or history):

- `id`, `key`, `name`, `type`, `status` and its `kind`;
- `priority` (its effective one), `sprint`, `release` (its own, else its sprint's), `stage`, `labels`, `components`
  and `agent` (who worked on it), which the filters read;
- `dependencies`: the IDs of the tasks of this project it depends on, the graph's edges (another project's aren't
  drawn).

The page runs its search and filters on the nodes as on tasks, and shows the archive's with "Include archived". Never
cached, as the tally isn't; the page asks again with each change while the graph is shown. Task data over the size
limit: `413`. The app's command is `project_graph`.

### 2.5g `…/work`: the agents' work as the Agents tab draws it (ATM-1231)

atm-lib's `agent_work::agent_work`, for a project's Agents tab, which no longer draws the tasks loaded into the page:
`GET api/v2/workspaces/<w>/projects/<p>/work` (and `api/v1/projects/<p>/work`), no query. The answer (`AgentWork`) is
`{working, archived}`, each task that holds work (ATM-721: every attempt and round, a task never started holds none),
the working tasks' and the archive's (none where no archive is kept), each a `WorkNode`: its graph node (§2.5f), with

- `work`: its work as the task views serve it (`{minutes, live, spans}`, each span `{from, to, by?}`);
- `completed_by`: who finished it, left out when no one did (a reviewer's approval marks its bar).

The page runs its search and filters on them as on tasks, grays out the bars of those they leave out, shows the
archive's with "Include archived", and takes who works on a task now from the live claims. Never cached, as the graph
isn't; the page asks again with each change while the tab is shown. Task data over the size limit: `413`. The app's
command is `project_work`. The overview's Agents tab, of every project, reads its projects as before.

### 2.5i `…/history`: the tasks as the progress tab and the activity chart read them (ATM-1232)

atm-lib's `task_history::task_history`, for the Progress tab and a project's Activity pill and deep dive, which no
longer read the tasks loaded into the page or its archive: `GET api/v2/workspaces/<w>/projects/<p>/history` (and
`api/v1/projects/<p>/history`), no query. The answer (`TaskHistory`) is `{working, archived}`, each a `HistoryNode`: its
graph node (§2.5f), with `created_at`, `updated_at`, `started_at`, `review_requested_at`, `blocked_at`,
`completed_at`, `skipped_at`, `waiting_on`, `with_user`, `completed_by`, `resolution`, `agent_work` (whether agent work
is left on it, where the burndown's forecast ends), its `work` and its review
`reviews` and `blocks` (each `{from, to, by?}`), what it has of them; nothing of its text. The page runs its charts,
search and filters on them as on tasks (the archive's count: progress is history). Never cached; asked again with each
change while shown. Task data over the size limit: `413`. The app's command is `project_history`.

### 2.5j `…/sprints` and `…/releases`: the sprints and releases with their figures (ATM-1256)

The sprints and releases §2.5 describes, which the tasks route served with every page until API 5.0:
`GET api/v2/workspaces/<w>/projects/<p>/sprints` (and `api/v1/projects/<p>/sprints`), no query, answers
`{generated_at, sprints, backlog}` (`SprintViews`); `…/releases` answers `{generated_at, releases}`
(`ReleaseViews`), each release with its figures and notes. Each has an `ETag` of its own from the working tasks and the
archive: `304` until the task data changes. The page asks for both with the project's load when its task data
changed, so once per data version; from an atm before 5.0, it reads them from the tasks route's answer. `atm task list
--json --all` still prints them beside the tasks. Task data over the size limit: `413`. The app's commands are
`project_sprints` and `project_releases`.

### 2.5k `…/kanban`: the Kanban tab in one answer (ATM-1352)

Everything the Kanban tab shows before anyone scrolls or opens something, made by atm-lib's
`kanban_page::kanban_page` from the reads above, at once: `GET api/v2/workspaces/<w>/projects/<p>/kanban`
(and `api/v1/projects/<p>/kanban`), its query the tasks route's filters as the page's address has them, the Sprint
filter's `:active` (the active sprint, whichever it is; no sprint filter while none is) and `:backlog` (the backlog)
among the sprints. The answer (`KanbanPage`) is `{generated_at, cursor, heading, columns}`:

- `cursor`, where the store's data stood before the page was read (ATM-1354): a refresh asks with it for what changed
  since (§2.5n);
- `heading` (`ProjectHeading`), what the header, the scope bar and the filters show around any tab: `facts` (the
  tasks route's answer with `limit=0`), `sprints` and `releases` (§2.5j, the releases without their `notes`), `claims`,
  `sync` (§2.5c), `tally` (§2.5d, without filters), `facets` (the same with the query's filters) and `stats` (§2.5a,
  the whole project, now, without its `histogram`). The tabs that show the notes (Progress) and the histogram
  (Project) ask their routes when opened;
- `columns`, one per status of the vocabulary the status filter keeps, in its order, then one for the statuses in use
  the vocabulary doesn't name (when any): each `{statuses, tasks, total, kinds}`, the first 50 of the tasks the filters
  keep in that status, in the board's order (to do ready first, in progress the last started, done the last completed,
  the others by number), as the tasks route answers that query. The next pages come from the tasks route.

A sprint or release the project doesn't have, or a filter that can't be read: `400`. Never cached, as the stats
aren't. Task data over the size limit: `413`.

### 2.5l `…/list`: the List tab in one answer (ATM-1352)

The List's groups' first pages, made by atm-lib's `list_page::list_page`: `GET
api/v2/workspaces/<w>/projects/<p>/list` (and `api/v1/projects/<p>/list`; in the app, the `project_list` command), its
query the tasks route's filters and sort as the List asks them (the Sprint filter's `:active` and `:backlog` taken as
the kanban route takes them), with `by`, what the List groups by (`sprint`, the default, `label`, `component` or
`none`), and `group`, repeated, the keys of the groups wanted (every group when none is named). The answer (`ListPage`)
is `{generated_at, cursor, heading, groups}`:

- `cursor` and `heading`, the kanban route's (§2.5k);
- `groups`, one per value of the grouping among the tasks the filters keep (by sprint each sprint in use, then
  `:backlog`; by label or component each in use, then `:none` for the tasks with none; ungrouped one, `all`), those
  the grouping's own filter names only, then those `group` names only: each `{key, tasks, total, kinds}`, the first 50
  of the group's tasks in the List's order as the tasks route answers that group's query, each as its row shows it:
  without its files and the sprints it went through, its description cut to its first 400 characters, its notes but
  the latest review request and the latest outcome or handoff. The next pages come from the tasks route.

The List asks for the groups in view together, then in a second request those within a screen of it, so a long
list asks for the rest as they are scrolled near.
An unknown grouping, a sprint or release the project doesn't have, or a filter that can't be read: `400`. Never cached.
Task data over the size limit: `413`.

### 2.5m `…/graph-page` and `…/progress-page`: the Graph and Progress tabs in one answer (ATM-1352)

Made by atm-lib's `tab_pages::graph_page` and `tab_pages::progress_page`: `GET
api/v2/workspaces/<w>/projects/<p>/graph-page` and `…/progress-page` (and their `api/v1/projects/<p>/…`), their query
the kanban route's (§2.5k). The Graph tab's answer (`GraphPage`) is `{generated_at, cursor, heading, graph}`: the
kanban route's cursor and heading and the graph route's answer (§2.5f). The Progress tab's (`ProgressPage`) is
`{generated_at, cursor, heading, history}`: the heading with its releases' notes, which the other tabs' headings leave out, and
the history route's answer (§2.5i). The dashboard asks for its tab's page when the page loads or reloads on that tab, and
the graph and history routes when the tab is opened after. The app has no command for them: it asks the parts, as for
the kanban route. A sprint or release the project doesn't have, or a filter that can't be read: `400`. Never cached.
Task data over the size limit: `413`.

### 2.5n `?since=`: a tab's refresh, only what changed (ATM-1354)

The four tab routes (§2.5k to §2.5m) take `since`, a page's `cursor`, beside their query, and answer, made by atm-lib's
`tab_changes` (`kanban_refresh`, `list_refresh`, `graph_refresh`, `progress_refresh`), one of two answers, tagged by
`answer`:

- `{answer: "page", …}`, the whole page as without `since`, when the store can't say what changed since (the task files'
  store, whose data moved; a cursor of another store, after a conversion; any text that isn't a cursor of its), or
  the project's own record changed (its vocabulary names the columns and the filters);
- `{answer: "changes", generated_at, cursor, heading, …}` otherwise, `cursor` where the store stands now. `heading`
  (`HeadingChanges`) has `claims` and `sync` always, `tally`, `facets` and `stats` when a task changed (`null` when
  none did), `sprints` and `releases` when a task, a sprint or a release changed, and `changed`, the IDs of the tasks
  made, changed or removed since. Then the tab's own part, empty when no task changed:
  - Kanban, `columns`: every column, in its order, each `{statuses, tasks, total, kinds}`, `tasks` its first page when
    a changed task is in its status now and `null` otherwise: the page keeps that column's cards but the changed
    tasks, which left it;
  - List, `groups`: the same by group, `{key, tasks, total, kinds}`, a group's first page when a changed task holds its
    value now;
  - Graph and Progress, `working` and `archived`, the changed tasks' nodes, each put in place of the one with its ID
    (a new one last), and `removed`, the changed tasks neither holds now.

Nothing changed: the claims, the sync line and the cursor, a few hundred bytes. The dashboard keeps each tab's answer
with its cursor and asks with it on a reload of the same project, tab and filters; another project, tab or filters, or
an answer of the whole page, starts again from a page. The Kanban, Graph and Progress tabs refresh this way; the List
refreshes each group apart, as before. The app has no command for the Kanban, Graph and Progress pages, and its
`project_list` reads no `since`: it answers the page, which the dashboard takes as it is.

### 2.5h `…/clashes` and `…/settlements`: the clashes a person settles (ATM-1219)

On a store that syncs (sidedb, its ADR-010), a field two replicas wrote apart that no rule settles (atm's rules settle
the status and the worker; a key clash is renumbered) is a clash, kept on every replica until a person settles it.

`GET api/v2/workspaces/<w>/projects/<p>/clashes` (and `api/v1/projects/<p>/clashes`), no query, atm-lib's
`clashes::project_clashes`: `{clashes}` (`ProjectClashes`), those on its tasks and its inbox's items, each a
`FieldClash`: its `id` (the store's name for it, handed back as it is), its `task` (the task's ID), its `field` (the
field's name in the task's record), the value the merge `kept` for now, and its `sides`, each one's `value` (none: it
unset it), `author` and `at` (by the writer's clock). A value (`ClashValue`) is a text, a number, a flag, or a list or
map of them. None on a store that doesn't sync. Never cached. The app's command is `project_clashes`.

`POST api/v2/workspaces/<w>/projects/<p>/settlements` `{clash, value?}` (`ClashSettlement`), v2's path only, behind the
checks of every change (I11), atm-lib's `clashes::settle` as the user at the machine (an agent's identity is refused):
the field takes `value` (left out: it is unset), on every replica once synced. Answered with the project's clashes left.
A clash that changed or was settled since: `409`, nothing written (the page reads the clashes again). A name that is no
clash's: `400`; a store that keeps none: `404`. The app's command is `settle_clash`.

### 2.6 `documents` and `files`: a project's files for the document viewer

The document viewer's routes (T-392, docs/compmd-viewer-design.md §4), answered by atm-lib (`lib/documents.py`), which
reads the working copy through the version control. `path` is relative to the project's root, `/`-separated.

- `documents?path=` answers `{path, kind, language, text, document, line_offset, lines, bytes, modified_at, tracked,
  commit, submodule}`. `kind` is `markdown`, `code` (with its fence `language`), `image`, `binary` or `text`; `document` is the
  CompMD document the dashboard renders: a Markdown file as it is, code and text in a fence (`line_offset` 1, the
  lines the wrapping adds before the file's first), an image as a Markdown image of its own name, a binary file as a
  line saying so. `text` is the file as it is (`null` for an image or a binary file), `lines` its line count.
  `tracked` and `commit` (the HEAD commit) are `null` outside git. A file in a git submodule (T-408) is judged by the
  submodule's own repository (`tracked`, and whether it is ignored), and `submodule` is `{path, commit, repository}`:
  the submodule's folder, its own HEAD and its origin's web address (`null` when it isn't one); `null` for any other
  file. The ETag is the file's size, mtime and the commit.
- `documents?path=&at=<rev>` (ATM-574) answers the same fields for the file as commit or tree `<rev>` has it: a review
  round's side, which the review's page names (a range's commits, or the tree a working-copy round is rebuilt to from
  its diff). `revision` is the object's SHA, `commit` the commit's (`null` for a tree), `modified_at` and `submodule`
  `null`, `tracked` true. The path's checks are the same, and git's ignore rules are the working copy's; a revision is
  resolved before git sees it, so one that starts with `-` or isn't an object is `400`, one the clone doesn't have, or
  a file it doesn't hold, `404`. At a full object ID (40 or 64 lower-case hex digits) it never changes: the ETag is the
  revision and the path, a 304 needs nothing read, and it is sent with `Cache-Control: private, max-age=31536000,
  immutable`, so the browser keeps it (ATM-587); at any other revision (a name, a short ID), or refused, no ETag and
  `no-store`.
- `files?path=` answers an image's bytes (PNG, JPEG, GIF, WebP, SVG whose bytes match its name) with its type,
  `Cache-Control: no-cache`, `nosniff` and a sandboxing CSP; any other file `403`. The ETag is the size and mtime.
  With `&at=<revision>` (ATM-689: a review's image file, its old and new sides), the image as that commit or tree has
  it, through `documents?…&at=`'s checks and then the image's; kept as `documents?…&at=` is at a full object ID
  (tagged by the revision and the path, `immutable`), neither tagged nor kept at any other revision.
- `documents` without `path` (and without `at`; ATM-765, docs/documents-design.md §5) answers the project's documents,
  for the Documents page: `{documents: [{path, title, bytes, modified_at, tracked}], submodules: [{path,
  checked_out}], more}`. Its Markdown files (`*.md`, `*.markdown`) that git lists, tracked or new (`tracked` false),
  never one git ignores, in `.git` or `.agentic-task-manager`, or reached through a symlink; a submodule's documents
  among them by their path from the project's root; at most 500, `more` saying how many were left out. `?q=` (at most
  200 characters, else `400`) keeps those whose title or path holds it, before the cap. The ETag is what the listing is
  made from (the files git lists, their versions, the commit) and the query; a project outside git has none. Read-only,
  answered by atm-docs' `list_documents` through atm-lib, as the app's `project_documents` command (I27).
- Refused: a malformed path (`..`, absolute, empty parts, a backslash, over 512 characters) `400`; git's or atm's own
  folder (`.git`, `.agentic-task-manager`), an environment file (`.env`, `.env.local`; not `.env.example`), a key file
  (`*.pem`, `id_rsa*`, …) or one git ignores `403` (other hidden files, `.github/` or `.gitignore`, are shown: CR-3); a missing file, or one reached through a
  symlink, `404`; over 1 MB (5 MB for an image) `413`. Each with `{"error": …}`.

### 2.6a `annotations`: what is behind a project's lines (ATM-1133)

ADR-018 §4.8, answered by atm-lib's `annotate_lines` and `annotate_whole_file`, as the user, from the project's git
history, its reviews and the history rewrites recorded beside them; nothing is stored for it. v2 only, read-only.

- `annotations?path=` answers the file at a glance, one blame: `{lines: [{line, origin, owner, reviews, chains}],
  file_chains}`. `origin` is the line's blame origin (`{commit, path, line}`, `null` for a line of the working copy not
  committed yet), `owner` the task that wrote it (`{"Task": "ATM-7"}`, `"Baseline"`, or `{"Unknown": <commit>}`, as the review page has it),
  `reviews` the review rounds that hold its commit (`{review, round}`), `chains` the comment chains on it as it is
  (`{review, chain}`); `file_chains` those on the whole file.
- `&lines=<line>` or `&lines=<first>-<last>` answers those lines in full: `{lines: [{line, origin, owner, history,
  reviews, chains}], tasks, reviews, comments}`, `history` every commit that changed the line, newest first (`{commit,
  owner}`), `reviews` the rounds any of them went through, `chains` those on the line as it is or on an earlier version
  of it (`version`: `{"kind": "current"}` or `{"kind": "earlier", "changed_by": <commit>}`). Beside them, what they
  name, each once, for the page's popups: `tasks` (`{key, name}`, `name` `null` for a task the project hasn't),
  `reviews` (`{review, title}`) and `comments` (`{review, chain, author, excerpt, resolved}`: who started the chain and
  the first line of what they wrote, at most 120 characters). Each line is a walk of its history, so at most 200 lines
  at once: more is `413`.
- `&at=<commit>`: the file as that commit has it, named by its full object ID only (as `documents?at=`); without it,
  the working copy's.
- No file text and no commit message is in the answer: commit IDs, task keys and review and chain references, and
  with `lines` the tasks' names, the reviews' titles and the comments' first lines, as the tasks and review routes
  already serve them (task text: data, shown as text).
- Refused: a malformed `path` (as §2.6) or `at` (not a full object ID), or `lines` that aren't lines (`0`, backwards,
  not numbers) `400`; a project outside git `403`; a file or commit git hasn't, or lines past the file's end, `400` or
  `404` as git answers. Never cached: a comment or a round anywhere changes it.

The CLI's `atm code annotate <path>[:<first>-<last>] [--at <commit>] [--json]` answers the same.

### 2.7 The dashboard's pages

The dashboard's views have addresses (T-429), and the server answers each with the same page, with the same
Content-Security-Policy, as `/`; the page reads its address and shows that view (`dashboard/src/lib/address.ts`,
SvelteKit routes in `dashboard/src/routes/`). The server sends nothing else under these paths: an ID or a tab in one is
text the page reads, never a file it looks up.

| Path | The page shows |
|---|---|
| `/` | the landing page: the overview with two or more projects, the project with one (whose address it then takes) |
| `/projects` | the overview's project cards; `/board`, `/progress`, `/agents`, `/timeline` (each project's sprints and releases over time, ATM-818: the window as a project's Timeline has it, the projects left out as the Board's `?hide=`) and `/reviews` (every project's reviews, ATM-575, narrowed to some projects by `?projects=atm,compmd`, ATM-757) its other tabs; `/list` every project's tasks as a list (the sidebar's Tasks item, ATM-751; its page is ATM-752's) |
| `/projects/<id>` | a project on its Overview (the `project` tab; until ATM-751 its saved tab); `/projects/<id>/<tab>` on a tab (`kanban`, `list`, `graph`, `progress`, `agents`, `project`, `reviews`, and the sidebar's `inbox` and `documents`, ATM-751). The Reviews list's filter and search in the query (ATM-697): `?q=&status=waiting,live&author=&reviewer=&tasks=&branch=` |
| `/all`, and `/projects/<id>` under the zoom shell | in the app with the zoom shell on (ATM-1393, docs/zoom-shell-design.md §2): a project's level, its views as tiles, each saying what is in it; `/all` All projects'. Otherwise `/projects/<id>` is the project's page above, and `/all` All projects' first tab |
| `/all/projects` | All projects' Overview, the tile of its level opens it (ATM-1409); the same page as `/projects` outside the zoom shell, where `/projects` is the workspace's level |
| `/new` | the app's new tab: a chooser of scope and item (docs/sidebar-overhaul-design.md §3, ATM-755) |
| `/settings`, `/settings/<section>` | the Settings page (ATM-964, docs/settings-page-design.md): its sections down the left, the one named on the right (Look without one): `look`, `documents`, `tabs`, `features`, `general`, `about` |
| `/help` | the Help page (ATM-964): Help's headings as topics down the left, `?topic=<slug>` the one shown (the first without it) |
| `/workspaces` | the Workspaces screen (ATM-844, docs/workspaces-sidebar-design.md §5.1): every workspace, `?w=<id>` the one selected (else the one shown), `&add` its Add project… open, `?draft` a new, unsaved workspace. The same page in the app and the browser; its changes are §2.8's |
| `/projects/<id>/reviews/<CR>` | a review's page (ATM-574; its reference letters, digits, `-` and `.`, at most 64) on its Overview, `…/<CR>/diffs` and `…/<CR>/comments` its other sub-tabs (ATM-697), with `?round=&against=&file=` the view and the file gone to and `?comment=c12` a comment in view (never a `#` anchor: the app's `atm://` links carry none), titled by the project's key, the reference and the title. A click opens it in place; ⌘ or Ctrl, or a middle click, in a new tab (ATM-698). In the browser it is a page of its own, without the dashboard's title bar and view tabs; in the app it is in a tab, under the window's title bar and its tabs (ATM-574) |
| `/projects/<id>/tasks/<key>` | a task's own page (ATM-805, docs/tab-focused-layout-design.md §5.3; its key or ID letters, digits, `-` and `.`, at most 64, found as `?task=` finds one: an earlier key, an alias or the ID too): the details panel's content at the page's width, in the project's page, Back returning to where it was opened from. The details panel links to it (*Open as a page*) |
| `/projects/<id>/documents/<path>` | a document's own page (ATM-806, docs/tab-focused-layout-design.md §5.3): the document viewer's parts (the gutter, the contents, find, *Open on GitHub*) at the page's width, in the project's page. The path as `?doc=` writes it: `…/docs/x.md:L40-L45` its lines, `…/docs/x.md%23routes` a heading; its segments never `.` or `..`. The viewer links to it (*Open as a page*); a link to another document from the page opens that one's page |
| `/w/<w>`, `/w/<w>/…` | any of the above in workspace `<w>` (§2.8, T-457): `/w/<w>` its landing page. Without `/w/<w>`, `default`'s; `/` itself opens the workspace opened last |
| `/projects/<id>@<machine>/…` | a remote project's pages, in the app (ATM-1040, docs/remote-projects-design.md §5.3): any of the project pages above, `<id>` its ID on the machine and `<machine>` the machine's ID here (1 to 32 letters, digits and `-`, not starting with `-`), so two copies of one project stay apart. The page writes the `@` as it is (`/projects/1f3a9c2e@build-box/kanban`) and reads `%40` too; `@` appears nowhere else in a page's path, and the server and the app's `atm://` links take it only in this form. A project the workspace doesn't list says so: on a machine the app doesn't list, *No machine “…”* with *Add a machine…*; on one it lists, *Configure Workspaces…* to add it; in the browser, that projects on other machines open in the app |

What is open over a page is in the query: `?task=T-1` a task's details, `?doc=docs/x.md:L40` (or `#heading`, encoded) a
document in the viewer. So are a project's filters and search (ATM-894, `filter-params.ts`), on the pages they apply to
(Overview, Board, List, Dependencies, Progress, Agents), one parameter per value: `?sprint=active` the Sprint filter
(T-323: `active`, `backlog`, a sprint's name, `all`), `release`, `component`, `type`, `status`, `priority`, `stage`,
`label` and `agent` the others (`?status=in_review&status=blocked`), `q` the search. They are the tab's: each tab its
own, Back walks them, a link carries them; a step to another page leaves them behind. Settings and Help are pages
(ATM-964): `/settings` (on Look) and `/settings/<section>` (`look`, `documents`, `tabs` (Header and tabs),
`features`, `general`, `about`; any other section gets `404`), and `/help?topic=<topic>` (a heading of Help, its
slug; the first without one), under `/w/<workspace>/` too; What's new and Connect your agents are dialogs above every tab, in
no address (ATM-697). An older address's `?about` or `?help` is no longer read. The server ignores the query. The paths are atm-api's `pages.rs` (and `PAGE_PATH` in
`dashboard/src/lib/address.ts`): a tab is lowercase letters, nothing deeper than a tab but a review under `reviews`
and its `diffs` or `comments`, a task under `tasks`, and a document's path under `documents`; any other path gets
`404`. An old link from before T-429 (`/#project=<id>&view=list&doc=…`) still opens: the page reads the
old parameters from its hash and moves to the new address.

### 2.8 `api/v2/workspaces`: the workspaces (ADR-003, T-456)

```json
{"generated_at": "2026-11-08T12:00:00Z", "workspaces": [{"id": "work", "projects": 1, "name": "Work", "icon": "💼", "color": "blue"}, {"id": "default", "projects": 3}], "recent": "work"}
```

- `workspaces`: every workspace in the state folder (§5), `default` always there, in the user's order
  (`workspaces/.order.json`, set by `atm workspace move`; until then `default` first and the rest sorted), with how
  many projects it lists and, when set, its `name`, `icon` and `color` (ATM-839, §5.1); `recent`: the one opened last
  (`recent.json`), else `default`.
- **Opening a workspace** is reading its `projects` (`api/projects` for `default`): the server records it as the last
  opened, the one write a read makes (a choice of view, never task data; written only when it changes). The
  dashboard's `/` opens it (T-457), and a switcher next to the project selector lists the workspaces when there is
  more than one. The dashboard reads `default` from the v1 routes and any other workspace from its v2 ones.
- **`GET /api/v2/workspaces/<w>/members`** (ATM-844): a workspace's projects as its file lists them,
  `{members: [{id, name, path, missing, …}], remote: [{machine, machine_name, workspace, all, id, name}]}`, for the
  Workspaces screen, which lists any workspace's projects, its remote ones too (ATM-1053: as its file lists them, by
  machine, reaching no machine). Unlike `…/<w>/projects` it doesn't open the workspace (no `recent.json`) and reads no
  project's tasks beyond whether its task file is there; tagged by the list, so a poll of it unchanged is a `304`. The
  app's `workspace_members` answers the same.
- A workspace's routes answer as the v1 ones do, for its own projects: an unknown workspace gets `404` with
  `{"error": "unknown workspace"}`, an unknown project `{"error": "unknown project"}`. A project's ID is unique within
  a workspace; its logo is at `api/v2/workspaces/<w>/projects/<id>/logo` (in `default`, `p/<id>/logo`).
- The app's commands answer the same (without `generated_at`): `list_workspaces`, `list_projects`, `search`,
  `project_tasks`, `claims`, `worktrees`, `document` (with `at`), `file`, `logo`, `project_reviews` and
  `project_review`, and `subscribe_workspace`, `subscribe_project` and `unsubscribe` for live changes
  (docs/guides/tauri.md); `subscribe_working_copy` (ATM-607) for a live review's page: told when a file of the work
  changes (not in `.git/` or the task folder, not one git ignores), so the page asks again then, not every 2 s.
- **The app writes workspaces** (ATM-840), each the atm-lib call `atm workspace`'s command makes, as the user:
  - `create_workspace(workspace, look)`: `look` is `{name?, icon?, color?}`. It answers
    `{workspace, created: true, name?, icon?, color?}`; a taken ID is `conflict`.
  - `edit_workspace(workspace, edit)`: `edit` is `{name?, icon?, color?, order?: {before?}}`, and an empty value clears
    a field. It answers `{workspace, name?, icon?, color?, order?}`, with `order` the workspaces' order after the move.
  - `delete_workspace(workspace)`: answers `{workspace, deleted: true}`. `default` can't be deleted.
  - `add_workspace_project(workspace, from)`: `from` is `{kind: "known", workspace, project}` (a project atm knows, by
    its ID there) or `{kind: "folder", path}` (an absolute path the user picked or typed). It answers
    `{result, project, damaged}`, or `{result: "no_project", folder}` for a folder with no project yet.
  - `set_up_workspace_project(workspace, path)`: `atm db init`'s work in that folder (the project named after it),
    then added to the workspace and `default`. It answers `{result, project, damaged, set_up}`; a folder that has a
    project is only added.
  - `move_workspace_project(workspace, project, before)` (ATM-904): answers `{workspace, projects}`, its projects’ IDs
    in their order after the move.
  - `remove_workspace_project(workspace, project)`: answers `{removed, damaged}`.
  - `prune_workspace(workspace)`: answers `{removed, damaged}`.
  - `choose_folder()`: the system's folder dialog over the calling window. It answers the folder's path, or `null` when
    the user cancels, and writes nothing.
- **The server writes workspaces too** (ATM-841), for the webapp, through the same atm-lib calls, as the user. Each
  takes the checks of §2.9's changes: the server's own `Origin`, the session token in `X-Atm-Session`, and a JSON body
  of at most 1 MB (a DELETE's is `{}`), read with `deny_unknown_fields`. Each answer is stamped:

  | Method | Route | Body | Answer |
  |---|---|---|---|
  | POST | `/api/v2/workspaces` | `{id, name?, icon?, color?}` | `201 {workspace, created: true, name?, icon?, color?}`; a taken ID is `409` |
  | PATCH | `/api/v2/workspaces/<w>` | `{name?, icon?, color?, order?: {before?}}` | `200 {workspace, name?, icon?, color?, order?}` |
  | DELETE | `/api/v2/workspaces/<w>` | `{}` | `200 {workspace, deleted: true}`; never `default` |
  | POST | `/api/v2/workspaces/<w>/projects` | `{workspace, project}` | `201 {result: "added", project, damaged}`, or `200` when it was there |
  | PATCH | `/api/v2/workspaces/<w>/projects/<p>` | `{before}` (a project ID, or null for last) | `200 {workspace, projects}`, the order after (ATM-904) |
  | DELETE | `/api/v2/workspaces/<w>/projects/<p>` | `{}` | `200 {removed, damaged}` |

  - **No path:** a project joins by its ID in a workspace that lists it, never by a path; a folder is the app's alone.
    The webapp has no route to set a project up, nor to prune.
  - **Refusals:** an unknown workspace or project is `404`, a body that isn't the request `400`, a method a resource
    doesn't take `405`.

### 2.9 A project's code reviews (ATM-572, ATM-574)

**The reads** (ATM-574; docs/code-review-design.md §3.11), read as the user (whose reviews need them), never cached
(a review changes with each comment):

- `GET …/reviews?q=&status=&author=&reviewer=&task=&branch=`: the reviews of every working copy (a review on two
  branches listed once), each one given of the query fitting (`status` repeats; `q` every word in the title, summary
  or a comment, in any case), the latest activity first: `{reviews: [{review: <header>, branch, chains, open,
  needs_you, waiting, waiting_since, ended}], unreadable: [{folder, reference, problem}], you}`. `waiting_since`
  (ATM-610) is its latest round's time, when it began waiting on its reviewers: the unfiltered list groups the reviews
  (what waits for the user first, the longest waiting on top, saying for how long). `ended` (ATM-714) is whether it is
  decided, approved or closed: the groups go by it, not by a list of statuses of the dashboard's own. `unreadable` (ATM-617) lists the project's
  review folders atm can't read (a status a newer atm wrote, a broken header), whatever the query: the Reviews tab
  shows each as a row saying why. `status=open` is every review not decided yet (draft, waiting, live, changes_requested; ATM-613), `status=waiting`
  the status waiting on the reviewers (`open` before 0.41.0). A review needs the user when it is waiting or live with
  them a reviewer (anyone but its
  author when it names none), or sent back with them its author. `waiting` (ATM-606): `"review"` when it needs them,
  `"answered"` when someone else wrote in it after they last did (as the summary's `code_reviews`), else `null`. A
  status that isn't one is `400`.
- `GET …/reviews/live?base=` (ATM-628): the working copy against `base` (`HEAD` when none) as an unsaved live view,
  nothing stored: a live review's page with `review.reference` `live` and `review.number` `0`, its reader allowed
  `comment`, `close` and `baseline` only (the rest `{ok: false, why}`: not saved). Tagged from the working copy's
  state as a live review's page is. On its first comment the page creates the live review (`POST …/reviews` with
  `{title: "Live review", start: live, change: {base?}}`) and then adds the comment to it (`POST …/reviews/<CR>/comments`,
  ATM-1195); the view itself takes no comment. `live` is never a review's reference (theirs are `CR-N`). In the app, `project_review` with `review: "live"` and `base`, and
  `add_review_comment` on `live`.
- `GET …/reviews/<CR>?round=&against=`: a review's page for one view, the whole change of round `round` (the latest
  when none) from the review's base, or what changed in it since round `against` (ATM-725: the rounds' increments
  between them added up, however each round was opened; docs/code-review-design.md §3.6): `{review, summary, branch, rounds, chains, view: {round,
  against, files: [{path, old_path, status, binary, patch, added, removed, change, before, after}]}, needs_you, you, can}`. `can` is what its
  reader may do, each of `approve`, `request_changes`, `comment`, `round` and `close` as `{ok, why?}` (the review's
  rules answering, ATM-633), and each comment and reply carries `editable`, whether they may change its text (their
  own, not a poke, the review not ended; ATM-723): the page offers what these allow and has no rule of its own. Each
  file's `patch` is
  its part of the diff, `before` and `after` the revisions its two sides are read from (`documents?path=&at=`, §2.6;
  `null` for a side the file doesn't have). A code review's page carries only its first patches (ATM-1403): the review's
  own files, in the files tree's order, up to 64 KiB (the first one whatever its size); every other file's `patch` is
  `null`, its `added` and `removed` lines and its `change` (a fingerprint of its patch, which the page's viewed marks
  keep) there all the same, and the page asks for the patches it nears with `…/reviews/<CR>/files` (below). An
  unsaved live view carries them all. atm keeps the last few views made (per review, its rounds and the view), so a
  page read again is made from git once. Each chain has `placed`, its lines in the round shown (followed there from
  the round it was made on), `drifted`, the round and lines it was made on when its text is gone from the round
  shown, and `in_view`, whether the view holds the increment of the round it was made on (ATM-725; else the page lists
  it as on that round). A round that isn't a whole number from 1 is `400`, one the review doesn't have `404`, a round against itself
  `400`; a reference two reviews share (`CR-8`, two clones took the number) is `400` naming both (`CR-8.1`, `CR-8.2`).
  The page has the review's `version` too (ATM-1358; `null` for an unsaved live view), the one a change's `change`
  carries after it.
- `GET …/reviews/<CR>/files?round=&against=&path=<p>&path=…` (ATM-1403): the page's files of that view with their
  patches, `{files: [ViewFile]}`, for the paths asked (a renamed file by either of its paths), each as the page's
  `view.files` has it, its `review_lines` too; a path the view doesn't have is left out. No path, or more than 200, is
  `400`, as a bad round is. `live` (with `base=`) answers the working copy's. In the app, `project_review_files`.
- `GET …/reviews/<CR>/changes?since=<version>` (ATM-1358): the review page's long poll. `{review, version}` as soon as
  the review is at a version other than `since` (at once without `since`, or when it already is), or `204` with no
  body after 25 s with none; the page then reads the review again, and asks again from the version it shows. Woken by
  the project's review store telling of a change, through one watch per project that every waiting page shares, and
  then reads that review alone. A `since` that isn't 16 hexadecimal digits is `400`, a review the project hasn't `404`.
  In the browser the review page follows its review so, with no timer and no project data read beside it (the page
  stops waiting on the project's changes while a review is shown).
  A live review with no `round` asked for is shown as its working copy is now (ATM-576): `view.now: true`, its
  `round` the one after its checkpoints (`rounds` lists only those) when the copy changed since the last checkpoint,
  that checkpoint when it didn't. Nothing is written: the page asks again every 2 s while it shows
  one (in the app, when `subscribe_working_copy` says the work changed); a comment, or an approval, keeps what was
  seen as a checkpoint (a `working` round) first. That page alone is tagged (ATM-607): its `ETag` is made from the
  reviews' stamp, the working copy's state (the commit checked out, `git status` and the changed files' sizes and
  times) and who asks, so the browser's poll with `If-None-Match` gets a `304` with no diff made while nothing changed.

**The changes**: the only routes that change anything (docs/code-review-design.md §3.12), under
`/api/v2/workspaces/<w>/projects/<id>/reviews`. Each is the same atm-lib call as its `atm review …` command, acting as
the user at the machine (their git name, never an agent's identity), with the review's rules: its author can't decide
it (unless the user overrides that, saying why), only one's own text is changed, a review is approved only with every
top-level comment resolved. A live review the user opens makes them its reviewer; its author is the agent at work in
that copy (or nobody yet).

| Method and resource | Body (JSON) | Does | Answers |
|---|---|---|---|
| `POST reviews` | `{title, summary?, tasks?, reviewers?, start?: open\|draft\|live, change: {range?: "BASE..HEAD", uncommitted?, base?, files?}}` | opens a review (`atm review create`, `live`) | `201`, its header and `change?` |
| `PATCH reviews/<CR>` | `{status: "closed", reason, reject_tasks?, skip_tasks?}` | closes it (`close`); with `skip_tasks`, the page's *Skip task* (ATM-1111): the user skips its tasks in review with the reason, as their `atm task state <key> skipped` does, and the review closes with them (not with `reject_tasks`) | `200`, its header and `change?` |
| `PUT reviews/<CR>/tasks` | `{tasks: [<key>, …]}` | the tasks it reviews, as a whole (`tasks`) | `200`, its header and `change?` |
| `PUT reviews/<CR>/baseline` | `{baseline: <rev>}` | the commit a live review's working copy is compared with (ATM-1123): the revision (a commit or a branch) resolved to its commit before it is kept; refused on a review that isn't live | `200`, its header and `change?` |
| `POST reviews/<CR>/decisions` | `{decision: approve\|request_changes\|comment, body?, override_rules?: {reason}}` | a reviewer's decision (`submit`), sent with the user's drafts (ATM-612; every check first; an approval is refused while a top-level comment, or a top-level draft of the user's, is open, ATM-1135); `comment` with no `body` only sends the drafts (*Publish comments*); with `override_rules`, the user's decision over the rule on who decides (their own review, say), recorded in the review with the reason | `201`, its header and `change?` |
| `POST reviews/<CR>/comments` | `{path?, lines?: [a, b], side?: new\|old, quote?, round?, body}` | a new chain (`comment`) | `201`, `{review, comment, change?}` |
| `PATCH reviews/<CR>/comments/<c>` | `{body}` or `{resolved}` | one's own text, or a top-level comment's box (`edit`, `resolve`) | `200`, `{review, comment, change?}` |
| `POST reviews/<CR>/comments/<c>/replies` | `{body}` | a reply (`reply`) | `201`, `{review, comment, reply_to, change?}` |

A comment's, an edit's, a resolve's and a reply's answer carries `change` (ATM-982): what it left the review's page
showing, `{review: <header>, chain: {id, anchor, comments}, needs_you, can}`, the chain without its place in a view
(a page keeps the place it has). The page applies it without reading the review again: a new chain made on the round
shown it places at its lines, as atm does; one on another round, or on a live review's working copy (which the
comment makes a round), it reads the page for. Absent when it couldn't be read; the page then reads the review. Every
other change to a review (opening, closing, its tasks, its baseline, a decision, a poke, a reopening) answers with
`change` too (ATM-1357), without `chain`: the page shows what it left at once, a decision's button included, and reads
the review only for what a decision added (its message, the drafts it sent) after.
| `POST reviews/<CR>/pokes` | `{body?}` | a poke (`poke`, ATM-611): the user's nudge on the whole review, which its agent hears through its watch (`kind: "poke"`) and answers; never open; refused for an agent | `201`, `{review, poke, change?}` |
| `POST reviews/<CR>/reopenings` | `{reason}` | an approved or closed review opened again (`reopen`, ATM-1111): it waits on its reviewers, its tasks back in review, the reason a note on each and a resolved comment on the review; refused for an agent (its round reopens it) and on a review that hasn't ended | `201`, its header and `change?` |
| `POST reviews/<CR>/drafts` | a comment's `{path?, lines?, side?, quote?, round?, body}`, or `{reply_to, body}` | a draft of the user's (`draft add`, ATM-612, ATM-1175): a comment of theirs in the review in the Draft state, shown to them alone; published with their next decision; refused for an agent | `201`, the draft: `{id: c7, at, body, kind: comment\|reply, …}` |
| `PATCH reviews/<CR>/drafts/<c>` | `{body}` | a draft's text (`draft edit`) | `200`, the draft |
| `DELETE reviews/<CR>/drafts/<c>` | `{}` | a draft thrown away (`draft remove`) | `200`, `{review, draft, removed}` |

`GET reviews/<CR>/drafts` reads the user's drafts on the review (`{review, drafts}`), never another's; a review's
page has them as `drafts` too, a draft comment placed in the round shown (`placed`, `drifted`) as a chain is.

- **Only from atm's own page.** Besides the Host check (§1): an `Origin` that is the server's own
  (`http://localhost:<port>` or `http://127.0.0.1:<port>`), this start's session token in `X-Atm-Session` (random, in
  the page atm serves as `<meta name="atm-session" content="…">`; another site's page can't read it), and
  `Content-Type: application/json`. Without them: `403` (`a change comes from atm's own page`, `no session token, or
  not this server's`) or `415` (`the body is JSON`). The body is at most 1 MB (`413`).
- **Bodies are exact**: a field a request doesn't take (another author, an action) gets `400`, as does a missing
  one; texts are not empty and at most 100,000 characters; files are inside the repository; revisions are resolved to
  commits before git sees them. A resource no route has gets `404`; a method a resource doesn't take `405`; what the
  review's rules refuse `403`, `404` or `400`.
- The app's commands do the same, one each (no session token: the app's own IPC, I25): `create_review`,
  `close_review`, `set_review_tasks`, `submit_review_decision`, `add_review_comment`, `update_review_comment`,
  `reply_to_review_comment`, `poke_review`, `reopen_review` (`{reason}`), and the drafts' `list_review_drafts`, `add_review_draft`,
  `update_review_draft` and `remove_review_draft`.

### 2.10 A project's tasks changed, the inbox's items among them (ATM-1171, ATM-1172, ATM-1182)

The inbox's `IN-<n>` items (docs/inbox-design.md) are the inbox collection's tasks (docs/inbox-as-tasks-design.md):
read as tasks (`?collection=inbox`, §2.5), and changed through the task routes, as every task is; the inbox has no
routes of its own but *Asked of you*. Under `api/v2/workspaces/<w>/projects/<p>/`:

| Route | Body | Does | Answer |
|---|---|---|---|
| `POST tasks` | `{collection: "inbox", text}` | an item added to the inbox, as the user (`atm inbox add`); a task of the tasks is refused (`atm task add` adds one) | `201`, `{item}` |
| `PATCH tasks/<key>` | what `atm task edit` takes, as text (`name`, `description`, `add_labels`, …; ATM-1171) | a task's definition edited, as the user, by its collection's rule (a person edits an inbox item) | `200`, `{generated_at, task, changed}` |
| `PUT tasks/<key>/status` | `{status: "discarded", reason}` or `{status: "created"}` | an inbox item moved, as the user (`atm inbox discard`, `restore`): its key (`ATM-IN-3`) or `IN-<n>` | `200`, `{item}` |
| `POST tasks/<key>/undo`, `POST tasks/<key>/redo` | `{}` | its last change taken back, or its last undone change made again, from the user's undo list, through atm's rules (`atm task undo`, `redo`; ATM-1246) | `200`, `{generated_at, task, change}`; `404` with nothing to undo, `409`/`400` for what atm refuses |
| `POST tasks/<key>/comments`, `POST tasks/<key>/comments/<thread>/resolution` | `{text, reply_to?, issue?}`; `{}` | its conversation (ATM-1169, ATM-1172): a comment, a thread resolved | `201`, `{generated_at, thread}`, the thread as it is now |
| `GET inbox/asked` | — | *Asked of you* (ATM-814, docs/inbox-replies-design.md §4): across the user's registered projects, the open items this project left there (`from_project`) with a question waiting on it; read only; also at `api/v1/projects/<p>/inbox/asked` | `200`, `{asked: [{project, project_name, item}]}` (the project's ID, its key or name, the item with its thread), with an `ETag`: `304` while it is unchanged |

- **The same checks as the review routes** (§2.9): the server's own `Origin`, the session token, JSON (at most 1 MB),
  each body an object with exactly its fields, acting as the user at the machine: so the inbox's own rule, that an
  agent doesn't add, edit or restore, holds whatever environment started the server. v1's path takes no change.
- **No route injects an item**: a move to `injected` is refused; the tasks an item became are an agent's to record
  (`atm inbox inject`), in the triage skill, with the user.
- **A comment is this project's**: the body names no author and no origin (`from_project` is refused), so the page
  never answers as the project an item came from; that is `atm inbox reply --project`, run in that project.
- The app's commands do the same, one each: `add_task` (with `task`), `edit_task` (with `key` and `edit`),
  `move_task_status` (with `key` and `status`), `comment_on_task`, `resolve_task_thread` and `inbox_asked` (ATM-814).

### 2.11 The user's customization (ATM-903)

Which tabs the user's pages show, in which order, and which chips task cards show (docs/ui-simplification-design.md
§5; ATM-905): the user's own, the same in the app and every browser, never a project's. Read and replaced whole:

| Route | Body | Answer |
|---|---|---|
| `GET /api/v1/customization` | — | `200`, `{generated_at, customization, kept}`, its revision as the `ETag`: `304` while it is unchanged |
| `PUT /api/v1/customization` | the customization | `200`, the one kept (`kept` true), its new revision as the `ETag`; `409` when it changed since `If-Match`'s revision; `400` when it isn't one (below); `413` over 64 KB |

```json
{
  "project_view": [{"tab": "kanban", "shown": true}, {"tab": "list", "shown": false}, …],
  "all_projects_view": [{"tab": "projects", "shown": true}, {"tab": "board", "shown": false}, …],
  "timeline_strip": false,
  "card_chips": [{"chip": "priority", "shown": true, "look": "text"}, {"chip": "kind", "shown": false, "look": "text"}, …],
  "pills": "basic"
}
```

- **A view** is every tab of its page, in the user's order, each `shown` or not: `project_view` is every project's,
  `all_projects_view` All Projects'. The project tabs are `kanban`, `list`, `graph`, `project`, `inbox`, `reviews`,
  `documents`, `timeline`, `progress` and `agents`; All Projects' `projects`, `board`, `list`, `reviews`, `timeline`,
  `progress` and `agents`. `timeline_strip` shows All Projects' Overview's timeline strip. A project with a view of its
  own is for later.
- **`card_chips`** (ATM-905) is every chip a task card can show, in the user's order, each `shown` or not and its
  `look`, `text` (its name) or `color` (a swatch): `priority`, `kind`, `labels` and `components`. Showing none is
  allowed. By default, the priority only, as text.
- **`pills`** (ATM-906) is how the headers' Progress and Activity pills show: `hidden`, `basic` (what they show as
  plain information, its tooltip saying what it is, opening nothing; the default) or `advanced` (buttons that open
  their details).
- **A PUT is checked** before anything is kept: exactly these fields, every tab one its view has, none twice, one at
  least shown; every chip one of the four, none twice, its look `text` or `color`; the pills one of the three. Behind the review routes' checks (§2.9): the server's own `Origin`, the session token, JSON.
- **Read leniently:** a tab or chip this atm doesn't know (a newer atm's) is left out of the answer, one missing is
  added hidden at the end (a chip as text), a view showing nothing is its default, and pills this atm doesn't name
  are basic; what a newer atm keeps beside these fields stays through a
  change.
- **`If-Match`** names the revision a change was made from: another window's change since is a `409`, never written
  over. Without it (or with `*`), the change is kept whatever the revision.
- **`kept`** (ATM-961) says whether the user has kept a customization of their own: false while atm answers its
  defaults, never written. The page offers an earlier version's user the minimal style on it: one who used the
  dashboard before customization came keeps everything they saw, kept then as their choice, and is offered the
  defaults once.
- The app's commands do the same: `customization` (`{customization, revision, kept}`) and `customize` (with
  `customization` and `revision`; a stale revision is a `conflict` error).

## 3. `GET /api/projects`

```json
{
  "generated_at": "2026-10-25T21:51:38Z",
  "projects": [
    {
      "id": "1f3a9c2e",
      "name": "Agentic Task Manager",
      "path": "/Users/me/workplace/agentic-task-manager",
      "missing": false,
      "summary": {
        "total": 183,
        "done": 152,
        "skipped": 3,
        "percent": 84,
        "active_sprint": { "id": "One dashboard", "state": "active", "due": "2026-10-31", "release": "0.17.0", "done": 0, "total": 17, "percent": 0, "goal": "All projects on one page" },
        "recent_sprints": [
          { "id": "Themes", "state": "closed", "due": null, "release": null, "done": 10, "total": 10, "percent": 100 },
          { "id": "Agents", "state": "closed", "due": null, "release": null, "done": 9, "total": 9, "percent": 100 },
          { "id": "Archive", "state": "closed", "due": null, "release": null, "done": 12, "total": 12, "percent": 100 },
          { "id": "One dashboard", "state": "active", "due": "2026-10-31", "release": "0.17.0", "done": 0, "total": 17, "percent": 0 }
        ],
        "agents_working": 1,
        "working": [{ "task": "T-188", "name": "One title bar for every page", "agent": "claude:e5ea9db0", "branch": "dev/phase-17" }],
        "next": [{ "id": "T-190", "name": "Project card: a long phase name stays on one line" }],
        "last_done": { "id": "T-189", "name": "Status bar pinned to the bottom on All projects", "completed_at": "2026-10-26T05:53:00Z" },
        "git": { "branch": "dev/phase-17", "pr": { "number": 12, "url": "https://github.com/solo-swe/agentic-task-manager/pull/12", "state": "merged" } },
        "needs_you": { "review": 1, "blocked_on_user": 0 },
        "needs_you_tasks": [{ "id": "T-186", "name": "Update notice: shown when the page is already the new build", "reason": "review" }],
        "last_activity": "2026-10-25T21:51:38Z",
        "completions_14d": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 30, 41, 28],
        "board": {
          "todo": { "count": 1, "cards": [{ "id": "T-190", "name": "Project card: a long phase name stays on one line", "type": "polish", "sprint": "One dashboard", "priority": "P2", "labels": ["overview"] }] },
          "active": { "count": 1, "cards": [{ "id": "T-188", "name": "One title bar for every page", "type": "feature", "sprint": "One dashboard", "priority": "P1", "labels": [], "by": "claude:e5ea9db0", "since": "2026-10-20T09:12:00Z" }] },
          "review": { "count": 1, "cards": [{ "id": "T-186", "name": "Update notice: shown when the page is already the new build", "type": "bugfix", "sprint": "One dashboard", "priority": "P2", "labels": [], "since": "2026-10-25T21:40:02Z" }] },
          "blocked": { "count": 0, "cards": [] },
          "done": { "count": 28, "cards": ["… 28 cards, each with completed_at"] }
        },
        "stats": { "started": "2026-08-12T09:30:00Z", "tasks": 236, "agent_minutes": 4440 }
      },
      "worktrees": [{ "path": "/Users/me/workplace/agentic-task-manager", "branch": "main", "main": true }],
      "logo": "p/1f3a9c2e/logo"
    }
  ],
  "remote": [
    { "machine": "build-box", "machine_name": "Build box", "workspace": "default", "all": false, "id": "atm", "name": "ATM" },
    { "machine": "build-box", "machine_name": "Build box", "workspace": "work", "all": true, "id": null, "name": null }
  ]
}
```

`remote` (ATM-1043) lists the workspace's remote projects, those on other machines
([remote-projects-design.md](remote-projects-design.md) §8), in its file's order: each with its machine's ID and name
(its ID when the machine is no longer listed), the machine's own workspace it is in, and the project's ID and name
there, or `all` with neither for all of that workspace's projects. The server only lists them: it connects to no other
machine, and the dashboard shows each as *on <machine>: open it in the app*. An entry of a kind this atm doesn't know
is left out. The ETag changes with them too, and with their machines' names.

The ETag changes when the registry, any listed project's `tasks.json`, claims, logo or `.git/HEAD`, or its worktrees
change (the server combines their size/mtime stamps and the worktree lists), and with the task data of the other
projects their tasks name (T-554: their summaries' waiting tasks and `next` show them). Projects are listed in registry order. The dashboard sorts them.

### 3.1 Project fields

| Field | Meaning |
|---|---|
| `id` | the project's `meta.id` (8 hex characters, which `atm db init` adds). A registered project without one gets `p` plus the first 7 hex characters of the SHA-1 of its `path`, stable as long as the path is, until `meta.id` is set |
| `name` | `meta.project`, or the folder's name when it has none |
| `path` | the project root (the main worktree's folder) |
| `missing` | `true` when the folder or its `.agentic-task-manager/tasks.json` is gone (or unreadable); the project then has `"summary": null` |
| `summary` | §3.2, or `null` when `missing` |
| `worktrees` | its git worktrees, main first, as in §2.2 without `tasks`; empty when `missing` or outside git |
| `logo` | `p/<id>/logo` (relative to the dashboard) when it has a usable logo (§2.3), else `null`; `null` when `missing` |

### 3.2 Summary fields

Counted from `tasks.json` only (not the archive; `stats` excepted), by status **kind** (the project's vocabulary), with atm-cli's own
logic (`query.py`). Task names in `working`, `next`, `last_done` and `needs_you_tasks` are capped at 80 characters
(the 80th is "…"), so the response stays small with many projects. In a project with task keys (ADR-007, T-549),
every task the summary lists (`working`, `next`, `last_done`, `needs_you_tasks` and the board's cards) has its `key`
and `key_final` too, as the task views give them; a project before task keys has neither.

| Field | Meaning |
|---|---|
| `total` | all tasks |
| `done` | done-kind tasks |
| `skipped` | skipped-kind tasks |
| `percent` | `round(100 × done / (total − skipped))`, an integer. When `total − skipped` is 0 (no tasks, or only skipped ones): `100` if there are skipped tasks, `0` if there are no tasks |
| `active_sprint` | the active sprint (SR-7.7): `{ id, state, due, release, done, total, percent, goal }`, its tasks counted as above (skipped ones left out of `total`); `null` when none is active |
| `recent_sprints` | up to 4 sprints with tasks for the overview's rings, in the project's order: the active and planned ones, then the most recently closed (by `end`) to fill up to 4. Each is `{ id, state, due, release, done, total, percent }`. `null` for a project without sprints (the card then shows one ring for all its tasks). Servers before 0.24 sent `current_phase` and `recent_phases` instead |
| `agents_working` | live claims (lease not expired) in the claims store |
| `working` | those claims, oldest first: `{ task, name, agent, branch }` (the task's name from this `tasks.json`; `branch` as the claim recorded it, `null` outside git) |
| `next` | up to 2 tasks `atm loop next` would hand out, in its order, by the same code (`loop_order` in `claims.py`): tasks back from review first, then to do; dependencies done, not claimed, not done or waiting in another worktree, not done together with the user; in the loop's default selection, the active sprint's or else every task; most urgent priority, lowest ID. `{ id, name }`. The project card lists them; the project's Kanban marks the first *Next up* (T-321), so the dashboard never applies the loop's rule itself. `atm project summary` prints this whole summary for the project it runs in |
| `last_done` | the done-kind task with the latest `completed_at`: `{ id, name, completed_at }`, or `null` |
| `description` | `meta.description` (an optional line about the project), trimmed and capped at 200 characters; `null` without one. The card shows it only as the name's tooltip |
| `key` | `meta.key`, the project's short name its tasks' keys start with (`ATM`); `null` without one (or an empty one); absent from an older server. The app's tabs are titled by it (`ATM - Tasks`, ATM-754) |
| `git.branch` | the main worktree's checked-out branch (from `.git/HEAD`; a detached HEAD's short SHA), or `null` outside git |
| `git.pr` | the latest PR recorded on the tasks (`atm vcs pr`; the highest number): `{ number, url, state }`, `url` as recorded (or `null`), `state` `"merged"` once a task of it has `merged_at` (`atm vcs pushed`), else `"open"`; `null` without one. No forge is asked, and there is no CI state |
| `needs_you.review` | review-kind tasks, but those a reviewer approved or asked changes for (back with the agent), and those waiting through a code review counted in `code_reviews` (ATM-606: counted once) |
| `needs_you.code_reviews` | the project's code reviews (its own folder's, not its other working copies') waiting on the user at the machine (their git name, whatever environment the server runs in): their decision or round is the user's (the list's `needs_you`), or, in one they take part in and not decided or a draft, someone else wrote after the user last did (`answered`, by the comments' order; nothing is stored of what they have read). The summary's stamp includes the reviews' files, so its cache and `ETag` move with a comment |
| `needs_you_reviews` | those reviews, the longest waiting first: `{ id, reference, title, why }`, `why` being `"review"` or `"answered"`, `id` the review's UUID as a task's `code_reviews` link it (the title bar's chip lists a task in review through one of them once, as the review: ATM-640). The Reviews tab counts them |
| `needs_you.blocked_on_user` | blocked-kind tasks with `waiting_on: "user"` |
| `needs_you.together` | to-do tasks with `with: "user"` the user can take up now (T-347): in the active sprint (in any sprint or the backlog without an active sprint), their dependencies done (an archived one counts as done) |
| `needs_you_tasks` | those same tasks, in file order: `{ id, name, reason }`, `reason` being `"review"`, `"blocked"` (on a question for the user) or `"together"`. The card's "needs you" chip opens them |
| `needs_you_by_scope` | the same four counts in each of Settings ▸ General ▸ Notifications' scopes (ATM-1094): `all`, every task's (work together counted once ready, in any sprint or the backlog), and `active_sprint`, the active sprint's only (every task's without an active sprint; a code review counted when one of its tasks is in it, or when it reviews no task). The app's icon, its title bar and the sidebar's project rows count what the user chose of them |
| `last_activity` | the newest of all tasks' `updated_at`, `started_at`, `completed_at`, `review_requested_at`, `blocked_at` and `skipped_at`, and of note times; `null` without any |
| `completions_14d` | 14 integers, oldest first, ending with today: done-kind tasks by the UTC day of `completed_at` (tasks without `completed_at` aren't counted) |
| `board` | the cards for the All projects board (§3.3) |
| `board_active_sprint` | the same columns, of the active sprint's tasks only, with their own counts: the board's default view (T-340, §3.3); `null` without an active sprint. Absent before 0.26, when the dashboard shows `board` |
| `inbox` | `{ open }`: the project's inbox items waiting to be triaged (ATM-761), the Inbox item's badge; `0` when the inbox can't be read; absent from an older server. The summary's stamp includes `inbox.json`, so its cache and `ETag` move with an item |
| `progress` | the overview's Progress tab (ATM-722, atm-lib's `stats::overview`), so the overview loads no project's tasks for it: `done` and `total` (all but the skipped, the archive too), `open_releases` (`[{ id, name, done, total }]`, the planned ones), `done_days` (`[[day, count]]`, days since 1970 in UTC, for the velocity chart), `burndown` (`[[day, scope, remaining]]` at the end of each day from the first task's to today) and `forecast` (`{ minutes: { likely, low, high }, waiting }`, the agent work left at the agents' pace and the open tasks waiting on someone; `null` without a pace) |
| `stats` | the overview card's line (T-255), archived tasks included (a task in both files counted once, from `tasks.json`; an unreadable archive left out): `started`, the earliest `created_at` (else `meta.created`, else `null`); `tasks`, how many; `agent_minutes`, the agent time as the Project tab counts it: the work (`started_at` until the review request or completion, until now while active) of tasks an agent (`claude:…`) or nobody recorded started, each agent's spans merged, added up. Computed when the summary is (a change to `tasks.json` or the claims), so a running task's time grows between changes only then |

### 3.3 The board

`board` has one column per kind (docs/all-projects-kanban-proposal.md §3.1), each `{ count, cards }`: `count` is how
many tasks follow the column's rule, `cards` the first of them (so the dashboard can say *+ N more*).

| Column | Rule | Order | At most |
|---|---|---|---|
| `todo` | every to-do task in the board's scope (T-349; `board_active_sprint` holds the active sprint's tasks, no more, no less, its `done` every finished one, not the last 24 hours'); a card done with the user has `with_user: true`, one waiting on dependencies `waiting_for` (their IDs) and, with task keys, `waiting_for_labels` (the same as people read them: a key, `~` before a provisional one, another project's by its key there) | the ready ones the loop takes, in its order; then the ready ones done with the user; then those waiting on dependencies (each by priority, then ID) | 10 |
| `active` | every active-kind task | longest running first (`started_at`) | 30 |
| `review` | every review-kind task | longest waiting first | 30 |
| `blocked` | every blocked-kind task | blocked on the user first, then longest waiting | 30 |
| `done` | done-kind tasks with `completed_at` in the last 24 hours | newest first | 30 |

A card is what a project's Kanban card shows: `{ id, name, type, sprint, priority, labels }` (`sprint` `null` in the backlog; the name capped as
above, the priority the project's default when a task has none), plus `by` (the claim's agent, else `started_by`) on
`active`; `since` (`started_at`, `review_requested_at` or `blocked_at`, else `updated_at`, else `null`) on `active`,
`review` and `blocked`;
`waiting_on` and `questions` (how many) on `blocked`; `completed_at` on `done`.

`board_active_sprint` follows the same rules over the tasks in the active sprint only (T-340), so its counts and
*+ N more* are the active sprint's: the board shows it by default (*Active sprints*) and `board` with *All tasks*.

## 4. `GET /__atm/whoami`

```json
{ "atm": true, "pid": 41235, "port": 8765, "version": "0.15.0", "build": "3f9a1c0d", "home": "9c1e0f44a2b7d813",
  "os": "linux", "arch": "x86_64", "api": "1.0" }
```

`home` identifies the atm folder (`ATM_HOME`) the server serves: the first 16 hex digits of the SHA-256 of its real
path, never the path itself (T-390). `atm service status` and `stop` look at the 20 ports from `--port` (8765 by
default) for servers of their own folder that `server.json` doesn't name, a server whose record was lost or
overwritten: `status` reports them (`unrecorded` in `--json`), `stop` stops them. A server of another folder, or one
too old to give `home`, is never touched. A record counts as the folder's only while the server on its port gives the
record's `pid` **and** this folder's `home` (T-501: the record moved from `~/.agentic-task-manager` names the server an
older atm still runs for that folder); any other record is removed. For the platform's state folder, `status` also
names an older atm's servers on those ports, those whose `home` is `~/.agentic-task-manager`'s (`older_atms` in
`--json`).

`version` and `build` are the `atm-dashboard-version` and `atm-dashboard-build` meta tags of the dashboard the server
holds, read from the very bytes it serves at `/`, so a page loaded from it always has the same `build`. atm compares
them with its own plugin's dashboard to decide whether to restart the server (`serve --refresh`): it restarts a server
with an older version, or with the same version but another build of the **same** plugin folder (`plugin_root` in the
record; the dashboard was rebuilt). Another install of the same version (the plugin cache, a development checkout, a
worktree) is left alone, or two installs would restart the server in turn and every open page would offer a reload.
The open dashboard compares `build` with its own to offer a reload.

`os` and `arch` name the platform it runs on (ATM-1042), and `api` the version of the change API it speaks, `MAJOR.MINOR`
(ATM-1196): the request bodies and answers the page and the app send and read, apart from atm's version. Its major
moves on an incompatible change, its minor on an added one (atm-common's `API_VERSION`, written into the dashboard's
generated types; atm-lib's `the_types_are_the_api_version_they_say` fails when a type changes and it doesn't). A server
fits a page of the same major whose minor is at most the server's. A browser tab whose server no longer fits holds its
changes back and says "atm was updated: reload to keep editing" until it reloads; the app holds back its changes to a
remote machine that doesn't fit, or says no `api` (an atm from before versions), saying which one to update. Reading
goes on in both.

The old per-project servers (0.10.0–0.14.0) answer `{atm, folder, pid}`. The `folder` key identifies one, which is how
`atm db migrate` recognizes and stops it.

## 5. Files in atm's state folder

The state folder ([ADR-003](adr/ADR-003-workspaces.md) §2) is `ATM_STATE_DIR` when set, else `ATM_HOME` (its older
name), else the platform's app data folder for `com.solo-swe.atm`: `~/Library/Application Support/com.solo-swe.atm/`
(macOS), `$XDG_DATA_HOME/com.solo-swe.atm/` or `~/.local/share/com.solo-swe.atm/` (Linux),
`%APPDATA%\com.solo-swe.atm\` (Windows). Without either variable, the first run moves `~/.agentic-task-manager/` there
and leaves `MOVED.txt` in its place (T-490). Both files are written atomically (temporary file, then rename) under the
folder's `.lock`, atm's usual lock directory.

**An older atm beside it** (T-501): an atm from before 0.34.0 still uses `~/.agentic-task-manager/`, and makes its
`projects.json` again there. Whenever the `default` workspace is read, the projects that file lists, with a readable
task file, are added to `default` (never removed from it), when the file changed since it was last read:
`legacy-adopted.txt` in the state folder holds its size and time. Only the platform's state folder does this, never
one set with `ATM_STATE_DIR` or `ATM_HOME`; and it never waits for the folder's lock (the next read tries again).

### 5.1 `workspaces/default.json`, the registry

It was `projects.json` before T-490: an old one is renamed into place when atm first reads the folder. T-491 turns it
into the `default` workspace (ADR-003 §1).

```json
{
  "version": 1,
  "projects": [
    {
      "id": "1f3a9c2e",
      "name": "Agentic Task Manager",
      "path": "/Users/me/workplace/agentic-task-manager",
      "added_at": "2026-10-25T21:51:38Z",
      "seen_at": "2026-10-25T21:51:38Z"
    }
  ]
}
```

- Keyed by `path`, absolute, the main worktree's folder: one entry per path.
- `id` and `name` are copied from `meta.id` and `meta.project` when atm registers the project, and updated when they
  change. `id` follows §3.1 when `meta.id` is missing.
- `seen_at` is the last time atm ran there, updated at most once a day.
- An unreadable file is renamed to `default.json.damaged-<UTC time, e.g. 20261025T215138Z>` and replaced by an empty
  registry.
- Every workspace's file (`workspaces/<id>.json`, `default.json` too) may say how it looks (ATM-839): `name` (its
  name as shown, 1 to 64 characters; the ID stays), `icon` (one of the workspace icons, Lucide's names in
  `crates/atm-common/schema/workspace-icons.json`, ATM-885; an icon not among them, an emoji from before, isn't given
  and the workspace shows its initial) and `color` (`green`, `blue`, `purple`,
  `orange`, `pink`, `cyan`, `yellow` or `red`, the projects' palette), each only when set (`atm workspace edit`).
- A workspace's file may list remote projects under `machines` (ATM-1034): a group per machine of the state folder's
  `machines.conf`, each with that machine's entries, one project by its folder there or all of one of its workspaces
  ([remote projects](remote-projects-design.md) §2; `crates/atm-common/schema/machines.schema.json`). Only when it
  has some; older atm keeps the key as it is.
- **`workspaces/.order.json`** is the workspaces' order (`{"version": 1, "order": [ids]}`, `atm workspace move`); its
  name starts with `.`, so it is never a workspace. A workspace it doesn't list follows those it does; a rename keeps
  its place, a delete drops it.

### 5.2 `server.json`, the running server

```json
{
  "pid": 41235,
  "port": 8765,
  "version": "0.15.0",
  "build": "3f9a1c0d",
  "plugin_root": "/Users/me/.claude/plugins/cache/solo-swe-plugins/atm/0.15.0",
  "home": "9c1e0f44a2b7d813",
  "started_at": "2026-10-25T21:51:38Z"
}
```

Written by the server once it listens, and removed when it stops. A record is trusted only if `whoami` on its port
answers with the same `pid`. Otherwise it is stale and is removed, as today.

T-390: `atm service` starts a server under `ATM_HOME/server.lock`, held across "is one running?", the start and its
record, so two at once (two sessions' hooks) start one server and the second reports it. `stop` sends SIGTERM, then
SIGKILL if the server outlives five seconds; the record is removed only once that server is gone, and only if it is
still that server's: a running server is never forgotten.
