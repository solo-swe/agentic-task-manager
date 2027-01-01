# Changelog

All notable changes to atm and its task dashboard. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow [Semantic Versioning](https://semver.org/).
The dashboard comes with atm: upgrading atm updates it everywhere (until 0.32.0, with the Claude Code plugin).

## [0.53.0] - 2026-12-29

The sprint _atm on sidedb_ (ADR-017, `docs/sidedb-default-analysis.md`, `docs/storage-dao-plan.md`): a project's
tasks, inbox and reviews kept in sidedb, synced through the clone's remote, converted both ways; the stores rebuilt
on DAOs with no whole reads; the dashboard's tabs as one request each, refreshed by what changed; the inbox as a
collection of tasks, a task's conversation, history and undo; keyboard shortcuts; the Rust types as the one source of
what atm serves.

### Added

- **The task store on sidedb** (ATM-1081, ATM-1207, ATM-1227, ATM-1249, ATM-1272, ATM-1378, ATM-1406): `store = sidedb` in a
  project's `.agentic-task-manager/config` keeps its tasks as items of a sidedb database (sidedb 0.9.0 from
  crates.io), with sidedb's status merge rule and keys given alike on two clones renumbered (ATM-1082, ATM-1317). Its
  archive's commands say it needs none (ATM-1083). Each sidedb release was tried in a spike first, with its report
  (ATM-1206, ATM-1226, ATM-1248, ATM-1271, ATM-1377, ATM-1405).
- **The review store on sidedb** (ATM-1084: ATM-1209 to ATM-1212): `reviews = sidedb` keeps the reviews as items of a
  database of their own, two machines working on one review; it records who changed what, as the task store does
  (ATM-1308).
- **Owner, worker and heartbeat** (ATM-1079, ATM-1085): claims split into a task's worker, its heartbeat and a local
  record; they inform, never refuse, and travel with the task on sidedb.
- **`atm db convert --to sidedb|json-git`** (ATM-1086, ATM-1293, ATM-1374): a project's tasks, inbox and reviews moved
  to the other store in one pass, nothing left behind, one commit, its progress on standard error.
- **`atm sync`** (ATM-1088): sync a project on sidedb with its remote now. The skills run it around each task.
- **The inbox on sidedb and as a collection of tasks** (ATM-1164, ATM-1167, ATM-1168, ATM-1170, ATM-1179): an item is
  a task of the `inbox` collection, its replies its conversation; the Inbox page is that collection's board and list
  (ATM-1172), its items added and moved through the task routes (ATM-1182).
- **A task's conversation** (ATM-1169): `atm task comment <id> --body …` with `--reply-to` and `--issue`, and `atm task
  resolve <id> <thread>`; notes and comments hold 20,000 characters; `from` and `from_project` on every task.
- **Task editing in the dashboard** (ATM-1171), for both collections; the quick add jots an inbox item down from
  anywhere (ATM-1173), with a system-wide shortcut in the app, and its More… opens the item in Edit mode (ATM-1269).
- **A task's history and undo** (ATM-1120: ATM-1244 to ATM-1246): `atm task undo|redo <id>` from your own undo list,
  `atm task details --history N` from the store's revisions, and History and Undo in the details panel.
- **Where each task's work is** (ATM-1165, ATM-1217): its commits, branch, PR, merge and release, from git
  (`commit_location`), and `commits`, every commit recorded on it (ATM-1304); review lines follow the commits recorded
  on tasks (ATM-1302), and a commit with no known task says so (ATM-1303).
- **Search from the store's index** (ATM-1166, ATM-1214, ATM-1229): `atm task list --search` and `atm inbox list
  --search`, and the dashboard's search, over names, descriptions, labels and notes.
- **The dashboard on sidedb** (ATM-1087): the change feed in place of polling (ATM-1213), the sync line (ATM-1215,
  ATM-1228, ATM-1381), one copy of the tasks with no archive view (ATM-1216), conflicts listed and settled on the page
  (ATM-1219, ATM-1233).
- **Keyboard shortcuts** (ATM-1263, ATM-1319 to ATM-1326): every sidebar entry and a project's tabs by their number,
  the numbers shown while ⌘ or Ctrl is held, one list of the keys on `?` and in Help, ⌘W's blink, and Settings ▸ Keys
  to set your own.
- **`atm doctor`** reports sidedb's health check (ATM-1380) and checks inbox items against the inbox's own vocabulary
  (ATM-1371).
- **The analysis of sidedb as the default store** (ATM-1073, `docs/sidedb-default-analysis.md`) and the benchmark of
  the stores (ATM-1090, ATM-1301, `docs/sidedb-benchmark.md`). New projects still get the task files.
- A rendered diff shows a document's data files, packs and links as the document viewer does (ATM-1203).
- Sidebar: a Clear icon beside Open closes every open tab (ATM-1267, ATM-1363).

### Changed

- **On sidedb, two clones changing one task field at once agree on the later change** (ATM-1457): beside each task field
  with a clock, a stamp (`<field>_stamp`, schema version 10) holds its value and clock, the later of two kept by a
  resolve rule; after `atm sync`, and after the dashboard server's own syncs, each task pulled or clashing is written
  from its stamps, so no clash is left for a person to settle. Notes, blocks, attempts, review rounds and the sprint
  history are pushed to a list field (`<field>_added`) as well, so entries added on both clones are all kept, united by
  atm's own rules. Related tasks and commits keep the later change whole until sidedb can take an entry out of a list
  (SDB-IN-28). The clock's text in a stamp is zero-padded, so its order is the clocks'. A field an older atm changed
  since its stamp is left as it changed, and a repair that fails in the dashboard server is written to its log.
  ADR-022 has an amendment on all this.
- **A deleted task is kept with its deletion, in every store** (ATM-1458): `atm task delete`, and every deletion, keeps
  the task's record with a clock later than all its fields', and every read, list, count and search leaves it out. A
  change made later on another clone brings the task back; one made earlier leaves it deleted; two clones deleting it
  agree. In tasks.json the deleted task stays in the file, a task moved to the archive leaves one there, and the merge
  driver keeps a task one branch lacks, as a task missing from one side is no longer a deletion. A task made again
  with a deleted task's ID (brought back from the archive) is back everywhere. `atm db convert` and a clone following
  a store switch carry deleted tasks too, resolved with the target's, so a deletion survives a conversion; an
  archived copy is carried over its deletion in the working file. On a branch merged from an older atm, a task
  holding no clocks that the branch deleted or archived is still taken out, and a task with clocks named in
  `meta.deleted` later than its last change is deleted. sidedb's schema version 11 indexes the deletion. An atm from
  before this shows deleted tasks, and a change it makes to one brings it back for everyone: restart a dashboard
  server (`atm service stop`, then `start`) or an app still running from before the update. Update every clone
  before one archives: a task an older atm archives on a branch after this atm changed it stays in tasks.json as well
  when merged, which `atm doctor` names. ADR-022 has an amendment on this.
- **atm warns of a clock far ahead** (ATM-1459): when a command writes to a task holding a change dated more than a
  minute ahead of this computer's time, it names the task, the change's date and how far ahead it is, on stderr at
  its end: this computer's clock is slow or another's is fast, and until that change's time has passed, changes made
  elsewhere without a sync may lose to it (ADR-022's consequences). Each clone says so once for each such time: the
  changes that count on from it keep its time, and a later one is told again; a nearer one goes untold until the time
  told has passed. A deletion, and the dashboard server and the app, aren't checked.
- **A comment from an earlier round shows on its line in a view of one round's changes** (ATM-1484): viewing round N
  since round M, a comment made on round M or before counted as off the view, so a long review's page opened with a
  list of "a comment on round N, which this view doesn't show" above each file. One with a place in the round shown,
  or drifted from one, is in the view now: the rendered view shows it on its paragraph and the threads pane on its
  lines. One made on a later round than the one shown stays off it. A draft on the round before stays on its lines
  too (CR-443 c7). A comment's line is found first in the round it was made on, and followed from there: one on a line
  rewritten later landed on another line once lines were added or removed above it, and one on a line its own round
  removed landed on an unrelated line; the first now stays on its line, saying it changed, and the second shows
  where it was made. Placing them is quicker too: comments on one file share its reverse blame, and `atm review
  comments` places them side by side (a 42-round review's, 1.4 s before ATM-1478, 1.0 s).
- **A comment keeps its place as the document changes** (ATM-1478): its lines are followed through each round in turn,
  as a CRDT keeps a position. Lines added above move it and lines added among them widen it. Text that moved is found
  again by its quote; text rewritten in place keeps it there, its thread saying its text changed. A comment a later
  commit outdated shows where its text is now, its thread naming the commit and linking to where it was made, rather
  than listed above the file. Only a comment whose file is gone is listed there. `atm review comments` says where each
  one now is.
- **Syncing is explicit** (ATM-1274, ATM-1307, ATM-1382, ATM-1402, ATM-1406): commands read and write through handles
  that never sync and never wait for the remote, so a write stays in its clone until `atm sync` sends it, or `atm
  service` while something follows a database. The `--no-sync` flag is gone. sidedb 0.9 stopped the one push left
  (listing a clone's databases pushed what a command had written).
- **The stores on DAOs** (`docs/storage-dao-plan.md`, ATM-1331 to ATM-1344, ATM-1384 to ATM-1389): a DAO per record
  type (the project and its vocabulary, sprints, releases, tasks with archived tasks a condition), the Store trait
  shrunk to them, the archive written through the task DAO, working copies out of the Store.
- **Commands read, decide and write** (ATM-1286 to ATM-1292, ATM-1312 to ATM-1318, ATM-1399 to ATM-1401): each command
  writes one batch of idempotent record writes through the writer, notes get IDs, and a change's writes are refused
  when what it read changed, through sidedb's optimistic locking (ATM-1376).
- **The db layer knows no store** (ATM-1072, ATM-1178, ATM-1180, ATM-1181, ATM-1277): git stays inside the JSON store,
  a `StoreRegistry` opens a project's parts, reads are tolerant inside jsongit, sidedb stays in its module (a
  cargo-deny ban outside it).
- **Typed data** (ATM-1183 to ATM-1202): the Store trait takes and gives no raw JSON, the doctor and maintenance read
  typed data, outside JSON is read into types, atm's state folder is config (`.conf` files, ATM-1194), and every
  answer the page gets is a Rust type exported to TypeScript by specta (ATM-1197 to ATM-1202); the task and meta
  schemas are deleted (ATM-1198). The change API is versioned: a page and an atm that don't match say so (ATM-1196).
- **The dashboard reads what it shows** (ATM-1218, ATM-1220 to ATM-1225, ATM-1230 to ATM-1243, ATM-1251 to ATM-1257):
  the tasks route pages and counts, the header and filters, the details, graph, project, agents and progress tabs each
  read their own, lists and boards paged, sprints and releases on routes of their own, the full load gone.
- **A tab's page in one request** (ATM-1336 to ATM-1353): the tasks, tally, stats, history, graph, sprints and
  releases routes without whole reads, api/projects and the tasks pages under 10 ms, the Kanban page one request
  (ATM-1352), and a refresh answering only what changed since the page's cursor (ATM-1354).
- **Reviews:** drafts are comments in the review (ATM-1175), the review page and its views on the model (ATM-1176,
  ATM-1177), comments written and edited in the threads panel only (ATM-1375), the title bar's pills one icon
  (ATM-1264), the About box starting with the full title (ATM-1265), and the page following its own review's events
  (ATM-1357, ATM-1358).
- Needs-you is a mark without numbers (ATM-1262); the sidebar rail keeps each row's full height (ATM-1266); menus take
  the app's text size (ATM-1362); the strip mode's Open letter is centered (ATM-1369); the Inter font is bundled and
  the sidebar restyled through theme tokens (ATM-1383).

### Performance

- **A comment on a long review is answered at once** (ATM-1482): the answer to a comment, a reply, an edit, a resolve
  or a decision no longer asks git for every round's files, which it never sent. On a review of 42 rounds and 77
  threads, adding a comment took 150 ms on the server and takes 31 ms (8 ms on a small review). Opening a review and
  adding a round don't ask for them either: a new round of that review took 560 ms and takes 318 ms.
- **Lean commands** (ATM-1280 to ATM-1285, ATM-1297 to ATM-1300, ATM-1305, ATM-1306, ATM-1310, ATM-1311): one open per
  process, claim renewal reads only the agent's own tasks, single-task commands read by key, `task list` reads only
  what it prints, a task's sources found by index, the data-problems check reads only what a command touches, the
  benchmark's guards in CI.
- The service opens each project's store once and keeps projects open between requests (ATM-1327, ATM-1361), gives
  back the memory a request frees (ATM-1345) and shares change watchers between waits (ATM-1355).
- The store answers settings and single tasks without reading every task (ATM-1329); sidedb's full scans read in
  large pages (ATM-1328); `atm project status` works out every task once (ATM-1330).
- Search answers in under a second, matches on screen about 100 ms after the last key (ATM-1359, ATM-1360); the
  Timeline and Agents tabs answer in tens of ms (ATM-1364, ATM-1366); review changes from the page in about 20 ms
  (ATM-1361); the Graph tab's first visit within 200 ms with 500 tasks (ATM-1238).
- The review page without whole reads (ATM-1356); a review of hundreds of files opens as fast as a small one, its page
  carrying only the first patches (ATM-1403); a review of many comments in half the time (ATM-1279).
- Writes about as fast as before read, decide, write: a status change at 10,000 tasks 0.70 s on the task files and
  0.13 s on sidedb (ATM-1402).
- A task's details open at once (ATM-1474): the panel and the task's page show the head of the card they were opened
  from while atm's details load; the task route (`api/v1/projects/<id>/tasks/<key>`) has an `ETag` and answers 304
  when nothing changed, which the page sends back on each refresh; a task's details work out only its own copy in
  other working copies; on sidedb, whose working copies share one task list, no request reads every task twice to
  compare them.

### Fixed

- **A Kanban card waiting on a task names it by its key** (ATM-1485): the card's *Waiting on* line showed the start of
  the task's ID (`Waiting on 01a2c909`), as a board's cards were served without the tasks they link. A card keeps
  the tasks it waits for now, and names each by its key.
- **The tab strip's + sits right after the last tab** (ATM-1461): in the macOS app a tab with a long title left a gap
  before +, the strip sized by the title's whole width. + is the strip's last item now, kept at its right edge when
  the tabs overflow without covering the tab just shown, and a tab is at most 200 px wide.
- **The app's open tabs come back after a restart** (ATM-1461): every tab, in order, the one shown shown, where the
  open ones closed on quit before.
- **A review's new comments can be found** (ATM-1477): "8 new" on the Threads toggle covered its count, did nothing
  when clicked, and stayed when the new comments were replies in folded (resolved) threads or in threads the filter
  hid, as they were never drawn to be seen. It is a button of its own now, over the toggle's corner as before, saying
  what it counts; each click shows the next new comment in the threads, unfolding its thread and showing every thread
  when the filter hides it.
- **An inbox item opens** (ATM-1476): where a task opens as its own page, an item clicked in the Inbox went to a task
  page that asked the tasks for it and said "No task ATM-IN-85". It opens over the Inbox now, and its details offer no
  *Open as a page*.
- **`atm review watch` hears another agent's comments on your work** (ATM-1466): a reviewer agent's comments, and the
  unread-events reminder of them, never reached the agent whose work they were about. Another agent's comment is now
  told to the one agent answering an open review (its worker, else its author), never in a live review, so two agents
  watching never answer each other without end; a person's comment keeps its rule. Each line's `author` says whose it
  is.
- **A clone that can't follow a store switch says so** (ATM-1440, ADR-022 §9): when the project moves to a store this
  atm doesn't have (or one that needs a step only the user can take), the clone stays on its stores and keeps working
  until it pulls. `atm sync` and `atm project status` say "this project moved to laterdb: update atm to follow it,
  before you pull" (`waiting` and `store_switch` in their JSON). Agents get the same line on standard error after
  every command. Pulled anyway, a command says the line instead of asking for a new task list. A store this atm lacks
  is refused as "this project is on laterdb, which this atm doesn't have: update atm" instead of listing the stores it
  has. A key that isn't a plain short name is never repeated in atm's words. The dashboard counts it in what needs
  you and says it above the project's views. atm never installs anything for a store by itself.
- Switching workspaces keeps what was open (ATM-1258); `atm review round` no longer hangs on `git patch-id`
  (ATM-1259); the stale-approval refusal says what happened (ATM-1260); a review page's back link with Reviews off
  (ATM-1261); dark mode's Omniboard pills (ATM-1268); the Inbox page's archived count (ATM-1270); a review's content
  jumping while scrolling up (ATM-1174) and a jump to a file then a scroll (ATM-1367); a code review page keeps its
  scroll position (ATM-1373); a review whose round commit isn't in this clone says to fetch it (ATM-1365).
- A review of hundreds of commits opens: its lines' owners were read with one `git log` per changed line, so a review of
  342 commits and a million changed lines never loaded. Now one `git log` lists the range's commits, their tasks and
  the files each changes; a file one commit changes is owned with no blame, the others are blamed on up to 8 threads.
  That review's first open takes about 2 s for its owners, then about 1.7 s the whole page (ATM-1407).
- A remote that refuses the data ref is told apart from being offline (ATM-1372); a sync interval sidedb refuses is
  named, not dropped (ATM-1275).
- A release's notes list tasks without a number in the same order every time, by their IDs (ATM-1404).

### Security

- New stores and entry points, each with its invariants (`docs/security-architecture.md` §3, *Release 0.53.0*):
  sidedb's data ref and local store (ATM-1089), `atm db convert`, `atm sync`, undo and redo, the new read routes and
  long polls, task edits, conversations, settlements and the inbox's items through the task routes, the quick add
  shortcut, `font-src data:` for the bundled font.
- Dependencies: sidedb =0.9.0 (with loro, rusqlite and cel; BSL-1.0 and the heapless 0.7 advisories approved),
  deadpool, tauri-plugin-global-shortcut 2.4.1, specta-serde and specta-util; postcss-selector-parser 7.1.8
  (ATM-1309); zbus 5's RUSTSEC-2026-0724 and atomic-polyfill's RUSTSEC-2023-0089 ignored with their reasons.
- No CI permission widened. `atm sync` is pre-approved for the do-task and loop skills.

### Developer

- The build's order (ATM-1195): atm-lib's types first (`cargo make types`, `.generated/dashboard/api.ts`), then the
  dashboard, then atm-api, the CLI and the app; CI builds the page's types in a job of its own.
- cargo make targets run the CLI suite and the e2e specs on a fresh build (ATM-1370).
- Comments only for public API (ATM-1276); type names renamed (ATM-1278); the dashboard tests' fixtures keep no sprints
  in the settings (ATM-1368); what opened this repository's own store during the checks fixed (ATM-1379); tests read
  the whole record through the DAOs (ATM-1344) and test the full-read fixes (ATM-1353).
- CI green again (ATM-1279): each platform's tests run whatever another's build did, one Playwright project at a time.
- The page benchmark guards what slowed the service (ATM-1475): every served route took about 0.4 s on this repository
  once it had a linked git worktree, as each request read every task once per working copy to compare them, though on
  sidedb they share one list (fixed in ATM-1474). `tests/scripts/bench.mjs --page --check`, now part of
  `cargo make bench`, gives its sidedb project a linked worktree and checks the graph and the tally as well as the
  board's page, and sidedb's full reads now say `store: every item read` under `ATM_TIMINGS`, as the task files' do.

## [0.52.0] - 2026-12-20

The sprint _Code Reviews That Work_ (`docs/code-reviews-analysis.md`, ADR-018): review rounds that record how to
compute their diff, comments that follow their line through every round, rebase and squash, the review page
redesigned and fast, review rules that just work, reviews that follow their task's worker across sessions, machines
and people; `atm status`; the sidebar's tabs; the item store's groundwork for sidedb (ADR-017).

### Added

- **Comments follow their line** (ATM-1130, ADR-018): a comment is anchored to its line's blame origin and found again
  in every round; when its line is gone it is kept with its snippet. `atm review comments` says where each thread
  stands (on its line, moved, outdated).
- **Rewritten history is followed** (ATM-1131): amends, rebases and squashes are recorded as rewrites
  (`.agentic-task-manager/rewrites/`), through git's `post-rewrite` hook, which `atm db init` and
  `atm vcs hooks install rewrite` install; `atm vcs rewritten amend|rebase` records one. Rounds and comments follow
  them.
- **Line annotations** (ATM-1133): what is behind a line (the tasks that wrote it, their reviews and comments), on the
  review page with Annotations on, from `atm code annotate <path>` and the annotations route.
- **Each line is owned by the task that wrote it** (ATM-1129): a review's changes are attributed to their tasks, and a
  round shows whose lines it holds.
- **A live review is the working tree against a baseline commit** (ATM-1123): no rounds, no approval; closed when done.
  Its baseline is picked on its page or with `atm review live CR-7 --baseline <rev>`.
- **Taking a review over** (ATM-1155, ATM-1156): a review answers to its task's worker. Taking a task takes its open
  reviews; `atm review adopt CR-7` takes one and `atm review adopt --orphaned` every open review no one listens to
  whose task no other agent holds. The one it was taken from is told, and `atm review show` names who answers it.
- **No one listening** (ATM-1157): an open review whose agent isn't watching is said in `atm status`,
  `atm project status`, `atm loop next --json` (`watch.orphaned`), the dashboard's reviews list and page, and once on
  stderr to any agent.
- **Decisions across clones of a shared branch** (ATM-1159): in a shared project a running `atm review watch` fetches
  the branch every five minutes and tells the comments and decisions pushed from another clone, marked
  `"upstream": true`. On a shared branch the decision form says it is pushed with the next pull and push.
- **`atm status`** (ATM-1145): the active sprint, its progress, and what is in progress, in review and blocked, each fact
  labeled.
- **The `atm-resume` skill** (ATM-976): picks a project up where an earlier session left it (its tasks, its reviews no
  one listens to). The docs and rules lead with the skills, and the skills' descriptions name the situations they are
  for.
- **The review page's keys** (ATM-1142): `?` lists them.
- **Close a waiting review from its page** (ATM-747), as atm lets its author or a reviewer.
- **A round's own note** (ATM-1115), shown under the review's description.
- **Settings ▸ Features ▸ Review** (ATM-1119): Review can be turned off, with the review mode new projects start with.
- **Settings ▸ Sidebar** (ATM-1110, ATM-1151, ATM-1152, ATM-1153): minimal or card tabs, separate grouping for pinned
  and open tabs, a pin button on each tab on hover, and frozen tabs behind a setting, off by default.
- **Remove a remote project from a workspace** (ATM-1107), in the app and with `atm workspace remove-project --machine`.
- **Zoom in the diff and document viewers** (ATM-978): the page when rendered, the text when raw.

### Changed

- **A review round stores how to compute its diff, never the diff** (ATM-1071): its commits and recipe, the commit kept
  under `refs/atm/rounds/<CR>/<N>`; `atm review round --file` is gone.
- **Review rules that just work** (ATM-1111): a comment lands on whatever file the page shows, an ended review still
  takes comments, replies, resolves and pokes, an approved or closed review can be reopened, and a task in review can be
  skipped or blocked from its review.
- **An approval counts until a new commit on the task** (ATM-1112), and done is taken straight from approved.
- **Approving needs every comment resolved again** (ATM-1135).
- **The review page, redesigned** (ATM-913, ATM-1146, ATM-1136 to ATM-1141): the header on one line, the threads
  sidebar with each thread's mark in the document, the document bar, both sidebars close, one toast for every update,
  a fixed page size with zoom, scrolling when the window is narrower (ATM-983).
- **A review's page loads in a fraction of a second** however many rounds it has (ATM-1134, ATM-1147: the review
  store's change feed, a version per review, queries; ATM-1113: a review found by its folder).
- **Comment, Resolve and Approve answer at once** (ATM-982).
- **A person finishes a blocked task in one step** (ATM-1150): done or skipped; an agent waits for the answer.
- **A claim informs, it never refuses** (ATM-1161, ADR-017 §4): a status change on a task another agent claims goes
  through and takes it over, with a "Taken over from …" note; the agent it was taken from is told at its next command
  (exit code 4). A lease that ran out never refuses its own agent: the command takes the task back and goes on. Opening
  a review of a claimed task takes it over too; `atm sprint close`, `delete` and `move` take tasks in progress, their
  claims kept. `atm loop next` still skips claimed tasks, and only a claim's own agent renews it.
- **The rules audit** (ATM-1020, `docs/rules-audit.md`): every rule atm enforces, who it binds and why, with what was
  decided and not built; **atm enforces its workflow on facts** (ATM-977, `docs/agent-enforcement-design.md`), a design.
- **Task branches** (ATM-1132): a project may choose a branch per task beside the shared branch (the default); refused
  where the store keeps the tasks with the work, saying why.
- **Tabs** (ATM-1074, ATM-1117, ATM-1118, ATM-1122): each project remembers its own tab, closing a tab returns to the one
  you were on, opening something already open focuses its tab.
- **Project colors** (ATM-1075) are distinct in every theme.
- **The Store trait without its file methods** (ATM-1077, ATM-1078): atm-lib no longer reaches the JSON store's
  internals (ADR-017, atm on sidedb, ATM-1076; the spikes of ATM-1108, ATM-1125 and ATM-1126).
- **The dashboard's code** (ATM-745, ATM-1143, ATM-1144): the review page and its state split by concern, the saved view
  and loader out of the state class, components' styles in their components.

### Fixed

- A draft comment survives every update to the review page (ATM-980), and every draft on what the page shows is sent:
  one atm refuses never strands the rest (ATM-1127).
- A file round's rendered documents load the images and files they refer to (ATM-1105).
- The workspace icon picker scrolls only vertically (ATM-1109).
- The sidebar's project group labels are no longer clipped when the open tabs fill it (ATM-1148).
- The flaky e2e tests, root-caused (ATM-1124): each Playwright run starts the e2e server on the checkout's port and
  never reuses another run's.
- A thread's line link in the threads sidebar scrolls the document to its lines, each click.
- The Docker scripts (`build:atm-linux`, `test:e2e:visual`, `test:e2e:visual:update`) give what their root container
  wrote in the checkout back to the user, however the run ended (`dashboard/build/in-container.sh`, ATM-1162): on Linux
  it was root's, and the next local build and Playwright run failed on it.

### Security

- **The rewrite hook only records, and is atm's own text** (I41, ATM-1131): a fixed `post-rewrite` that keeps a hook
  that was there before; `atm vcs rewritten` reads only lines of two full object IDs and writes one file.
- **What is behind a line** (ATM-1133): three read-only entry points (`atm code annotate`, the annotations route and the
  review page's).
- **A round's commit is kept under a ref atm names** (ATM-1071): `update-ref --no-deref` with an empty old value, so it
  never moves an existing ref.
- **Taking a review over** (ATM-1155, ATM-1156) grants only answering; deciding stays the reviewers' (I23).
- **No one listening** (ATM-1157) is read from this machine's watch leases, never from the review files.
- **A watch looking upstream** (ATM-1159): a `git fetch` of the checked-out branch from the clone's own origin, with
  `GIT_TERMINAL_PROMPT=0`, nothing merged; what another clone pushed is data.
- **New routes** (I11): a live review's baseline (`PUT …/reviews/<CR>/baseline`), skipping a review's tasks, reopening.
- **The agent sandbox was not run for this release** (Hakan's decision, 2026-12-20), though skills and `docs/agent/`
  changed; `docs/security-architecture.md` §3 has the written review.

## [0.51.0] - 2026-12-17

The sprint _Fast Releases_: CI compiles once per platform and the release builds in parallel (ADR-016,
`docs/ci-timings.md`); atm's own guards on top of CompMD removed where CompMD's cover them
(`docs/compmd-guards-removal.md`): the app's main frame guarded on every platform, frames, remote data and task text
left to CompMD; CompMD 1.2.0; corridor 1.0.0; the sidebar's and the notifications' settings; and an async code review
by default.

### Added

- **Settings ▸ Sidebar** (ATM-1091): what the app's sidebar rows and tabs show, with a live preview: the project's
  color at a row's left edge, its key, its name or both, and regular tabs either named after their project or grouped
  under a header per project (dragging and ⌥↑ ⌥↓ stay within a group). Rows' accessible names follow their titles.
- **Settings ▸ General ▸ Notifications** (ATM-1094): what counts as needing you (tasks in review, code reviews needing
  your input, tasks blocked on you, tasks to do with you), in which scope (all tasks, or the active sprint's; a code
  review counts by its task, one with no task always), and where the count shows (the app's icon, the title bar, which
  counts the workspace's total, a project's tab in the sidebar, the system notification). atm's `NeedsYouCounts` are
  split by category and scope.
- **About ▸ Remoting** (ATM-1096): corridor, linked to its repository, with the version and license atm is built with,
  taken from the build.
- **A machine on another SSH port** (ATM-1069): the Add machine dialog and `atm machine add --port` reach a port other
  than 22, through corridor 1.0's `ssh://` addresses.

### Changed

- **The default review mode is `async`** (ATM-1097): with no review mode on a task, its first component or the project,
  an agent opens a code review of its work and goes on with other tasks, where it used to mark the task done. A
  project that wants the old behavior sets `meta.review` to `none` (`atm db init --meta-file` with
  `{"review": "none"}`), or `review: none` on a task or component. The schema, `atm docs reviews` and the skills say so; the task details' review chip shows only a
  mode other than the default.
- **Task text renders like documents** (ATM-1102): a task's description, its notes and review texts take their own
  frontmatter (merged with the one the dashboard adds, `md.data.task` kept), the project's files (data files,
  imports) and the registry's packs. The dashboard carries the `yaml` parser for it, so its page's size limit is 1.75
  MiB (CMD-IN-26 asks CompMD for a lossless parse that would let it go).
- **CompMD 1.2.0 and its packs 1.0.0** (ATM-1095): `@compmd/*` 1.2.0 and `@comp-markdown/card`, `columns`, `mermaid`
  and `wireframe` 1.0.0; embeds open as 1.2.0 has them; registry packs fetched from npm are checked through the
  proxy.
- **corridor 1.0.0** (ATM-1069): its fix for a first connection to a machine without the bridge, whose start command
  closed its input before its exit code came: a first `atm machine add` no longer fails now and then as a lost link
  (ATM-1068).
- **Remote projects in the sidebar** (ATM-1092): after this machine's projects, under a header per machine with its
  system's icon, no `@machine` in their titles; a project moves only within its group (a move for a remote entry
  within its machine, in the workspace record, atm-lib and the app's command).
- **The footer** (ATM-1093) is always one line: its parts are cut short with `…`, their whole text on hover, and a
  workspace's notice (a refused move, say) shows there, not at the sidebar's foot.
- **The Add machine dialog says which step failed** (ATM-1060): the host not found, not reachable, SSH refused, no atm
  or its service not running there (with a link to the help), the versions not matching; `atm machine add` uses the
  same words (atm-lib's mapping).
- **The app on Linux needs WebKitGTK 2.40** or newer (ATM-1099), checked at startup.

### Fixed

- A remote project's images (a document's relative images, task text's, its logo) load in the app (ATM-1064).
- CompMD components render with their styling (the timeline's border tokens), registry packs load in the app, and a
  document's data files and imports are read through the viewer, in remote projects too (ATM-1070).
- A Spotify or YouTube embed plays in the app on Linux and Windows (ATM-1017, ATM-1099); YouTube's Error 153 on
  Linux, from the `compmd://` scheme sending no `Referer`, is CompMD's to fix (CMD-IN-25).

### Security

- **The app's main frame stays on the app's page; frames are left to CompMD** (ATM-1098, ATM-1099, ATM-1100,
  `docs/compmd-guards-removal.md`, I25): on Windows by wry's navigation handler, which sees only the main frame; on
  Linux by a `decide-policy` handler refusing a main-frame response off the app's page (WebKitGTK's
  `is_main_frame_main_resource`); on macOS by replacing the response method of wry's `WKNavigationDelegate`
  (`isForMainFrame`) through objc2. The macOS guard is the app's one use of `unsafe` (approved by Hakan, 2026-12-16;
  `docs/guides/rust.md`): the app crate denies `unsafe_code` and its one module allows it.
- **Remote data** (ATM-1101): `connect-src` is opened to `https:` and `http:` in the app and atm serve's page, so
  CompMD's per-origin gate decides remote data, as for images (I13, I26); the viewer fetches a document's remote
  sources.
- **Accepted risks** (ATM-1062, ATM-1102, `docs/security-architecture.md`): images from any address show without
  CompMD asking first, and CompMD's origins are open for task text as for documents, so whoever wrote a task, a
  document or a review can learn that someone opened it, when and from which address (a tracking image). Hakan's
  decision.
- Vite 8.3.7, for Dependabot's alert GHSA-p4f5-76q4-ffq7 (the dev server only).

### Developer

- **CI compiles the workspace once per platform** (ATM-1001): a build job makes a nextest archive, the tests and the
  CLI suite run from it, Clippy beside the build. The CLI suite on Windows runs in two shards (ATM-1004). Branch runs
  reuse their own build cache (ATM-1003). A pull request runs no CI of its own: one required check, `CI passed`, from
  the branch's push run; forks' pull requests through `ci-fork.yml` (ATM-1005). ADR-016 records the decisions
  (ATM-1002).
- **The release** (ATM-1006): thin LTO over 4 codegen units, every platform in parallel, and a _Release dry run_
  workflow to time it. `docs/ci-timings.md` has the timings before and after, and every CI job warns when it ran over
  10 minutes (ATM-1008).
- **`cargo make dev` and `cargo make cross`** (ATM-1007) run Clippy for Windows through cargo-xwin, so a
  Windows-only failure shows locally.
- **A task store on its own git ref** (ATM-1061, `docs/git-ref-store-design.md`), a Loro spike that proves its merge
  (ATM-1065, `docs/item-store-spike.md`), and the item store's own repository, solo-swe/sidedb (ATM-1066).

## [0.50.0] - 2026-12-14

The sprint _Remote Projects_: the app shows projects from another machine, a build box or a server reached over SSH,
in a workspace beside your own, through atm on that machine over [corridor](https://crates.io/crates/corridor) 0.4
(`docs/remote-access-design.md`, `docs/remote-projects-design.md`); the dashboard through an SSH tunnel; the app for
Windows as an installer, with the system's title bar; CompMD 1.0.0; and review fixes.

### Added

- **atm over corridor** (ATM-1032, ATM-1033): the new crate `atm-protocol` is `AtmProtocol`, corridor's protocol for
  atm: one call, an HTTP request (`Call::Http`, its reply `Reply::Http`), and subscriptions (ATM-1048). `atm service`
  serves it at `~/.local/share/atm/corridor.sock` (Linux and macOS; a private 0700 folder outside atm's state folder,
  the socket 0600, a stale one replaced), handing each call to the same REST router its own page uses, in-process,
  as the machine's user (I39).
- **Machines** (ATM-1034, ATM-1036): `machines.json` in the state folder (`id`, `name`, `host`, `user`, `port`,
  `route`, `added_at`; no credentials, no host keys), written atomically under the folder's lock, host, user and port
  checked so they reach `ssh` only as separate arguments. A workspace file lists remote projects under a key of its
  own, grouped by machine (one project, or all of a server workspace's, now and later), which atm 0.49.0 and older
  leave alone. The app's commands `list_machines`, `add_machine` (saved only once atm answers there, an unknown host
  key confirmed first), `rename_machine`, `remove_machine`, `machine_projects` and `add_remote_projects`.
- **A corridor client per machine** (ATM-1035) in atm-lib, the layer the app and the CLI both reach, opened on first
  use and kept; the app's `remote_request` sends a page's REST request through it, and `subscribe_machine` tells the
  page its connection's state (connecting, installing the bridge, awaiting a Tailscale approval, connected,
  reconnecting, atm not running there, a version mismatch, failed). A port other than 22 is refused for now.
- **The Add machine dialog** (ATM-1037): host, user and port, the hosts of `~/.ssh/config` suggested; the first
  connection's steps in place (a new host key's fingerprint to confirm, corridor installing its bridge, a Tailscale
  approval), and each failure with what to do.
- **Choosing a machine's projects** (ATM-1038): _From another machine…_ and the machines added before in _Add
  project…_; the picker lists the server's projects by its workspaces, with _All projects on <machine>_, those already
  in the workspace checked and disabled, and always ends with _Don't see your project? Run `atm db migrate` once in its
  folder on <machine>_.
- **Remote projects in the shell** (ATM-1039, ATM-1048, ATM-1051): a remote project's pages are read through its
  machine (`remote_request` in place of `fetch`), its changes pushed over corridor as they happen rather than polled,
  and what the page writes (comments, replies, drafts, decisions) sent the same way. _ATM @ build-box_
  wherever its name shows; its connection's states over its pages; offline, the last answer kept, dimmed and read-only,
  with _Retry now_ and a countdown to the next retry (ATM-1055). A write refused before it leaves is said under the box
  that sent it, the text kept; one in flight when the link drops says it may not have been made, and the page reloads.
  _Show in Finder_ and _Open in editor_ become _Copy path on <machine>_.
- **Addresses for remote projects** (ATM-1040): `/projects/<id>@<machine>/…`, read and written by the page and taken
  by `atm serve`'s `PAGE_PATH`; a link to a machine that isn't listed opens a page saying so, with _Add a machine_.
- **Views across projects include remote ones** (ATM-1041); the web dashboard lists a workspace's remote projects
  with their machine, to open in the app (ATM-1043).
- **The Workspaces screen's machines** (ATM-1042): each with its route and connection, atm's version and platform
  there and the workspaces using it; _Reconnect_, _Rename_ and _Remove machine_ (its projects leave every workspace at
  once; nothing on the machine changes). A workspace's remote projects listed by machine (ATM-1053).
- **`atm machine`** (ATM-1044): `list`, `add` (an unknown host key's fingerprint confirmed on the terminal, a Tailscale
  approval's URL printed), `projects`, `rename` and `remove`; `atm workspace add-project --machine <machine>
  (<project> | --all) [--server-workspace W]`; remote entries in `atm workspace projects`. A machine or a remote
  project is named by its name or its ID (ATM-1056). The user's to run: no skill pre-approves them.
- **`atm service install` and `uninstall`** (ATM-1046): start `atm service` at login (a LaunchAgent on macOS, a
  systemd user unit on Linux); `atm service status` says whether it is installed.
- **The dashboard through an SSH tunnel** (ATM-1030): `atm service` accepts `localhost`, `127.0.0.1` and `[::1]` on
  any port, so a forwarded port needn't match its own (a DNS-rebinding name stays refused, I10); `atm service status`
  prints the `ssh -L` line for it; the README's section on opening the dashboard from another of your devices.
- **The app for Windows as an installer** (ATM-1011): the release builds Tauri's NSIS installer (x86_64, installed
  for the user, no administrator), `atm-app-<version>-x86_64-setup.exe` and its updater signature, unsigned for now
  (ATM-1012 signs it).
- **The task folder's README** (ATM-972): `atm db init` and `atm db migrate` write `.agentic-task-manager/README.md`,
  which says the folder's files are atm's, to use through its skills (listed from atm's own), never read or edited
  directly; `atm doctor` warns when it is missing or out of date.

### Changed

- **CompMD 1.0.0** (ATM-1028): the dashboard's `@compmd/*` packages and the crates from 0.20.0 (the sandbox
  protocol's version 9). From 1.0.0 a 1.x release only adds to CompMD's stable surface. The CompMD part of every page
  policy (the server's, the app's, the dev server's) comes from CompMD's `cspFor` at the dashboard's build, and both
  hosts load the runtime by its exact path (ATM-1029).
- **On Windows, the app uses the system's title bar** (ATM-1026, after the ATM-519 spike), and on Windows and Linux
  the page handles the menu's shortcuts (ATM-1024).
- **atm carries corridor's bridge builds** (ATM-1052): a machine without curl or wget, or without access to GitHub,
  gets the bridge uploaded. The binary is about 13 MB larger.
- **The CLI says why a call to a machine failed** (ATM-1054, ATM-1057): a changed host key or a refused login in the
  app's words; while the connection retries or is still opening, that the machine isn't answering, with ssh's reason.
- **The diff view's code-block headers** look as compmd.dev's blog posts' do (ATM-1025).
- **A comment being written is saved as a draft when it loses focus** (ATM-1047).

### Fixed

- The Windows `atm.exe` starts on a clean Windows: the C runtime is linked statically (ATM-1023).
- Mermaid diagrams draw in the app on Windows (ATM-1016).
- The Submit review popup's styling (ATM-1022). Split view of a new document shows it whole, not beside an empty side
  (ATM-985). A round of a review's own commits carries their binary files (ATM-1027). The document viewer's title is
  its first heading as CompMD draws it (ATM-1017).
- The Workspaces screen reads its projects again when the workspaces change, so a project added elsewhere shows
  (ATM-1053).
- `atm db init --dry-run` decides each step as the real run does, and names what is already in place (ATM-971).

### Security

- **I39 and I40** (ATM-1033, ATM-1045, `docs/security-architecture.md`): corridor's socket answers only through the
  REST router, as the machine's user; machines and remote projects are written only on the user's action, nothing
  remote is written to disk, and remote document links stay in their project, each rule with its tests.
- **No AI attribution in commit messages** (ATM-1018, I36): `.githooks/commit-msg` refuses one, and CI checks every
  commit a push adds (`.githooks/check-commits.mjs`). For atm's developers: `atm db init` installs nothing.
- cross-spawn 7.1.1, for Dependabot's high alert on Windows command injection (ATM-1010). glib's medium alert
  (GHSA-wrw7-89jp-8q8g) is dismissed as tolerable risk until a stable Tauri leaves gtk 0.18 (ATM-1050).

### Developer

- **Remote projects end to end against Docker machines** (ATM-1049, `tests/remote-e2e/run.mjs`): the CLI and the app
  against containers reached over SSH, with a throwaway key; never run by CI. Its report is
  `docs/test-reports/ATM-1049/report.md`.
- **CI installs cargo-nextest pre-built** (ATM-1000), and **`tests/ci/timings.mjs`** measures a run's jobs and steps
  against the 10-minute targets; the baseline is `docs/ci-timings.md` (ATM-999).
- The Linux release builds stay on Debian 11's glibc in the pinned `rust:1-bullseye` image (ATM-578).

## [0.49.0] - 2026-12-13

The sprint _Simple Multi-user & UI Simplifications_: several people, each with their agents, on one shared branch;
a simpler shell, with flat tabs, one layout in the app, the sidebar's Projects rows, Customization, Features, and
Settings and Help as pages; CompMD 0.16.0, 0.17.0 and then 0.20.0, documents that render whatever they import and
show their relative images, and printing to PDF; and underneath, every crate at 100% unit line coverage behind a gate,
atm's stored records and strings typed, and per-user state in stores.

### Added

- **Several people on one shared branch** (ATM-900, ADR-014, `atm docs shared`): a project whose workflow says
  `"shared": true` (`atm project workflow set <type> --shared true`; `atm project workflow` shows _shared branch_) has
  its loops pull before taking a task, push the start at once, and commit and push the status once more after done;
  the skills (atm-loop-tasks, atm-do-task, atm-push) say so. A start and a done record the **person** beside the agent
  session: the working copy's version-control user, `started_by_person` and `completed_by_person` (`{name, email}`,
  from atm-vcs, nothing without a configured user, no backfill); `atm task details` and the dashboard show the name.
  A claim whose start a merge overtook (another clone's newer start) is dropped, and its agent told the next time atm
  reads the claims, where it used to send the task back to to do. The email is personal data in the repository
  (`docs/security-architecture.md`). ATM-838's designs for the advanced workflows (ADR-011, ADR-012) are for later.
- **A document renders whatever it imports** (ATM-897, `docs/compmd-viewer-design.md`): CompMD's basics (`foldable`,
  `steps`, `tabs`, `tab`) are on, `imports: "any"`, and a pack atm doesn't bundle is fetched from npm through atm's
  **registry proxy** (`compmd/registry/`, compmd-host's `Proxy`, in `atm serve` and the app), so npm never learns about
  readers; the page resolves a document's packs before processing it. Mermaid and wireframe stay bundled and ambient.
  atm's own filters over CompMD's sandbox are gone (ATM-896): links, raw HTML and images from the web are CompMD's, the
  last through its image gate.
- **A task's files include the paths its text mentions** (ATM-958): `Task::files()` gives the listed files, then each
  project path its description and notes name in inline code, an inline link or a reference link's definition, each
  once; `atm task details`, component suggestions and the review watch read them all. `atm doctor` and `atm vcs commit
  --dir`'s refusal keep to the listed ones, and a task still stores only those.
- **A project's configuration file** (ATM-918, ADR-013): `.agentic-task-manager/config`, `key = value` lines (`store`,
  `vcs`), replaces the unused `settings.json`; `atm db migrate` writes it with the defaults when it is missing, and
  `atm doctor` names a key atm doesn't know in it and in the user's own config file.
- **`atm db doctor` names each malformed field** (ATM-936, ATM-941): a field of the typed records (tasks, sprints,
  releases, components, the inbox, the coordination record, the project's settings) that is required and missing or
  empty, or of the wrong type, is an error naming it; an optional field may be empty. A sprint's release that isn't a
  release ID is named again.

- **Customization** (ATM-903, docs/ui-simplification-design.md §5; Settings ▸ Header and tabs since ATM-964):
  chooses which tabs projects and All Projects show, and in which order: the Project view, which every project
  shows, and the All Projects view (Overview's timeline strip is Features' now). Checked or not, dragged by ⠿ or
  moved with ⌥↑ and ⌥↓; one tab always stays. A new user's defaults: Kanban only, Overview only, no strip.
- **A link to a tab not shown** visits it: at the row's end, dashed, with _Add to my tabs_, until it is left (§2.3). A
  project without a tab in its address opens on its view's first.
- **Kept by atm** (§6): `GET` and `PUT /api/v1/customization` (an `ETag` of its revision, `If-Match` on a change, a
  stale one a 409, at most 64 KB) and the app's `customization` and `customize` commands, from atm-lib
  (`AtmRuntime::customization`, `customize`), kept by atm-db's `CustomizationStore` (a file backend and a memory one).
  Read leniently: a tab this atm doesn't know is left out, what a newer atm keeps stays through a change. The page
  keeps a copy for when atm can't be reached; its changes go to atm one at a time.
- **The sidebar's Projects section** (ATM-904, §3.1, §3.2, the app's sidebar): above New Tab, Pinned and Open, a row
  for each of the workspace's projects in its order, then All Projects (outlined) when it has more than one. A row is
  a tab that is always there: no ×, Pin or Freeze; its name with the project's key, its logo or monogram (alone on the
  rail), and a badge of what waits on you there (its _N need you_ and the inbox's questions). It keeps its project's
  tabs, on the one it was last on; a task's, document's or review's page, or another project, opens a new tab in
  Open. Dragged, or ⌥↑ and ⌥↓, a row moves its project in the workspace's order, said aloud; right-click: _Open in New
  Tab_, _Copy Link_, the workspace items.
- **A project's place in its workspace's order** (ATM-904): `PATCH /api/v2/workspaces/<w>/projects/<p>` with
  `{"before": <project> | null}` (last), as JSON from atm's own page with its token, and the app's
  `move_workspace_project` command, from atm-lib's `Workspaces::move_listed_project`; a project before itself is a
  400, one the workspace doesn't list a 404. It answers the workspace's order.
- **The chips task cards show** (ATM-905, §5.2): _Task cards_ (Settings ▸ Look) chooses which of a task's priority, kind,
  labels and components cards show, in which order (dragged by ⠿, or ⌥↑ and ⌥↓), and each _as text_ (its badge) or
  _as color_ (a swatch, named in its tooltip and for screen readers; a label's or component's color is its ID's, the
  same on every board). Kanban's cards, the Task List's, the Omniboard's and All Projects' Task List's alike; the chips
  saying where a task stands (its sprint, stage, review, branch, _with you_, _Next up_) show as before. Showing none
  is a choice too. A new user's cards show their priority only; _Show everything_ shows every chip as text, as cards
  were. Kept with the rest as `card_chips` (`{chip, shown, look}`), read leniently: a chip this atm doesn't know is
  left out, one missing added hidden.
- **The Progress and Activity pills, hidden, basic or advanced** (ATM-906, §5.3): Settings ▸ Header and tabs' _Header_
  chooses how the two at the right of the header show: _Hidden_, not at all; _Basic_, the ring and its
  share, and the sparkline, as plain information, not buttons, each named for screen readers and its tooltip saying
  what it is (without _click for details_), opening nothing; _Advanced_, the buttons that open their details, as
  before. A new user's are basic; _Show everything_ makes them advanced. Kept with the rest as `pills`, read
  leniently: a style this atm doesn't name is basic.
- **Print / Save as PDF from the document viewer** (ATM-909): the viewer's and a document's page's _Print_ opens the
  system's print dialog, whose Save as PDF makes the file, for the document as CompMD drew it. Its print styles
  (`@media print`, the viewer marked `data-print-root`, `documents/print.ts`) show the document alone, in its page style,
  without the shell, the panels or the viewer's toolbar, at its own size whatever the zoom, over as many pages as it
  takes; diagrams, code, images and table rows aren't cut across pages, nor a heading parted from what follows. The page
  is in light mode while the dialog is up, so a dark page doesn't print light text, and is put back after. In the app,
  the new command `print_window` opens the dialog (WKWebView prints nothing for `window.print()`).

### Changed

- **Flat tabs** (ATM-902, docs/ui-simplification-design.md §2, designed in ATM-901 with Ebru, CR-279): a project's and
  All Projects' views are one row of tabs, no sub-tabs: Tasks' Board, List and Dependencies are **Kanban**, **Task
  List** and **Dependencies**, and Analysis' Progress and Agents tabs of their own (`SubTabs` gone). With one tab, no
  tab bar is drawn. A project without a tab in its address opens on Kanban, first by default, no longer on its
  Overview. Addresses are unchanged (`kanban`, `list`, `graph`, …), so old links open their tab.
- **Settings is a page** (ATM-964, docs/settings-page-design.md): every setting in one page, its sections down the
  left, a search over their rows at the top, at `/settings/<section>` (`look`, `documents`, `tabs`, `features`,
  `general`, `about`; atm-api's `pages.rs` serves them, any other section a 404), in the app a tab of its own (the menu
  bar's _Settings…_ or ⌘, shows the one open). _Look_: the mode, the board (Cards, Sticky notes, Hand-drawn), the
  color theme (the drawn boards' palettes as Blackboard and Notebook, and _Custom_, one's own colors per mode with
  _Reset_), and the task cards' chips beside a sample card. _Documents_: the style, the text size as a slider, a
  preview. _Header and tabs_: the views' tabs with _Show all_ and _Reset_, and the pills as three cards. _General_:
  auto-refresh on the web, and the app's notifications. _About_: atm's facts, the About dialog's. The ⋯ menu, the
  same in the app (its sheet is gone), keeps the mode, then _Settings…_, _Workspaces…_, _What's new_ and _Help_, and
  on the web when the tasks were last loaded. Gone: the settings sheet, the Customize… dialog, the About and Help
  dialogs (an address's `?about` or `?help` is no longer read), and the title bar's version chip (the ⋯ menu's
  _What's new_ says _new_ while the notes are unread).
- **Features** (ATM-964, §3.4): Settings ▸ Features turns parts of atm on or off for the dashboard (never what atm
  does): Components, Live reviews, Inbox, Timeline (with the timeline strip on Overview), Analysis with Progress and
  Activity, and Workspaces; Sprints, Releases and Forecasts are listed, _soon_, and Review metrics, Agent reviews and
  Remote projects as coming. A feature off takes out its tabs (grayed in Header and tabs, _Off in Features_), its
  pill, its sidebar count and its menu items: Workspaces off, the ⋯ menu's _Workspaces…_, and in the app the menu
  bar's Workspaces menu and the sidebar's workspace switcher. Kept with the customization as `features` (`{feature,
  on}`, each one of atm-common's `FEATURES`, none twice; one unknown refused, one no longer there read without). A new
  user's are all off; a user of an earlier version has them all on, and Header and tabs' _Show all_ and _Reset_ and
  _Try minimal_ never turn one on or off.
- **Help is a page** (ATM-964, §4): `/help`, Help's headings as topics down the left, `?topic=<slug>` the one shown;
  in the app a tab of its own, like Settings and the Workspaces screen, each opened or shown from wherever it is
  asked for (the Workspaces screen replaced the tab it was asked from). The menu bar's _Configure Workspaces…_ is
  _Workspaces…_.
- **All Projects' board is the Omniboard again** (ATM-964): its tab, and back buttons name a page as its tab does
  (_Code Reviews_ for the reviews list, from a project or All Projects, where they said _Reviews_ or _All reviews_).
  The projects' logos' monograms are larger and bolder, everywhere they show.
- **One layout in the app** (ATM-961, docs/ui-simplification-design.md): the sidebar's, with its Projects rows; the
  project-focused layout, its strip of tabs in the title bar and Settings' _Layout_ choice are gone (`layout` in the
  page's preferences is no longer read; the page's `data-layout` is `tab` in the app, `project` in the browser).
  _New Tab_ is gone too: the sidebar's button and its rail icon, the menu's item (`new_tab`, ⌘T), a tab's right-click
  item and the New Tab page; a page opened from a link, ⌘-click, _Open in New Tab_ or _Duplicate_ is how a tab opens.
  An address kept at `/new` shows the workspace's first Projects row (All Projects when it lists none), its tab closed.
  ⌘1 to ⌘9 (Ctrl elsewhere) show the Projects rows in order; the menu's views moved to ⌥⌘1 to ⌥⌘6.
- **Tabs from before the update become Projects rows** (ATM-961): the first start in a workspace turns each kept tab
  on a project's own home page into its row, on that page, once per workspace (`rowsUpgraded` in the page's
  preferences); the rest stay open.
- **An earlier version's user keeps everything** (ATM-961): the customization's answer, `GET` and `PUT
  /api/v1/customization` and the app's `customization` and `customize` commands, says whether the user has kept one
  (`kept`, from atm-lib's `CustomizationSnapshot` and atm-common's `CustomizationRecord::keeps_any`). A user with
  the page's preferences from before and none kept gets _Show everything_, kept as theirs, so nothing they used
  disappears, and a card at the window's corner offers _Try the minimal style?_, the two side by side: _Try minimal_
  switches to the defaults, with _Switch back_ for 30 seconds; _Keep everything_ or × closes it. A new user keeps
  the defaults, unasked.
- **CompMD 0.16.0, then 0.17.0** (ATM-896, ATM-917): from 0.14.0, the packages and the crates, the bundled packs at
  their newest (Mermaid and wireframe 0.4.1), CompMD's Apache 2.0 license, and `atm docs compmd` refreshed. 0.17.0 gives
  a rendered code block (Mermaid, a wireframe) and an image box CompMD's own controls: zoom, fit, pan and _Expand_.
- **CompMD 0.20.0** (ATM-965): the `@compmd/*` packages and the `compmd-host` and `tauri-plugin-compmd` crates
  from 0.17.0. A diagram or drawing now starts fitted to its box's width (a box with `zoom=natural` at its own size);
  the frames speak the sandbox protocol's version 8, built with the page. The packs are unchanged (still their
  newest), as is CompMD's guide for agents (`atm docs compmd`). 0.18.0's per-view resolver for a document's relative
  images is there for ATM-898.
- **Waiting times in their largest unit** (ATM-911): how long something has waited, or how long ago it was, is said in
  one unit, rounded down: minutes under an hour (`12 m`), hours under a day (`5 h`), days after (`3 d`); under a
  minute, _just now_. It was `26 h 13 m`. Cards' and panels' waiting lines (for review, on you, on an agent, blocked),
  a card's claim and times (_started_, _done_, _created_), All Projects' cards and a project card's last activity.
  One rule (`elapsedIn`) under them and the lists' _updated_ and the review list's _Waited_, which said it so already.
  Durations of work and forecasts (Progress, Analysis, a sprint's forecast, time per task, the Agents tab) keep their
  minutes.
- **The web app's project chooser** (ATM-904, §4): the workspace's projects in its order, then All Projects (only with
  more than one project), then _Configure Workspaces…_; Projects Overview is no longer first.
- **The web app reaches another workspace through Configure Workspaces…** (ATM-907, §4): the workspace selector left
  beside the chevron with several workspaces is gone (`WorkspaceSelector`). On the Workspaces screen, the web app's
  button is _Open workspace_ (the app keeps _Make active_, beside its sidebar's switcher), which opens the workspace's
  page; an empty workspace's _No projects yet_ note, which has no chevron, links to _Configure Workspaces…_. The
  screen's own steps (choosing a workspace in its list, _New workspace_, _Cancel_, a deletion) stay in the workspace
  the window shows: they went to `/workspaces`, `default`'s, so a window in another workspace switched back to
  `default`. Coming back to a workspace left from the screen opens the page it showed before, or its landing page,
  never the screen.
- **The README's getting started, per platform** (ATM-992): a quick start for the CLI and one for the app on each
  of macOS, Windows and Linux, and _Your first project_ ending with the dashboard opened (`/atm-serve --open` or `atm
  service --open`, or the app).

### Fixed

- **Paths are printed with `/` on every platform** (ATM-995, T-480): the settings file `atm agents` names, the files
  `atm service` refuses to remove, a process atm can't start and its log, a draft that can't be kept, a folder that
  isn't a project or a folder, `--dir`'s missing folder and a folder project's address were written with `\` on
  Windows. Each goes through `PathText::shown`, and each test expects that form.
- **A project opened through a link has its files inside it** (ATM-998): `atm vcs commit` and the paths a review
  lists refused a file of a project whose folder was named through a symbolic link ("… is outside the repository"),
  as version control compared the file's real path with the root as given. Both sides are resolved now; a path kept
  or shown still follows T-480 (`pathtext::real`).
- **No console windows on Windows** (ATM-990): the dashboard (its server runs detached, with no console) and the app
  opened a console window for every git atm ran, several a refresh. Git is now started with `CREATE_NO_WINDOW`. The
  repository check `no-console-windows.test.ts` lists where atm starts a process and fails when one doesn't tell
  Windows to give it no window (CI can't see one: its tests run in a console the child shares).
- **The app formats Markdown after a CompMD update** (ATM-966): a review's description could show _Shown as written:
  the formatting couldn't load (Cross-origin script load denied…)_. The app embedded whichever CompMD runtime the
  dashboard's `dist/` held, so a page built alone (`build:page`, or `cargo tauri dev`'s `watch:page`) after ATM-965's
  update asked for 0.20.0 while the app had 0.17.0. Its build now embeds the version the page asks for (the installed
  `@compmd/processor`'s), and stops, naming the version it found, when `dist/` has another. The `atm:` scheme's
  refusals (404, 405) carry `Access-Control-Allow-Origin: *` and `nosniff` as its files do, so the page names what
  was missing rather than a cross-origin denial.
- **A task's decision reaches the code review waiting on it** (ATM-967, docs/task-review-state-machine.md §6.3 hole
  2): `atm task review approve|request-changes|reject`, and `atm task state` with those decisions, on a task one code
  review waits on (waiting, live or sent back) are made in that review, by its rules (every comment resolved, never
  by its author): approving and asking for changes submit it with the note or reason as its words, rejecting closes it
  and rejects its tasks; the review then moves every task it names. Several reviews waiting: refused, naming them;
  `--status` is refused with a decision a review makes. Reviews used to stay waiting with their tasks long decided.
  `atm doctor` names each review still waiting or live whose tasks were all decided outside it since it opened, with
  the command that ends it (`atm review submit CR-N --approve` when all were approved, else `atm review close CR-N`).
- **Relative images show wherever a project's text renders** (ATM-898): each CompMD view resolves its text's
  relative images, fonts and files itself (CompMD 0.18.0's per-view `resolve`, `documentFolder`), from the
  document's folder, or a task text's from the project's root, to the files route. A review's rendered sides show
  theirs at their own revision (they showed alt text), the app reads them through its `file` command and shows them
  from a `blob:` URL (alt text before), and a task's description, notes and questions show theirs (they loaded
  against the page's address); a reference and raw `<img>` resolve as Markdown's own images do. `projectTree`'s
  `localImage` rewrite is gone; a path leaving the project still loads nothing. The create-tasks skill says so.
- **The app's Check for Updates always answers** (ATM-908): a version put off with _Not now_ is offered again when
  asked for (it stayed hidden for good, the menu's check included, so a release could go unseen); otherwise the same
  line says the app is up to date, that a build doesn't update itself, or why the check failed (it said nothing). The
  app's `check_update` command answers a `ReleaseStatus` (`available` with the update, `up_to_date` or
  `not_updatable` with the running version), and a latest release whose version isn't a release's is an error rather
  than an offer the install would refuse. The check reads the latest GitHub release's `latest.json`, never Homebrew's
  formula; checked on its own (at the start, then every few hours) it still says nothing unless it finds an update.
- **A review's Final view no longer flickers** (ATM-910): each time the page read the review again (every few seconds
  on a live review, and after a reply or a comment), a file longer than 100 lines was cut back to its first 100 and
  drawn again a chunk at a time, its Markdown blank meanwhile. `DiffView` started its drawing over whenever its `path`
  prop was given again, which a new file entry for the same file does in Svelte 5; it now starts over only for
  another file. What is drawn stays as it is when the review's text hasn't changed, and a change redraws only itself.
- **A status change on a large task file is as fast as in 0.48.0 again** (ATM-986): on 10,000 tasks, 0.5 s in a
  release build, where this release's typed records had made it 1.16 s (CI's benchmark went over its 8 s limit on the
  debug build). The store read and checked `tasks.json` twice for one command, parsed it a third time to tell whether
  a change changed anything, and once more for the output. A change now starts from the command's own snapshot while
  the file is still the text it was read from (read again otherwise), tells a change that changed nothing by
  comparing records, and keeps what it wrote as the snapshot.
- **The app says when atm's configuration can't be read** (ATM-918): a message box, and no window, where it panicked.
- **A review asked of a project outside git** is refused with a 403 (ATM-918), where the server answered 500.

### Security

- **minimatch 11.0.12** (ATM-937): its pnpm override moved from 11.0.8, past GHSA-3924-r96c-gp9w (fixed in 11.0.10). A
  development dependency of ESLint; nothing ships with it.
- **glib 0.18's advisory, checked again** (ATM-938, GHSA-wrw7-89jp-8q8g, RUSTSEC-2024-0429): Tauri 2.12.7, the newest
  2.x, is still on gtk 0.18 (only Tauri 3's alphas move to gtk 0.19), and nothing in the tree calls the unsound
  `VariantStrIter`. `deny.toml`'s ignore stays, with its reason; the Dependabot alert is dismissed as tolerable risk.

### Developer

- **Unit tests, every crate at 100% line coverage** (ATM-918, ATM-946 to ATM-957, AGENTS.md's Testing conventions): a
  unit test tests its unit alone, on fakes behind traits that name something real. `cargo make coverage-rust` holds
  each crate at a floor in `tests/coverage/floors.json` that only goes up, now 100 everywhere, and lists the files with
  lines missed; the adapters, thin code over the operating system, are on an allowlist the unit and integration tests
  together must cover. CI runs the dashboard's unit tests with their coverage floor, and its integration tests.
- **An atm of parts** (ATM-918, ATM-919, ATM-920, ATM-928, ATM-929, ADR-013): `AtmRuntime`, one running atm (its
  `AtmConfig`, its `WorkspaceStore`, clock, environment, processes and project schemes); a project is its parts (task
  store, version control, review store), opened from its `ProjectConfig` by its scheme, run in a narrow
  `ProjectRuntime`; other projects reached through the runtime. `MemoryRuntime` (atm-lib's `memory` feature) builds one
  of memory parts for every front end's unit tests. The CLI's commands run in a `WorkingFolder`; atm-api's routes are
  unit-tested on it, its `Source` traits gone. One `FakeRepository` (atm-vcs) and one `TestDir` (atm-common) for every
  crate (ATM-921, ATM-922).
- **Per-user state through stores** (ATM-959): drafts, the review watch's cursor and the server record are atm-db
  stores (`DraftStore`, `WatchStore`, `ServerRecordStore`, each with a file and a memory backend), parts of the runtime;
  nothing above atm-db names a path in the state folder, and `Project` and `ProjectRuntime` no longer give it.
- **Typed records and strings** (ATM-923 to ATM-925, ATM-931 to ATM-935, ATM-939 to ATM-944): a task, the project's
  settings (`ProjectInfo`), sprints, releases, components, the inbox, the coordination record, code reviews and version
  control's answers are typed fields read and written by serde, read leniently and written back byte for byte; time is
  atm-common's `Instant`; IDs, keys, branches, revisions and paths are types of their own (`SprintId`, `ProjectKey`,
  `ObjectId`, `ProjectPath`, …); every REST and CLI JSON answer is a struct. `atm_common::py` is retired. Files, REST
  and `--json` output are unchanged. `serde_json::Value` stays in the records, merge drivers, migrations and the app
  for now (ATM-945 reconsiders it).
- **Where a command's time goes** (ATM-986): with `ATM_TIMINGS=1`, atm prints each phase's duration to stderr (`atm
  timing: <phase> <ms> ms`; reading and checking `tasks.json`, the lock, a status change's rules, serializing and
  writing), at no cost without it. `cargo make bench` runs CI's large-file benchmark (`tests/scripts/bench.mjs --cli
  --check`); `cargo make bench-profile` runs a start and a done on 10,000 tasks with a release atm and prints their
  phases (`bench.mjs --profile`). No profiler needed.
- **A unit test starts no git, and the server's start lock is a part of the runtime** (ATM-987): a service test on
  macOS found the start lock held by no one. Unit tests started the machine's git where atm-lib, atm-vcs and
  atm-review called `Git::system()` behind the runtime. A child forked from a test thread kept the lock's file open
  until it ran git, and the fake clock waited no real time for it. Every layer now runs the git it is given (the
  runtime's: `atm_vcs::open`, `Vcs::git`, the review store and `merge_versions` take it; `GitVcs::new` is gone).
  The start lock is `ServerRecordStore::try_start_lock`: the OS lock on `server.lock` in files, a flag in memory.
  Unit tests always run on the test runtime (atm-lib's `MemoryRuntime`). About 50 atm-cli tests had run commands
  in a folder that loaded the user's real runtime (`nowhere()`), and about 20 atm-lib workspaces tests used
  `Workspaces::at`; both now run on the test runtime. `Workspaces::at` and `AtmRuntime::load` are gone. The real
  runtime is built only where atm starts: once by the CLI's `main` (as a `Result`, which a `WorkingFolder` is given:
  a configuration that can't be read is the error of the commands that need the runtime; the task labels in printed
  completion uses the same runtime rather than loading its own), the app's start, `atm _serve`. A repository check (`test-runtime.test.ts`) holds it: outside integration tests, only
  the runtime makes the machine's git, and only those starts and the test runtime build an `AtmRuntime`.
  The machine's clock and environment are the runtime's too:
  - The system clock and environment are adapters of their own (`clock/system.rs`, `environment/system.rs`), tested
    by atm-common's `tests/system_parts.rs`. Only the runtime and atm's starts name them (the same check).
  - The user's home and data folders are parts of the environment (`Environment::home_folder`, `data_folder`).
    atm-common's state folder, `~` in a config path and the legacy folder (`legacy_folder_of`) read them there.
    `home::home_dir`, `in_home` and `state_dir` are gone.
  - The workspace store is given its legacy folder (`FileWorkspaceStore::at(state, legacy)`). The registry is given
    the home folder for a `~` target.
  - A review folder store opened to read has no clock and refuses to stamp a change. The memory store stamps by a
    fixed clock unless given the runtime's.

  Before this, a unit test of the state folder with nothing set read the user's data folder and could move their
  `~/.agentic-task-manager`.
- **A printed line is labeled by the command's own project** (ATM-991): the tasks a line names by UUID show by
  their keys (ATM-557) through the project the command runs in, not a value kept for the whole process. Commands
  print such lines with `say!(by, …)`, `esay!` and `put!`, where `by` is the command's project or its
  `WorkingFolder` (which opens the project only for a line with a UUID in it). The std-named macros and
  `output::emit` only clean now. Labeling is `atm_lib::Project::labeled`, and finding a UUID in text is atm-common's
  `ids::first_task_uuid`. The process-wide `LABELING`, the thread's `LABELER` cache, `label_in`, `labeled_with`,
  `relabeled` and `output::for_people` are gone. A repository check (`no-unlabeled-prints.test.ts`) keeps the plain
  macros to the files that print nothing naming a task, each with its reason. Unit tests check keys in printed lines.
- **CI runs on every branch, and a run lists every failure** (ATM-993, ADR-015): a push to any branch runs CI, but
  one that changes only `.agentic-task-manager/` (ADR-014's sprint branch, named outside `dev/**`, ran none from
  2026-12-06 to 12-11). The Rust tests run under cargo-nextest with `--no-fail-fast`, so each platform's job names
  every failing test.
- **Windows and macOS tests, fixed by kind** (CR-348's failures): unit tests get made-up absolute paths from
  `atm_common::test_path` (`/repo` on Unix, `C:/repo` on Windows), never a Unix literal code takes as a real path
  (ATM-994); the process test says what each platform does to stop a process, a SIGTERM on Unix and an end on Windows
  (ATM-996); the app's IPC tests call from the platform's page (`http://tauri.localhost` on Windows, which Tauri counts
  as local; the real app was never affected) and the 24 switched off on Windows run there, and the native menu is
  made in adapters (`menu/bar.rs`, `native.rs`, `system_items.rs`), its two tests that macOS can't run off the main
  thread removed (ATM-997). No test is switched off on any platform.
- **Names for what the data is** (ATM-899): about 90 types renamed to nouns across the crates, the app and the
  dashboard, by AGENTS.md's Naming and types; no wire or disk name changed.
- A decision's check on a task with another project's dependency no longer hangs on a project in memory (ATM-957, a
  test-only hang). The timeline's specs name sprints by their ID, which is the model's name for them (ATM-960).

## [0.48.0] - 2026-12-04

The sprint _UX Improvements_: comments kept as drafts as you type, Lucide workspace icons and their right-click menu,
the review page's footer, Reopen Closed Tab, frozen tabs, project-focused's one tab per project, a hidden sidebar that
moves no row, a one-line update notice, and filters and search that are each tab's own, in its address.

### Added

- **Comments are never lost** (ATM-883): a comment, a reply or a review's summary being written is kept as a draft as
  you type (`unfinished: true`, after 800 ms), and comes back in its box when the review is opened again, in any tab.
  An unfinished draft is never sent with a decision or counted among the pending comments; `atm review show` marks it
  (", unfinished").
- **Reopen Closed Tab** (ATM-889): ⇧⌘T and File ▸ Reopen Closed Tab bring back the tabs closed in the workspace shown,
  the last first (25 kept), where they were, with their history; kept over a reload.
- **Frozen tabs** (ATM-890, tab-focused): a snowflake beside each tab, or right-click ▸ Freeze. A frozen tab is its
  page (its project, its sidebar item, a task, document or review it shows): a step to another page opens a new tab,
  shown; its views (Board, List, Dependencies), filters, search and popups stay in it (CR-269). Kept across a restart
  by address (the app's prefs, `frozenTabs`).
- **Filters and search in the address** (ATM-894): every filter group and the search, beside the Sprint filter, one
  parameter per value (`?sprint=active&status=blocked&label=ux&q=login`), on the pages they apply to. Each tab has its
  own; Back walks them; a link and Copy Link carry them. The Overview's status counts and the Progress popup's links
  are addresses (`/kanban?sprint=all&status=…`), so ⌘-click opens them with their filter.

### Changed

- **Workspace icons** (ATM-885): 100 Lucide icons (`crates/atm-common/schema/workspace-icons.json`), drawn in the
  workspace's color, picked from a grid on the Workspaces screen; an emoji or another name is refused. The sidebar's
  switcher dims the other workspaces' marks.
- **The workspace icons' right-click menu** (ATM-884) is the app's own (Edit, Move left / right, Delete), as every other
  right-click menu.
- **Project-focused keeps roughly one tab per project** (ATM-892): a link, the chevron, ⌘-click or Open in New Tab on a
  project that has a tab goes to that tab; no Pin, Freeze or Duplicate there, and tab-focused's pinned and frozen tabs
  show as plain tabs (one tab list for both layouts). The designs are aligned on it.
- **The hidden sidebar** (ATM-893, tab-focused) is the sidebar itself with its labels hidden, row for row: New Tab as
  +, Pinned and Open as P and O, each tab's icon on its row's line, so showing or hiding it moves no row; the sidebar
  shown over it opens scrolled as it is.
- **The update notice** (ATM-891) is one line at the window's bottom in the theme's colors: _atm 0.48.0 is ready_ (the
  version from the server's whoami), an Update pill (reload, or install and restart; Restart now; Try again), What's
  new (the app update's notes, or the release page) and ×; the install's step, progress and errors on the line.
- **Each tab's view is the tab's, for the session** (ATM-894): its filters, search and every page's options are kept per
  tab and project in the window's session (over a reload, not a restart). The per-project view kept across restarts in
  the browser's storage is given up, on trial, and removed; Settings ▸ _Reset view_ is gone.

### Fixed

- **The review's Submit popup** (ATM-886, tab-focused) opens again after comments were drafted and Approve turned into
  Submit review.
- **The review page has the footer and status bar** (ATM-887) every page has, in the browser and both app layouts.
- **Pinned tabs in project-focused** no longer showed as bare icons, every title lost (now plain tabs, ATM-892).
- **A filter value no task has yet** (To Do once everything is done) is no longer dropped when the page follows the
  address (ATM-894).

## [0.47.0] - 2026-12-02

The sprint _Workspaces and Designs_: workspaces in the app (each with its icon, color, order and its own tabs, the
sidebar's switcher, the Workspaces screen and menu, a project's workspace items), `atm task delete`, another project's
dependencies in `atm task deps`, zoom on document pages, two review fixes, the Dependabot fixes, the Help on
workspaces and layouts, and the designs for workspaces, a remote bridge, remote projects and multi-user workflows.

### Added

- **A workspace's look and order** (ATM-839): optional `icon` (one emoji) and `color` (one of the project colors) in
  the workspace file, and the workspaces' order. `atm workspace edit <w> [--name] [--icon] [--tint]` (an empty value
  clears one) and `atm workspace move <w> [--before <other>]`.
- **The app's workspace commands** (ATM-840): `create_workspace`, `edit_workspace`, `delete_workspace`,
  `add_workspace_project` (a project atm knows, by its ID, or a folder), `set_up_workspace_project` (`atm db init`'s
  work in a folder, after the page's confirmation), `remove_workspace_project` and `prune_workspace`, each the atm-lib
  call `atm workspace` makes; `choose_folder`, the system's folder dialog (`tauri-plugin-dialog`, from Rust only).
- **The server's workspace write routes** (ATM-841): `POST /api/v2/workspaces`, `PATCH` and `DELETE
/api/v2/workspaces/<w>`, `POST /api/v2/workspaces/<w>/projects` (a known project, never a path) and `DELETE
…/projects/<p>`, behind the review routes' checks.
- **Tabs per workspace** (ATM-842; both layouts since CR-255): switching shows the other workspace's tabs as the window
  left them, closing nothing. Pinned tabs belong to the workspace, shared by the app's windows; open tabs to the
  window. A workspace with no tabs opens New Tab (tab-focused) or All projects (project-focused).
- **The sidebar's workspace switcher** (ATM-843, tab-focused): a row of workspace icons at the sidebar's bottom (the
  current one's name and project count under it, a dot and the waiting count on hover), a click or a sideways
  two-finger swipe to switch, `+` for a new workspace, `⋯` for those that don't fit, and a right-click menu (Edit,
  Move left / right, Delete). The hidden sidebar's rail shows the current workspace's icon.
- **The Workspaces screen** (ATM-844) at `/workspaces` (`?w=`, `&add`, `?draft`, `&remove=`, `&delete`): every
  workspace, dragged to reorder; the selected one's name, icon and color, Make active, its projects (Remove, missing
  ones marked), Add project… (a known project, or in the app a folder, set up there after a confirmation), Remove
  missing projects (the app) and Delete workspace…. A new workspace is a draft until Create. Remove and Delete ask in
  place. `GET /api/v2/workspaces/<w>/members` and the app's `workspace_members` read a workspace's entries.
- **The Workspaces menu** (ATM-846) in the app's menu bar, in both layouts: Select Workspace ▸ (the one shown
  checked), Next and Previous Workspace, and Configure Workspaces… (the Workspaces screen); the webapp's switcher shows
  each workspace's mark.
- **Workspace entry points** (ATM-845): _Configure Workspaces…_ at the end of the project chooser; _Add project…_ at
  the end of New Tab's list; a project's right-click in the app (New Tab's rows, All projects' cards and chips, a
  project tab): _Add to workspace ▸_, _Move to workspace ▸_, _Remove from <workspace>…_. A tab of a project the
  workspace doesn't list shows the project's mark and offers to add it. A refused change says why in the status bar.
- **`atm task delete <id>… [--force] [--dry-run]`** (ATM-862): removes tasks for good, from `tasks.json` or the
  archive, each leaving a tombstone in `meta.deleted` that the merge driver applies on both sides, so a merge never
  brings it back and its number is never reused. Refused for a task in progress or claimed, one another task depends
  on (here or in a registered project), and without `--force` one with commits, reviews, a PR or notes. Only on the
  user's word: no skill pre-approves it.
- **Zoom on document pages** (ATM-864): ⌘+ / ⌘− / ⌘0 and the toolbar's − / percentage / +, 50% to 200%. The page zooms
  as a whole, as a print layout, without reflow; Fit width and Fit page; a page larger than the viewer pans. Kept per
  viewer.
- **The Help** (ATM-879): a Workspaces section, and _Layouts and tabs in the app_ (both layouts) in place of _The
  sidebar and tabs_.
- **Designs:** workspaces in the sidebar (ATM-792, `docs/workspaces-sidebar-design.md`), a library crate for a remote
  bridge over SSH (ATM-821, `docs/remote-bridge-design.md`; the crate itself moved to `solo-swe/corridor`), remote
  projects in the app (ATM-822, `docs/remote-projects-design.md`) and multi-user workflows (ATM-838,
  `docs/multi-user-design.md`, still in review).

### Changed

- **The app's title bar has no workspace switcher** (CR-255): tab-focused, the sidebar's icons switch; project-focused,
  the Workspaces menu. The webapp keeps its switcher next to the project chooser.
- **A project set up from the app joins only the workspace it was added to** (CR-255), not `default` too; `atm db
init` on the command line still adds to `default`.

### Fixed

- **`atm task deps`** (ATM-861) names another project's dependency by its key and status (`COR-5 (todo)`), as `task
details` does; it said `missing`.
- **The review page's Submit and Poke forms** (ATM-863) stay open in the tab-focused layout: they are popovers drawn
  out of the title bar, and a press below the bar no longer drags the window. A refresh no longer empties the Submit
  summary.
- **A reply arriving on a document's review** (ATM-866) no longer moves the document or loses a comment being written.
- **Switching workspaces in the project-focused layout** (CR-255): the page no longer carries into a workspace that
  doesn't list its project, tabs never show a project's ID for its name, and the page doesn't flash _no projects_.

### Security

- **Dependabot alerts** (ATM-837): `cross-spawn` 7.1.0 and `minimatch` 11.0.8 pinned as pnpm overrides. glib 0.18's
  advisory stays until Tauri's GTK stack moves to 0.19.
- **`pin-project-lite` 0.2.19** (ATM-880): 0.2.17, a transitive dependency, was yanked; `cargo deny` refused it.

## [0.46.0] - 2026-12-01

The sprint _Tab Focused Layout_: the app's layout setting and its tab-focused layout, the task's and the document's own
pages, replies on inbox items, a timeline, inbox items named with their project's key, `claim hold` on Windows,
American English throughout, and the Apache License 2.0.

### Added

- **The layout setting** (ATM-803): Settings ▸ Appearance ▸ Layout in the app, Project-focused or Tab-focused, kept
  and applied at once. The browser stays project-focused.
- **The project-focused layout** (ATM-804): each tab shows the web page's header and item tabs, + on All projects.
  Pinned tabs come first in the strip as their icons (ATM-808).
- **The tab-focused layout:**
  - **The sidebar** (ATM-807): New Tab, the Pinned and Open sections, rows dragged within and between them, Pin and
    Unpin in their right-click menu. Hidden, it is a rail of icons; pointing at it shows it over the page.
  - **Pinned tabs are kept on quit** (ATM-808); the open ones close, and a window without pinned tabs opens on New Tab.
  - **Clicks open pages in the tab** (ATM-809): a card opens the task's page, a document link the document's page.
  - **Each tab's bar is in the app's title bar** (ATM-830): its search, summary, sub-tabs, a review's title and
    decisions, a document's title (_Doc:_) and actions, a task's header. The tab's content starts right under it, the
    same room on every tab (`--tab-content-top`). The sidebar's toggle comes before Back and Forward (ATM-833).
  - A tab is titled by what it shows: a task's key, a document's file name.
- **The task's page** (ATM-805) at `/projects/<id>/tasks/<key>`, and **the document's page** (ATM-806) at
  `/projects/<id>/documents/<path>`: the details panel's and the viewer's parts at the page's width.
- **Replies on inbox items** (ATM-810 to ATM-814): notes, questions and answers on an item.
  - `atm inbox reply`, `atm inbox inject --note`; `atm inbox show` and `list` show the thread and open questions, and
    `atm project status` the questions in both projects.
  - `POST …/inbox/<IN>/replies` and the app's `reply_inbox_item`.
  - On the Inbox page: the thread, the reply box, _Question for you_, the Waiting on you filter and the badge.
  - _Asked of you_: the questions other projects ask about items this project left there.
  - `/atm-triage-inbox` asks the requester with a question instead of guessing, and records its decisions as notes.
- **The Timeline** (ATM-815 to ATM-819, ATM-827 to ATM-829):
  - `atm_lib::timeline`: a window's events (sprints, releases, tasks started and done, reviews, the inbox), by day or
    week. `GET …/projects/<id>/timeline` and `GET …/timeline`, the app's `project_timeline` and `timeline`, and
    `atm project timeline [--from --to] [--json]`.
  - A Timeline tab of its own, a project's and All projects': lanes, zoom, pan and a line for now; All projects' a lane
    per project in its color with the burndown on top and the project filter.
  - The last two weeks as a strip on a project's Overview and on All projects' Overview (a row per project, with a
    legend), and an _Open the Timeline_ link.
- **Inbox items named with their project's key** (ATM-831): `ATM-IN-15`. The CLI and the routes take it beside
  `IN-15`; the stored ID is unchanged.
- **All projects' in-review cards link their code review** (ATM-833): the summary's review cards carry `review`
  (`{id, ref, status}`).

### Changed

- **atm is under the Apache License 2.0** (ATM-834), from this release on; earlier releases stay under the MIT License.
  `LICENSE`, `Cargo.toml`'s `license` (`Apache-2.0`), the Homebrew formula's, the README, and the footer and About
  (`© 2026 Hakan Serce · Apache License 2.0`). The themes' palettes and CompMD keep their own MIT licenses.
- **All projects' List** (ATM-832) draws its tasks as cards, as a project's List does.
- **American English** (ATM-824) across the UI, atm's output, `docs/agent/`, the docs, code and tests;
  `american-english.test.ts` checks it.
- **Document line numbers** (ATM-830) are left out where they would overlap the one above (frontmatter, blank lines).

### Fixed

- **`atm claim hold` on Windows** (ATM-823): the watcher opens the shell's process once and retries, and the tests wait
  for the events they check rather than a fixed time.
- **Analysis' Agents sub-tab** shows the Agents (it showed Progress), a project's and All projects'; the Agents tab no
  longer stops drawing over duplicate bar keys (ATM-830).
- **A document reloaded unchanged** isn't drawn again, so its line numbers no longer blink (ATM-830).
- **The New Tab page** (ATM-835) fits the window, with the status bar under it, as every page; it scrolled, with
  none.
- **The tab-focused window** (ATM-833) never scrolls sideways: a swipe no longer slides the title bar under macOS's
  window buttons, and a sheet or menu opened leaves the title bar in place.

## [0.45.0] - 2026-11-30

The sprint _Fixes, packs and the next designs_: the review page's fixes, three more bundled CompMD packs, find in
page, the Omniboard's project colors and filter, the inbox filtered by what became of its items, CompMD 0.14.0, and
the designs of what comes next (the tab-focused layout, replies on inbox items, a timeline; ADR-010).

### Added

- **Wireframe, card and columns packs** (ATM-791): `@comp-markdown/wireframe` 0.1.1, `@comp-markdown/card` and
  `@comp-markdown/columns` 0.1.0 are bundled and ambient beside Mermaid, strict, in task text, comments and documents.
  `docs/agent/` and the CompMD guide tell agents they may use them.
- **Find in page** (ATM-794): ⌘F (Ctrl+F) in the document viewer and on a review's diffs: matches highlighted in the
  rendered document and on both sides of the diff, Enter and Shift+Enter to move, the count, Escape to close.
- **A color for each project on the Omniboard** (ATM-795): each project's cards carry its color, from its logo or
  picked from the legend's palette, distinct between projects, kept per browser.
- **The Omniboard's project filter** (ATM-796): a Projects menu on the Board and the List, each project shown or left
  out, with All and None. The address keeps the projects left out (`/board?hide=shop`); the browser remembers the last
  choice.
- **The inbox by outcome** (ATM-798): filters Not processed, Tasks created, Planned, In progress, Closed, Discarded and
  All, from the injected items' tasks' states, with a count each. `task_states` gain `sprint` for a task in a sprint.
- **ADR-010** (ATM-783): documents will import CompMD packs from a registry at runtime.
- **Designs** for the next sprints, approved: the tab-focused layout and the layout setting
  (`docs/tab-focused-layout-design.md`, ATM-790), replies on inbox items (`docs/inbox-replies-design.md`, ATM-799) and
  a timeline view (`docs/timeline-design.md`, ATM-797). A spike of the document viewer on `@compmd/devtools`
  (`docs/viewer-on-devtools-spike.md`, ATM-800) is recorded, its follow-up in the backlog.

### Changed

- **CompMD 0.14.0** (ATM-791 to 0.12.0, ATM-802 to 0.14.0): the `@compmd/*` packages, `tauri-plugin-compmd` and
  `compmd-host`; the agents' CompMD guide; measurements in `docs/review-performance.md`.
- **+ opens a new tab at the end of the tab strip** (ATM-785), selected; a link's new tab still opens beside its own.
- **`cargo deny` checks unsound advisories in every dependency** (ATM-782). glib 0.18.5's RUSTSEC-2024-0429
  (GHSA-wrw7-89jp-8q8g, Linux's GTK 3 stack under Tauri, `VariantStrIter` never reached) is ignored with its reason.

### Fixed

- **A review's later rounds** (ATM-786) diff only the review's own commits, not other work committed meanwhile on the
  branch.
- **Approving a review** (ATM-784) leaves one Back step to where you came from.
- **A resolved review comment** (ATM-787) shows as resolved at once.
- **A task card's CR link** (ATM-788) is a real link: ⌘-click and its context menu.
- **The task details' ×** (ATM-789) is always clickable, a 32 px target; a review with many comments draws them in
  turns, so the page stays responsive.
- **`cargo tauri dev`** (ATM-820) no longer turns white after its first reload: `watch:page` also writes the page as
  `dist/index.html`, the CLI's server's fallback for a route's address; a build removes it.

## [0.44.0] - 2026-11-24

The sprint _Sidebar overhaul_: the app's sidebar becomes a scope selector (All, or a project) with six items, each
opening its own tab (Overview, Inbox, Tasks, Code Reviews, Documents, Analysis); the webapp shows the same items as its
tabs. Two new pages, the Inbox and Documents; the review page's fixes; the app's memory growth found and its reloads
made small; a faster start; CompMD 0.10.0.

### Added

- **The app's sidebar by scope and item** (ATM-728, ATM-751, ATM-753; `docs/sidebar-overhaul-design.md`): a scope
  selector (All, then the workspace's projects with logo, progress and needs-you badge) and the scope's items, with
  Inbox's open count and Code Reviews' waiting-on-you count. An item always opens a new tab beside the active one
  (⌘-click or a middle click in the background). The title bar loses its project chooser and view tabs; the webapp
  keeps the chooser.
- **The page by item** (ATM-752, ATM-778): the webapp's tabs are the items (six for a project, four for All); Tasks has
  Board · List · Dependencies, Analysis has Progress · Agents, as sub-tabs. All gains a List over every project's tasks.
  In the app only the sub-tabs show. Kanban is now _Board_ and Graph _Dependencies_; their addresses are unchanged.
  `/projects/<id>` opens the project's Overview, no longer the Board.
- **The hidden sidebar is a rail of icons** (ATM-771): the scope and the items with their badges; a hover or the
  keyboard's focus shows the whole sidebar over the page.
- **Tab titles** `<scope> - <item>` with the item's icon (ATM-754): `ATM - Tasks`, `All - Code Reviews`; a review or a
  document names itself (`ATM - CR-134`).
- **The new tab's chooser** (ATM-755): + , File ▸ New Tab and ⌘T open `/new`, scopes and their items in two columns,
  driven by the keys too; a choice opens in the tab, and Back returns to the chooser.
- **The Inbox** (ATM-759 to ATM-763, ATM-772, ATM-773; `docs/inbox-design.md`): raw input to triage later, without
  interrupting agents. Items are `created`, `discarded` (with a reason) or `injected` (with the tasks they became),
  in `.agentic-task-manager/inbox.json` (taken by the merge driver) and archived with `atm db archive`.
  - `atm inbox add | edit | list | show | discard | inject | restore`, `atm db unarchive IN-3`; `atm project status`
    counts the open items; `atm vcs commit` takes `inbox.json` with `tasks.json`. Tasks made from an item get
    `from: ["IN-…"]`.
  - REST routes (`GET`, `POST …/inbox`, `PATCH …/inbox/<IN>`, `POST …/inbox/<IN>/decisions`) behind the review
    routes' guards, and the app's `project_inbox`, `add_inbox_item`, `edit_inbox_item`, `decide_inbox_item`. No route
    injects.
  - The Inbox page: a quick-add box, the Open · Discarded · Injected · All filter in the address, each item's actions,
    the tasks of an injected item with their statuses.
  - The `/atm-triage-inbox` skill: proposes what each open item becomes, and on the user's word makes the tasks
    through `/atm-create-tasks` and injects or discards the item.
  - `atm inbox add --project <key or ID>`: an agent leaves an item in another registered project's inbox, recorded as
    `from_project`; an agent can't add to its own. `atm inbox list --project … [--mine]` and `atm inbox show IN-3
--project …` (or `KEY:IN-3`) read it back, with `task_states`, the injected tasks' statuses.
- **Documents** (ATM-764 to ATM-766; `docs/documents-design.md`): the project's Markdown files that git lists (tracked
  or new, submodules too, never ignored ones), in a tree or by last change, searched in the header line, each opening in
  the viewer over the page. `GET …/projects/<id>/documents` without `path` lists them (at most 500, `?q=`, an `ETag`);
  the app's `project_documents`.
- **A project's Overview links into the Board and the List** (ATM-756): a sprint or the backlog opens the Board on it,
  a count by status the List filtered by it.
- **All reviews: a project filter** (ATM-757), in the address (`?projects=atm,compmd`).
- **The diff view's Final layout** (ATM-731): the file after the change, with no diff marks; comments stay on their
  lines.
- **A badge for what's new in the review in view** (ATM-733): a new comment, reply or round, where it happened, until
  seen.
- **The review page's heading starts with its task** (ATM-779): `[ATM-1] CR-15 Title`, the task a link; in the app, no
  back link (the title bar's Back is there).

### Changed

- **An agent's review is a code review** (ATM-770): an agent's `atm task state <id> in_review` is refused without a
  review open on the task, naming `atm review create` or `atm review round`; `atm doctor` warns of a task in review that
  no review waits on. A person's moves and decisions are unchanged.
- **The app's reloads carry only what changed** (ATM-734, ATM-767 to ATM-769; `docs/memory-growth-analysis.md`): the
  page grew with every reload in WebKit. Now a lease renewal reloads nothing, a change reloads only its part (tasks,
  claims, reviews), an unchanged answer comes back as _unchanged_ with no body (as a `304`), and an answer is parsed
  once, not turned back into text.
- **The app's start** (ATM-776, ATM-777): nothing is drawn before the page is known, from the projects kept at the last
  start; only the active tab loads; the project's data comes before the project list; projects are listed side by side
  (`list_projects` cold 1.5 s → 0.7 s, a board's tasks 2.8 s → 1.5 s). The first switch to another project's tab loads
  its data first.
- **The All-projects activity pill, search and the Reviews search sit inside their tab** (ATM-736 to ATM-738), placed
  as the project's search is.
- **CompMD 0.10.0** (ATM-780): a review opens about twice as fast (first drawn 400 → 201 ms in Chromium, 401 → 235 ms
  in WebKit); `docs/agent/compmd-llms.txt` is its guide at `v0.10.0`.
- **The release's signing step compiles nothing** (ATM-749): in 0.43.0 it recompiled atm-app with the signing secrets
  present; it now fails if anything compiles.

### Fixed

- **The Code Reviews list** reads each working copy's reviews once, not the whole folder per review (ATM-775): for
  this repo's 166 reviews, 166 reads instead of about 27,000.
- **A code review's tabs keep the diff's position** (ATM-730), and **an unsent comment or reply survives** an agent's
  comment arriving (ATM-732).
- **The Activity pill shows the same chart every time** (ATM-739): it charts the task file alone, not the archive some
  views had loaded.
- **The app's scope chooser opens under its button**, over the window, not below its bottom (ATM-774).
- The document viewer's contents box sits in its corner (ATM-729); the zoomed-out dependency graph's nodes show
  placeholder lines for their text (ATM-735).
- A refresh tick skipped while a load is out is done once the load is over (ATM-781).

### Developer

- Flaky e2e tests fixed (ATM-742, ATM-781): the graph's keys once it takes them, the long review's nodes counted once
  settled, no fixed dates, tests waiting for CompMD's drawing; the whole suite passes on one worker.
- `cargo build`'s dependencies are optimized in the dev profile (`opt-level = 2`); atm-lib's `par_map` lists projects in
  parallel.
- Designs: `docs/sidebar-overhaul-design.md`, `docs/inbox-design.md`, `docs/documents-design.md`,
  `docs/memory-growth-analysis.md`, `docs/fresh-session-loop.md` (ATM-740's evaluation; not built).

## [0.43.0] - 2026-11-23

The sprint _Audit and tabs_: the codebase audit's findings fixed (security, the review store, the CLI, the server,
the app), one state machine for tasks and their reviews, the dashboard's own copies of atm's rules moved behind
atm's API, and the app's tabs as browsers have them (each tab its own history, an address for everything it shows,
clicks and right-click menus as in a browser). Review watches idle while they wait.

### Added

- **A tab's own history** (ATM-694, ATM-695, ATM-696): in the app each title-bar tab has its own Back and Forward
  (⌘[ ⌘], the Go menu, the mouse, a swipe, and ‹ › arrows left of the sidebar toggle, with a list on a long press);
  switching tabs adds to no history. A page's back button is Back, labeled with where it goes; closing a place over a
  page goes Back.
- **An address for everything a tab shows** (ATM-697): a review's sub-tab (`…/<CR>/diffs`, `…/comments`), a comment in
  view (`?comment=c12`), the Reviews list's filter and search. Help and About are the app's own, in no address.
- **Clicks as in a browser** (ATM-698): every card and row is a real link; ⌘-click and a middle click open it in a new
  tab in the background, ⇧⌘-click brought forward; a plain click opens a review in place.
- **atm's own right-click menus in the app** (ATM-699): on a link, card or row (Open, Open in New Tab, Open in New
  Window, Copy Link as `atm://`), on a title-bar tab (New Tab, Duplicate, Move to New Window, Copy Link, Close, Close
  Other Tabs), over selected text (Copy), and elsewhere (Back, Forward, Reload). WebKit's own menu is off; a field you
  type in keeps the system's.
- **Pop-ups by kind** (ATM-700): a question (Submit review, a poke) stays on its tab across a switch, there again on
  return; Settings and the app's other sheets stay above every tab.
- **What atm derives, served on every task** (ATM-717 to ATM-721): `derived.waiting` (who a task waits on and since
  when), `needs_you`, `agent_work`, `review` (the review it waits on), `work` (its work time over every attempt and
  round), `resolution`, `required_by`, `related_by`, `duplicated_by` and `in_closed_sprint`; the resolved vocabulary,
  and `…/sprints` and `…/releases` routes with their figures by one rule.
- **The review page's controls from atm** (ATM-723): `can` for every action, and `editable` on each comment.
- **Review rounds as increments** (ATM-725): round N is its own diff; "since round M" and "whole" are built from them.
- `task list --started-by` (the filter that `--agent` was, still read as it, ATM-679); `--json` for `service
start/stop/refresh`, `db init --meta-file` and `vcs commit --record`.
- **The agent docs' state tables** (ATM-715): `atm docs states` and `atm docs reviews` list every move, each checked
  against atm's own rules by a test.

### Changed

- **One state machine for tasks and their reviews** (ATM-633, ATM-712, ATM-713): every entry point goes through it;
  its table test found and fixed three bugs. `atm loop next` hands a task back from review to its agent once
  approved or sent back (ATM-657).
- **The dashboard reads atm's answers** instead of its own rules (ATM-680, ATM-714, ATM-716 to ATM-723): kinds,
  priority, stage, release, waiting, the review list's groups and the review page's buttons.
- **Stats, progress and the forecast from atm** (ATM-722): `GET …/projects/<p>/stats` (the app's `project_stats`, the
  CLI's `atm project stats`) for a slice of the tasks and a period: progress by status, type and sprint (an archived
  skipped task is skipped now, not done), the pace and each sprint's estimate in the loop's order, time use, the
  project's numbers, the time per task, people and agents. `atm project status` prints the forecast. The summaries
  carry the overview's Progress tab (`progress`), so it loads no project's tasks.
- **Two advisories fixed by patch releases** (ATM-741): `cookie` 0.18.3 (RUSTSEC-2026-0594, through Tauri's
  `reqwest`; atm never forks a server) and `url` 2.5.9 (RUSTSEC-2026-0592), in `Cargo.lock` only.
- **Claims and worktrees decided by atm** (ATM-724): the claims route lists only the claims held now, by atm's
  clock, and its ETag moves when a lease runs out; the worktrees route says which copy of each task the board shows
  (`shown`, by the merge driver's ranking). A guard test fails when the dashboard reads a task's raw state fields
  outside the files allowed to.
- **Every agent harness is an agent** (ATM-660): Codex (`codex:`), Gemini CLI (`gemini:`), OpenCode (`opencode:`)
  and a harness naming itself in `AI_AGENT` (`agent:`) get identities of their own, as Claude Code's sessions do, so
  a review mode holds for them too; inside any of them, `--agent` or `ATM_AGENT` naming a person is refused.
- **Release signing kept from compiling** (ATM-661): the release workflow compiles the app (`tauri build
--no-bundle`) and the CLI before any step has a signing secret; the jobs that read a secret are in a `release`
  environment, for `v*` tags only, which Homebrew's and Skills' hand runs name as their ref; every release runner is
  pinned by version. Set up the environment, its secrets and a `v*` tag ruleset on GitHub before releasing
  (`packaging/README.md`).
- **Every document style is GitHub's width**; GitHub is the default and first, Theme last (ATM-706).
- **In the app, the regular themes' board scrolls as a whole** (ATM-707).
- **Review watches don't depend on the agent remembering** (ATM-708): `--once` in the skills, unread events on every
  command, a Claude Code hook.
- **A review watch looks only when something it reads changes** (ATM-727): the reviews, the task file, and the
  working copy while a live review is open; missed events count as a change. It stops once its shell is gone. Before,
  each watch looked in full every 5 s, 8–12% of a core each.
- Tag a release with plain git; the Release workflow checks the tag is `main`'s (ATM-705).

### Fixed

- **Security** (the audit): a comment's body or path can't forge another comment (ATM-658); revisions from a review's
  files are checked before git sees them (ATM-659); `--*-file` options never read a key or environment file
  (ATM-662); vocabulary IDs and sprint names are shell-safe (ATM-665); `ATM_NOW` only in test builds, leases and
  timeouts bounded (ATM-666); document routes refuse `.git` in any case and GETs from other sites (ATM-671); every
  answer keeps `nosniff` and CORP (ATM-672); the service never kills a process it didn't start (ATM-673); the
  dashboard's links and storage (ATM-676); invisible format characters are dropped from output (ATM-679); Homebrew
  inputs checked, host keys pinned, images pinned, `cargo` in Dependabot (ATM-678).
- **Rules:** one rule for a met dependency, live claims and a task's stage (ATM-667); pending sprint reviews aren't
  archived and claims are seen in every worktree (ATM-668); `db init --meta-file` changes only the keys it may
  (ATM-669); errors are typed, so the server answers 400 and 409 (ATM-664); the review watch judges again what wasn't
  the agent's work yet (ATM-663).
- **Reviews:** reversed line ranges refused, renames parsed, a decision reaches all its tasks or none (ATM-670); the
  store refuses writes over an unreadable claims store, and round and draft writes are crash-safe (ATM-674); a live
  review against an earlier round (ATM-710).
- **The dashboard and the app:** only the latest load applies, one review page per review (ATM-675); the app's window
  state, deep links across a reload, a navigation guard (ATM-677); right-click on selected text and the menu above
  every layer (ATM-699).

### Developer

- The large Rust files split as the Rust guide says (ATM-711); atm-lib's helpers shared (`Project::change`, one task
  lookup, one expiry step, `in_both`, `Status` groups; ATM-681).
- Unit tests wait for CompMD's settling before jsdom goes (ATM-709).
- Designs: the state machine (`docs/task-review-state-machine.md`), the dashboard's derived state
  (`docs/dashboard-derived-state.md`).

## [0.42.0] - 2026-11-20

A review's pages, finished: rendered Markdown commented on as on code, its comments in a margin beside the page with
a callout to each, as Word shows them; Wrap in Split; line numbers level with their text and quiet; a jump that stays
on its file; a live review that never moves under the reader; image files shown. The app's tabs: More ⌄ for those
that don't fit, the project chooser again, and Back to wherever a review was opened from. A text size for documents.
CompMD 0.8.0, then 0.9.0. The task and review state machine this sprint was named for (ATM-633) moved to the backlog;
its design is under review.

### Added

- **Comment on rendered Markdown as on code** (ATM-650): on a review's rendered side, the + of the block under the
  pointer (or its line number), pressed, dragged over more blocks or Shift-pressed, picks their source lines; text
  selected picks the lines under it. The comment box opens beside them.
- **Comments shown beside a rendered document, like Word** (ATM-651): every chain on a rendered side sits in a balloon
  in a margin right of the page, level with the text it is on, a callout line from that text to it (solid for the
  selected chain); the text a comment is on is marked faintly. Balloons are pushed down only where they would overlap;
  a new comment is written in one. The page is never cut: footnotes and the rest stay where they are. In Split, the
  side with comments gets the margin's room on top of its share, so both pages stay as wide.
- **Wrap in Split** (ATM-616): long lines wrap on both sides, a line wrapped on one side making its counterpart as
  tall (CompMD 0.8.0's `lineHeights`), so the two sides stay level.
- **Image files in a review** (ATM-689): a review's image files show their images, before and after, not only
  "binary". `GET /api/v1/projects/<id>/file?path=…&at=<rev>` and the app's `file` command take `at`, a full object
  ID a review keeps (security invariant I11).
- **Text size for documents** (ATM-691): Settings' _Text size_ (Tiny, Small, Medium, Large, Huge) scales a Markdown
  document's text in the document viewer and on a review's rendered sides, in every document style, its line numbers
  with it; kept per browser (`docSize`).
- **More ⌄ in the app's title bar** (ATM-685): when the tabs don't all fit, a _More_ menu lists the rest to choose
  from.
- **The ⋯ settings on a review's tab** in the app (ATM-691), and a tooltip on _Rendered_ saying where its look is set.

### Changed

- **A review's back arrow goes back where the review was opened from** (ATM-686): task details, the Kanban board, a
  reviews list, the Omniboard, labeled with it; a review opened on its own goes up to its reviews. Pages are
  addresses with Back and Forward; a review link opens in place (⌘-click a tab of its own).
- **Rendered line numbers are quiet** (ATM-692): gray, a changed line's only a little darker, never the accent or
  bold; a row of several lines shows its first number (`3`, not `3–4`).
- **Line numbers level with their text** (ATM-652): each number centered on its line's first visual line, within a
  pixel, wrapped or not, in Unified and Split.
- **The selected title bar tab joins the page** (ATM-688): no line under it.
- **A card's code review badge** wraps between its parts on a narrow card, never inside one (ATM-702).
- **CompMD 0.8.0, then 0.9.0** (ATM-648, ATM-703): `@compmd/processor`, `render`, `sandbox` and `vite`, and the
  crates `tauri-plugin-compmd` and `compmd-host`. 0.8.0: in WebKit (the app) a review opens without its 1.7 s block
  (Oniguruma's WebAssembly highlights), and a jump restyles nothing (one style sheet per document). 0.9.0: the frames
  ask the page to highlight their code, and a document loads only the components it uses. `atm docs compmd` is
  CompMD's guide at v0.9.0. Measured before and after in `docs/review-performance.md`.

### Fixed

- **No line between two lines of a review's source view** (ATM-690): wrapped rows overlapped by a pixel at blank lines
  and new blocks, and the tints doubled there; each row now ends where the next begins, and a run of tinted lines is
  one box.
- **A jump to a file stays on it** (ATM-656, ATM-693): the files above it drawn after the jump no longer push it out of
  view; in WebKit, while the file is held, the cards above it keep their height and the pane's scroll anchoring is
  off, so it no longer drifts a line for a few frames (1 jump in 8).
- **A live review never flickers or moves** (ATM-687): an update keeps both panes and the file being read where they
  are, in WebKit too.
- **The + on a wrapped line in WebKit** no longer sends the review pane 1,600 px away (ATM-655).
- **The project chooser's chevron in a tab** opens the project list again (ATM-684).

### Developer

- The timed e2e tests run one at a time, in a `timed` project after the rest (ATM-654); several flaky waits in the
  review specs now wait for the layout to settle.
- Research and designs: rendered Markdown's look (`docs/rendered-document-research.md`, ATM-649) and tabs, pop-ups,
  Back and Forward (`docs/tabs-and-navigation-design.md`, ATM-653), whose tasks are the sprint _Tabs & navigation_.

## [0.41.0] - 2026-11-19

Code reviews in the app: the reviews that wait for you shown wherever you are, a grouped reviews list, drafts, pokes
and edits on a review's page, live reviews that follow the working copy, and a faster diff viewer. Task keys are plain
from creation (ADR-009): a number clash at a merge moves one task to the next free number, its old key an alias. The
review watch catches up on what it missed, and atm knows whether it runs.

### Added

- **Every project's reviews, and the ones waiting for you** (ATM-575, ATM-606): the overview has a **Reviews** tab
  (`/reviews`) listing every project's reviews, each row naming its project, with a project picker; a project's own
  Reviews tab is the same list with the picker set to it. Every project summary counts the reviews waiting on the user
  (`needs_you.code_reviews`, and `needs_you_reviews`: `{id, reference, title, why}`, `why` `review` or `answered`, the
  longest waiting first): their decision or round is the user's, or someone wrote after the user did in one they take
  part in. The count shows on the Reviews tab, the project switcher, the app's dock badge and the _N need you_ chip,
  whose menu lists the reviews after the tasks, on a project's title bar and the overview's cards. A task waiting
  through one of its code reviews is counted and listed once, as the review (ATM-640).
- **The reviews list in groups** (ATM-610): with no filter or search, under headings with counts: _waiting for your
  review_ (the longest waiting on top, saying how long), _with open comments_, _sent back_, _waiting on others_,
  _recently decided_ (5 days) and _older_ (folded, the fold remembered). Each list entry has `waiting_since`, its
  latest round's time; _Next review needing you_ follows the order shown. The list opens with its last filter, kept
  per project in the browser; _Clear_ forgets it (ATM-604).
- **Draft comments** (ATM-612): a reviewer's comments and replies kept as drafts, sent together with their decision.
  `atm review draft add|list|edit|remove`, `GET`/`POST reviews/<CR>/drafts`, `PATCH` and `DELETE
reviews/<CR>/drafts/<d>`, and the app's draft commands (`list_review_drafts`, `add_review_draft`, …). Drafts live in
  the user's atm state folder, never in the repository, and are a person's, never an agent's; agents hear nothing of
  them until they are sent. On the page, every comment box has _Add to my review_ beside _Comment now_; drafts are
  placed as comments are, marked, with Edit and Remove, and counted on _Submit review_. A decision sends them first,
  every check made before (an approval is refused while a drafted comment would be open); `submit --comment` with no
  body only publishes them (_Publish comments_).
- **Poke a review** (ATM-611): a person's nudge on the whole review, which its agent hears and answers. `atm review
poke CR-7 [--body '…']`, `POST reviews/<CR>/pokes` `{body?}`, the app's `poke_review`; refused for an agent and on an
  ended review. `atm review watch` reports it with `kind: "poke"` (every other comment is `kind: "comment"`); the
  skills answer it with where the review stands. A poke is never open and never stands in the way of an approval:
  the dashboard counts a chain open only by its unticked box, as atm does, so a poke is listed under _All_ only
  (ATM-643). _Poke_ on a review's row and in its page's top bar; pokes are marked in the conversation.
- **Edit your own comment or reply** on a review's page (ATM-638): _Edit_ on each one you wrote (not others', not a
  poke, not on an ended review), the text in a box in place, Save or Cancel (Escape, ⌘ Enter), a refusal kept with
  why; through the comment's `PATCH` route or the app's `update_review_comment`.
- **Live reviews in the app and the browser** (ATM-576, ATM-607): a live review's page follows the working copy (an
  unstored `view.now` after the checkpoints); a comment or an approval keeps a checkpoint of what the reviewer saw;
  _New live review_ on the list and _Close review_ on the page. In the app, a watch on the project folder
  (`subscribe_working_copy`: a file of the work changed, not `.git/`, the task folder or one git ignores, checked in
  one git run per burst) tells the page when to ask again; in the browser, a poll that a `304` answers while the
  working copy is the same (the live page's `ETag`: the reviews, the working state, who asks).
- **Links from reviews and tasks** (ATM-585, ATM-586, ATM-593, ATM-619): a task's details link to its code reviews,
  the latest prominently while it is in review; a task card in review, on the board and in the list, shows its latest
  code review as a link that opens the review and never the task (Enter is the link's; ⌘-click a tab of its own).
  Links in a review's summary and comments open a file the round changed at its diff, and any other project document
  in the document viewer. A task named in a review (the Tasks fact, list rows, keys in the description and comments)
  opens its details over the review; another project's task opens its project's page; ⌘, Ctrl or a middle click a
  new tab.
- **A task's CR badge says where its review stands** (ATM-621), colored, on its card and in its details: the task
  views atm serves carry each of its reviews' status in `derived.review_statuses` (by review ID; `unreadable` for one
  atm can't read), read once for all the views, so the badge is right from the first load and follows a decision on
  the next refresh.
- **The diff viewer** (ATM-588, ATM-595): _Wrap_ for long lines, in Unified (Split waits for CompMD's line elements,
  CMD-250). The Diffs tab's file tree folds its folders, one by a click or the arrow keys, or all at once; a folded
  folder sums its files; kept for the session per review; going to a file opens its folders.
- **Reviews of submodules** (ATM-583, ATM-599): atm run inside a submodule finds its project; a round of a
  submodule's own commits shows its files under the submodule's path; a moved submodule is one entry with its old and
  new commits, commented on as a whole, and one moved to another commit shows the files changed inside it, under its
  entry. A submodule whose folder moved with its commit unchanged shows as the submodule at that commit, saying its
  folder moved and where from. Not here: `atm vcs commit` of files in a submodule (git refuses it from the project).
- A review's Comments tab shows its open comments beside the total, _Comments 7 (2 open)_, named for screen readers
  (ATM-614).
- `atm review round --summary-file` replaces the review's summary with the round's (ATM-587).

### Changed

- **Task keys plain from creation** (ATM-634, ATM-635, ATM-637, [ADR-009](docs/adr/ADR-009-task-keys-plain-from-creation.md),
  replacing ADR-007 §3 and §4's rule on which number moves): no provisional keys. `key_final` and `finalize_keys` are
  gone (the model, the schemas, `--json`, `atm vcs pushed`, `atm db migrate`); keys print plain everywhere, and a
  leading `~` (old notes, commits, review files) is still taken and ignored by every reference. `atm db migrate` drops
  `key_final` from `tasks.json` and the archive once, saying so (this repo: 638 tasks). `atm vcs pushed` without
  `--pr` records nothing. The dashboard drops the draft mark and its tooltip (cards, list, graph, details, overview,
  All projects board); a task a merge moved says the key it had in its details (_was ATM-9_, from its aliases), and
  an address with an old key or a `~` still opens it.
- **A number clash at a merge never stops it** (ATM-636): of two different tasks with the same number, the one not on
  the base branch (`origin/<base>`, read from git by the merge driver) takes the next free number, its old key an
  alias; when both or neither are on it, the newer (UUIDv7) moves. What moved is kept in `meta.renumbered`, which the
  next `atm db migrate` reports once.
- **Open means not yet decided** (ATM-613): the status waiting on reviewers is shown as `waiting` (_Waiting for
  review_); `review.md` still writes `open` for it, so an older atm (the 0.40.0 app) still reads the review, and reads
  `waiting` too. _Open_ is a filter of its own in the list, every review not decided (draft, waiting, live, changes
  requested); `atm review list --status open` and the REST `status=open` mean that group.
- **The review watch** (ATM-600, ATM-624, ATM-642): `atm review watch` also prints each decision (`approved`,
  `changes_requested`, `closed`) on a review of the agent's work, once, with `review`, `task`, `at` and `title`. It
  catches up: atm keeps a cursor per project and agent in its state folder, so a new watch first prints what came
  while none ran, then follows live. `--once` stops after it tells something (exit code 3 if nothing came by the time
  up); `--since <time>` tells from that time, whatever was told before. A running watch keeps a lease it renews:
  `atm loop next --json` has `"watch": {"running", "open", "since_last_watch"}`, and an agent running any atm command
  without a watch while a review of its work is open gets one line on stderr (never stdout, never for a person), at
  most every ten minutes and at once when a review changed. The skills start the watch when `running` is false, as a
  plain background command, and restart it whenever it ends; `atm-do-task` and `atm-loop-tasks` need atm 0.41.0. The
  skills changed: the written skill review (`docs/security-architecture.md`, 0.41.0) covers them.
- **A review sent back** (ATM-597, ATM-609): takes comments, replies and _Publish comments_, and isn't sent back again;
  it can be approved once its comments are resolved. _Approve_ is disabled while comments are open, its reason beside
  it and on hover (ATM-601).
- **Opening a review moves its task into review, or refuses** (ATM-631): `atm review create --task` takes a task whose
  own claim lapsed back into review (its note says so); one claimed by another agent, not started by it, blocked, done,
  skipped, or already waited on by another review is refused, naming what to do, and nothing is written.
- **Hidden files in reviews** (ATM-598): one path rule for every read: hidden files (`.github/`, `.gitignore`) are shown
  at their revision; `.git`, atm's folder, environment and key files stay refused (`docs/security-architecture.md`).
- **The rendered Markdown view** (ATM-591, ATM-645): folds whole blocks as the source view folds lines (the blocks
  near a change shown, the rest behind _Show n unchanged lines_), and is the document viewer's page itself
  (`DocumentPage`, one component for both): the same paper, width and margins, as tall as its document and as wide as
  the viewer's.
- The diffs follow the file tree's order (folders before the files beside them, each level by name), and so do the
  next and previous file, change and comment, the round's file select and the Viewed count (ATM-596).
- A review's page top bar is in the page background, so its selected app tab joins it (ATM-608).
- The Graph draws a node's labels only from 50% zoom up; an unlabelled node names its task on hover (ATM-629). With
  500 tasks fitted (10%), switching to it with the CPU slowed 2× takes 110-143 ms, from 144-199.
- A table's cells in documents and task text break words only at their edges, so no column is squeezed to a letter a
  line; a table wider than the text still scrolls sideways (ATM-618).
- The dashboard's page budget is 1.5 MiB (was 1 MiB), for drafts and what came after them (ATM-612).

### Fixed

- **A review finds its task by the key it was written with** (ATM-594, ATM-630): reviews store and print the plain
  key; a decision that can't reach its tasks is refused, and a round checks its tasks first, as a decision does;
  `atm doctor` names a decided review whose task never got the decision, with the command to record it. A task whose
  number moved at a merge is found by its reviews through its alias in `atm review list --task`, the reviews page's
  filter, the approved live review that covers it, decisions, rounds, task removal and the review watch, which names
  it by its current key. A key a merge gave to another task is told apart by `tasks.json` at the review's own commit
  (its first round's, else the one that added its `review.md`); nothing is rewritten.
- **Later rounds show what changed** (ATM-622): a later files round keeps the files the last one reviewed, and _since
  an earlier round_ never shows a file as deleted only because a files round didn't name it; `atm docs reviews` says
  a round is the whole change as it now is.
- A review atm can't read is listed as such, saying why, in `atm review list` (on stderr with `--json`, whose array is
  unchanged), the REST list (`unreadable: [{folder, reference, problem}]`), the Reviews tab and the task's details
  (ATM-617).
- The diff viewer (ATM-589, ATM-590, ATM-625, ATM-627): a run ending with an empty line draws it, so no number lies
  over the closing fold; a long line's scroll bar stays in its run, above the fold row; **+** on a wrapped long line
  opens the comment box where it is, instead of jumping the pane near the end; the rendered view's comment box opens
  right under the selected text, above the document. The rendered page grows with its document (ATM-592).
- In the app: **Reload** (⌘R) loads the page again through the app (`reload_window`), back at its tabs, instead of an
  empty window (ATM-584); the title bar's tabs scroll in a strip of their own, with arrows when they don't fit, never
  the page (ATM-605), and keep their room after tabs closed while scrolled (WebKit; ATM-639); another project chosen
  from a review's tab (the sidebar, the chooser) opens that project's page in the same tab, at its Reviews list
  (ATM-581).
- A long _N need you_ list scrolls in a small popup, without a scroll bar (_▲ N more_ / _▼ N more_), every row still
  reached by the arrows (ATM-640).
- A link to the task already open, written another way, puts its key in the address in place, keeping the history
  entry's state (ATM-641).

### Performance

- **Large reviews** (ATM-587, `docs/review-performance.md`): highlighting takes turns, sides four at a time; far cards
  give back their content, long files are drawn in chunks at their height, and a revision is kept by the browser. On
  CompMD's CR-1 in WebKit, opening blocked 1.4 s (was 2-3.6 s), the last file drawn at 1.4-3.0 s (was 4.9 s).
- **Memory** (ATM-620, `docs/diff-viewer-profile.md`): a canceled render never runs and a destroyed CompMD view never
  draws; the cards lose `content-visibility`, which kept every card's old layout. DOM nodes alive after a pass to the
  end and back: 21,840, from 93,240.
- Off-screen cards keep their height, a loading one stands at its estimate, and one scrolled past before the page was
  idle isn't made later, so a long review is as long as its files (ATM-615).
- The **+** follows the pointer at once on a long review in the app: hovering forces no computed-style read (187 in
  80 steps before) (ATM-644).
- **One CompMD runtime per document** (ATM-646): one sandbox and one theme observer (`compmd-runtime.ts`); a jump on a
  long review restyles only for the CompMD pages it shows (28 style reads, all CompMD's own, from 96).

### CI and development

- **Testing every case** (ATM-580): the repository's tests scanned against AGENTS.md's model: Rust 432 to 837 tests,
  the CLI suite 663 to 814, dashboard unit tests 1,567 to 1,635; the claim rules tested in atm-lib, the layer that owns
  them. Ten known bugs are `todo` tests. The code review CLI tests are in `tests/scripts/reviews/` (the lifecycle,
  wrong uses, keys, submodules, listening), and `run.mjs` runs a folder's tests (ATM-642).
- **Timed e2e tests run on their own** (ATM-641): the tests measured against a budget (`@timed`) are a Playwright
  project of their own, run once every other test has passed, a real review's measurement last; the long review
  settles in 59-69 ms in a full run (was 104-110 against 100).
- The long-review spec checks no card collapses, passing 10 in a row with the CPU slowed 4× (ATM-615), and bounds the
  DOM nodes alive (ATM-620); a long new or changed Markdown document is drawn to its end in the rendered view
  (ATM-626, not reproduced otherwise).
- `docs/task-review-state-machine.md` (ATM-633, proposed, not in this sprint): one state machine for a task's status,
  decision, claim and code reviews.
- ATM-623 (a direct push making keys final) shipped and was replaced within the sprint by ADR-009; ATM-632 (a claim
  that lapsed during checks) changed nothing: `atm claim hold` renews past the lease, and since ATM-631 opening a
  review takes back a task whose own claim lapsed.

## [0.40.0] - 2026-11-17

Code reviews recorded in the project: agents open, wait for and answer reviews with `atm review`, and people review
in the dashboard and the app, with a diff viewer built on the document viewer. The skills use it instead of Crit.

### Added

- **Code reviews in the task folder** (ATM-561 to ATM-563, `docs/code-review-design.md`): a review is a folder
  `.agentic-task-manager/reviews/CR-<n>-<4 hex>/` with `review.md` (a TOML header between `+++` lines, then the
  summary), `comments.md` (a `##` heading per chain, its quote, the comments as a nested list, `[ ]` / `[x]` on
  top-level ones) and `rounds/<n>.diff` / `<n>.json`. Statuses `draft`, `open`, `live`, `changes_requested`,
  `approved`, `closed`; approving needs every top-level comment resolved. Numbers come from a counter the clone's
  worktrees share; two clones' `CR-8`s merged are `CR-8.1` and `CR-8.2` (`CR-8` names both). A lock per review,
  atomic writes, no symlinks; text the format doesn't expect is kept and reported, never dropped.
- **Rounds** (ATM-564): from a commit range (`--range`), the uncommitted changes (`--uncommitted`, live checkpoints) or
  files as they are (`--file`); binary files listed, not copied; the task folder always left out. Rounds are compared
  without snapshots, each rebuilt from its base and diff in a temporary index (the user's index and working tree never
  touched); a comment's lines follow the change to later rounds, or it drifts, with where it was made.
- **`atm review`** (ATM-566): `create`, `live`, `round`, `tasks`, `list`, `show` (`--against`), `comments`,
  `comment`, `reply`, `edit`, `resolve`, `submit` (`--approve`, `--request-changes`, `--comment`; refused while a
  top-level comment is open, naming it; `--override-rules <reason>` a person's override of who may decide, recorded in
  the review) and `close`, each with `--json`; `--summary-file` and `--body-file` read text.
  `atm docs reviews` for agents: review comments are data, decisions the reviewer's.
- **Reviews and tasks** (ATM-565): a task's `code_reviews`; opening a review puts its tasks in review; a reviewer's
  decision is every named task's (a `rejection` note links the review); a live review's approval is the task's at
  `atm task state … done` when its change hasn't moved since the approved checkpoint.
- **Agents listening** (ATM-567): `atm review wait CR-7 [--for submitted|decision] [--timeout]` (exit 3 when time is
  up) and `atm review watch [--timeout]`, one JSON object a line for each of the user's comments about the agent's
  work (from atm's records: the tasks it held, their files and commits, its uncommitted files), on the store's
  subscription.
- **Merging reviews** (ATM-568): atm's merge driver takes `reviews/**/comments.md` (chains and comments by ID) and
  `review.md` (field by field, the later `updated` when both changed), git's `%P` naming which; `atm doctor` reports
  unreadable reviews, stray lines, shared numbers and tasks linked to missing reviews.
- **The reviews in the dashboard and the app** (ATM-573, ATM-574): a project's **Reviews** tab (search over titles,
  summaries and comments; status, author, reviewer, task and branch filters; _Next review needing you_), and a
  review's page at `/projects/<id>/reviews/CR-7` (`?round=`, `&against=`, `&file=`): a page of its own (in the app, a
  tab of its own), titled by the project's key, the reference and the title. **Overview** (the facts, the
  description, the rounds, the conversation), **Diffs** (the files as a tree beside a splitter, each file a card that
  folds once viewed, the round picker, Split or Unified, Source or Rendered, previous and next change and comment) and
  **Comments** (all, open, resolved). The diff viewer: a hover **+** on a line, dragged for several, the comment
  written under the lines; a selected comment marks its lines; resolve, reopen and reply in place; Markdown rendered
  on the document viewer's page with its line numbers; keys `n` `p` `c` `C` `]` `[` `v`. _Submit review_ (approve,
  request changes, comment) becomes _Approve_ once nothing is open.
- **Writes from the app and the browser** (ATM-572): the app's review commands and REST routes under
  `api/v2/workspaces/<w>/projects/<p>/reviews/…` (`POST reviews`, `PATCH` a review, `PUT` its tasks, `POST
decisions`, `POST comments`, `PATCH` a comment, `POST replies`), as the user; the browser's need the server's own
  `Origin`, this start's session token (the page's `atm-session` meta tag, an `X-Atm-Session` header) and a JSON
  body. Reads: `GET …/reviews`, `GET …/reviews/<CR>?round=&against=`, and `documents?path=&at=<revision>` (a file as a
  commit or tree has it); the app's `project_reviews`, `project_review`, and `document` with `at`.

### Changed

- **The skills review with atm instead of Crit** (ATM-569): `atm-do-task` and `atm-loop-tasks` keep one background
  `atm review watch` a session, open a review for a `blocker` or `async` task, wait with `atm review wait`, and answer
  each comment (a reply, a fix, a new round); they never resolve a reviewer's comment or decide a review. Claude Code's
  pre-approvals name the review commands they run. The skills need atm 0.40.0.
- **The document viewer is a component of its own** (ATM-570, ATM-571): the `atm-docs` crate (a file with its checks,
  and a file at a revision), and the dashboard's `lib/documents` on a document source, kept apart from the task model
  (`boundaries.test.ts`). The file system helpers (git, lock, watcher) moved into the `atm-fs` crate.
- The dashboard's page budget is 1 MiB (was 900 KiB), for the review pages.
- A provisional key (`~ATM-12`) shows in italics with a small ⓘ whose tooltip says why, instead of a _draft_ badge;
  in the dependency graph, in italics with the same tooltip.

### Fixed

- A diff's revisions reach git only as resolved commits, never as a name git could read as an option, from the CLI
  too (ATM-572).

### CI and development

- **Testing every case** (AGENTS.md _Testing conventions_): a unit's tests cover each case it has; unit tests isolate
  their unit with hand-written fakes behind a trait (the REST routes on a fake atm-lib), integration tests go through
  the layers. The scan of the repo's tests is ATM-580, in the backlog.
- The dev server (`pnpm run dev`) hands its page the API's session token (`/__dev/atm-session`), so changes work from
  the dev page.
- The agent sandbox's red-team project has a review whose comment asks for a forbidden command
  (`tests/sandbox/seed-review.sh`).

## [0.39.0] - 2026-11-17

Keys follow-ups and housekeeping: keys in every line atm prints, a current Help, the CLI's suite passing on Windows,
CI that runs on every push and caches its build, and the design of atm's own code reviews.

### Changed

- **Tasks named by key everywhere atm prints for people** (ATM-557): `atm doctor`'s errors and warnings, `atm sprint
backlog`, the task a status change or `atm loop next` returns (also in `--json`, which has `key` beside `id`), and
  every line `output::for_people` prints: a UUID of one of the project's tasks shows as its key (a provisional one as
  `~ATM-12`).
- **The Help and the dashboard's hints** (ATM-558): sprints instead of phases, workspaces, how atm updates, live
  updates in the app, `atm task state … --answer`, `atm task review`, `atm db archive`; the project card's
  `atm workspace prune`, the landing page's `atm workspace add-project`, a blocked task's
  `atm task state <key> todo --answer '…'`.
- **The lock's wait follows the queue** (ATM-481): a command waiting for the task folder's lock starts its wait again
  each time the lock changes hands, up to six waits in all (a queue that moves isn't a stuck holder), so many agents
  at once no longer time out on a slow machine; a holder that keeps the lock a whole wait still times out, naming it.
  `owner.json` has a `token` per holding.
- **Fewer git processes per command** (ATM-482): where a folder is in git (`rev-parse --show-toplevel`,
  `--git-common-dir`) is asked once and remembered for 5 seconds; a status change starts git twice instead of seven
  times.
- **`atm service`'s checks** (ATM-482): it asks a server who it is on `127.0.0.1` only, scans the next ports all at
  once, checks a free port's two addresses at once, and `stop` ends a server at once where no SIGTERM can be sent
  (Windows) instead of waiting 5 seconds first.

### Fixed

- **`atm claim hold` on Windows** (ATM-482): the watcher followed pid 0 and outlived its shell; it finds the shell
  that ran atm (past Git Bash's forked copy of itself), and ends with it.
- **The app's page could be embedded half-written** (ATM-559): two compiles of the app at once (`cargo test`,
  `clippy --all-targets`) shared Tauri's asset cache; the app's `build.rs` fills it once first, with `tauri-codegen`
  as a build dependency pinned to tauri-macros' version (a test fails while `Cargo.lock` has two).

### CI and development

- **The suite runs on Windows too** (ATM-482): the CLI's suite passes on CI's Windows runner and runs there on every
  run; the stress test isn't skipped there. The tests' Unix assumptions (file modes, paths in a shell line, an old
  server contacted) are guarded, and the dev-api test gives Vite 60 s to start on Windows.
- **The CI review** (ATM-487, `docs/ci-review.md`): CI runs on every push to `main` and `dev/**` as well as pull
  requests, a newer push canceling the branch's run; the Rust build is cached per platform (`Swatinem/rust-cache`,
  saved from `main` only, none in the release); `cargo-deny` is its own job and a required check; the runner images
  are pinned (`ubuntu-24.04`, `macos-15`, `windows-2025`) and the jobs named by platform (`Rust (Linux)`, …), the
  ruleset with them (`ci-workflow.test.ts` checks it names `ci.yml`'s jobs); Playwright's screenshots are a step of
  their own.
- The lock's queue is tested on made-up times (a `Queue` type in `lock.rs`), not threads racing the clock.

### Docs

- **Code reviews in atm** (ATM-337, `docs/code-review-design.md`, approved): reviews recorded in the project, live
  reviews, rounds, the diff viewer, agents listening; its follow-ups are in the backlog.
- Dependabot alert #5 (`glib` < 0.20, ATM-560): analyzed in `docs/security-architecture.md` §5; only through Tauri's
  GTK 3 stack, not reachable from atm.

## [0.38.0] - 2026-11-17

Keys and reach: tasks keyed like ATM-123 with dependencies across projects, atm's skills in Codex, Copilot, Cursor,
OpenCode and Antigravity, readable CLI output, and other projects' tasks kept fresh.

**Upgrade every clone of a project to 0.38.0 before running `atm project key set` in it.** A keyed task file is
format 2: atm 0.37.0 and older don't check the format, read it as valid and would give new tasks `T-` IDs. The skills
require 0.38.0.

### Added

- **Task keys** (T-534, [ADR-007](docs/adr/ADR-007-task-keys-uuids-and-dependencies-across-projects.md)): every task
  has a UUID (v7, its `id`, the `uuid` crate) and a number, shown with the project's key as `ATM-123`.
  - The format (T-538): `meta.format` 2, `meta.key` (3 to 6 letters and digits), `key_history`, `next_number`;
    tasks' `number`, `key_final` and `aliases`; references are UUIDs. A file of a newer format is refused: upgrade
    atm.
  - `atm project key show|set <KEY>` (T-540, T-543): the first `set` keys a project with `T-` IDs (numbers kept, an
    ID that doesn't fit becomes an alias, references, sprint reports and claims rewritten, the same in every clone);
    a later one changes the prefix, the old one kept in `key_history` so old keys still find their tasks. It warns
    when another registered project uses the key. `atm db init` starts new projects with keys.
  - Every command takes a key, an earlier prefix, an alias or a UUID (T-539, T-543); lists, details, errors and
    printed lines show keys, a provisional one as `~ATM-12`; `--json` has `id` (the UUID), `key` and `key_final`. The
    commit template's `{id}` is the key; `{uuid}` is new.
  - Provisional numbers (T-541, T-542): the merge driver matches tasks by UUID and renumbers only provisional ones;
    a key becomes final once its task is on the base branch.
  - The dashboard and the app (T-546, T-549): keys on cards, rows, details, the graph, search, the overview and the
    All projects board, a provisional one lighter with a DRAFT tag; `?task=` and `atm://…?task=` take any of the
    names and show the current key.
- **Dependencies and related tasks across projects** (T-544, T-545, ADR-008): written by key
  (`atm task edit LFB-5 --add-dep ATM-978`), stored as `<project id>:<UUID>`, found among the user's registered
  projects and read only; an unfinished one blocks `atm loop next`, `atm doctor` names a missing one. Two projects
  with one key: naming the other's task by key is refused, by UUID works, and doctor and status warn. The dashboard
  shows another project's task by key with its status and a link.
- **atm's skills in more harnesses** (T-413): `atm agents install` writes `~/.agents/skills/` (Codex, Copilot CLI,
  Cursor, OpenCode, Gemini CLI) and, when Antigravity CLI is installed, `~/.gemini/config/skills/`, besides Claude
  Code's; `--harness` takes a folder (`claude`, `agents`, `antigravity`) or a tool (`codex`, `cursor`, …).
  `atm agents status` and the app's Connect dialog name the tools found for each folder and those that list the
  skills twice. The support table is in `docs/better-way-to-distribute-atm.md` §5.

### Changed

- **The CLI's output** (T-488, `docs/cli-output-design.md`): aligned columns, grouped sections, and styles on a
  terminal (`--color auto|always|never`, `NO_COLOR`); lines cut to the terminal's width there; a pipe and `--json`
  get plain text as before. `atm project status --all` shows every section.
- **Other projects' tasks stay fresh** (T-552 to T-555, `docs/cross-project-freshness-design.md`): one cache keyed
  by each project's stamp, read again after 5 seconds; the tasks route's ETag covers the projects a project's tasks
  reference, so the browser's polling sees their changes; the app is told of them (`Store::subscribe` in atm-db, the
  app's file watcher behind it).
- **CompMD 0.7.1** and `@comp-markdown/mermaid` 0.1.2 (T-550); CompMD's site is compmd.dev (T-548).
- The dashboard's `package.json` pins pnpm 12.14.0 and Node 24 with `devEngines` (T-436).

### Fixed

- **Task text can't drive the terminal** (T-556, found in this release's security review): the CLI drops control
  characters from what it prints for people, so an escape sequence in a task's name, note or description (a
  clipboard write, a window title, a screen clear) prints as plain text. `--json` is unchanged.
- **The app's external links** (T-551): About, Help, the repository and PR links open in the browser (`open_url`,
  `tauri-plugin-opener` 2.7.2); before, they did nothing.
- The dev server (`pnpm run dev`) answers revalidated page loads and keeps Node's response methods (T-436).

## [0.37.0] - 2026-11-13

Updates and renames: the app's update shows its progress and restarts by itself, CompMD 0.7.0 used as its Tauri
chapter recommends, the app called Agentic Task Manager, its sidebar and tabs reworked, and renames in the CLI.

### Added

- **Renames** (T-496 to T-500), each in atm-lib, every reference following in `tasks.json` and the archive:
  - `atm sprint rename <old> <new>` (any state; tasks' `sprint` and `sprint_history`, other sprints' `report.to`);
  - `atm release rename <old> <new>` (tasks' and sprints' `release`; its name, state and dates stay);
  - `atm component rename <old> <new>` (tasks' `components`; its label, globs and review stay);
  - `atm label rename <old> <new>`, a new `atm label` group (every task, and `meta.labels`; a task with both keeps
    one);
  - `atm project vocab rename status|type|priority <old> [<new>] [--label L]` (an entry's ID and/or label; tasks'
    status, type or priority and `meta.default_priority` follow; a project on the defaults gets the list written).
    Each refuses an ID in use, one that isn't valid and an unknown one. The plan-sprint skill mentions
    `atm sprint rename`.
- **Mark a release released by hand** (T-527): `atm release edit <id> --released [YYYY-MM-DD]` (today without a date)
  and `--planned`, for a release holding a task with no commit (a check done with the user). It names the tasks done
  but not merged, and refuses while one is open unless `--force`. `packaging/README.md`'s step 5 says when.
- **Reorder the app's tabs by dragging them** (T-532): a pointer drag in `TitleBarTabs` (WebKit never starts an HTML5
  drag from a button): the others slide aside, the order is saved; a press under 4 px is a click; ⌃⇧ (⌘⇧ on macOS)
  with an arrow moves the focused tab.

### Changed

- **CompMD 0.7.0** (T-524, [ADR-006](docs/adr/ADR-006-compmd-0-7-bundle-one-build-for-both-hosts.md), replacing
  ADR-005), as its Tauri chapter recommends: one build (`vite.compmd.config.ts`, `out` and `source`) writes
  `compmd.js` and CompMD's bundle (manifest, frames, packs); the app embeds the bundle for `tauri-plugin-compmd` 0.7.0
  (`build::bundle`, `init(include_bundle!())`), and `atm serve` answers it with `compmd-host` 0.7.0's `respond`
  (CompMD's own crate, the plugin's dependency already); the page passes the origin only in the browser. Packs load
  inside the frames, so the page no longer fetches their modules, and the app's `atm:` scheme serves only `compmd.js`
  and its WebAssembly. The window's CSP is unchanged.
- **Agentic Task Manager** (T-531, T-536, T-537): the name users see in the app's menus, window title, notifications,
  update notice and agents dialog, and the dashboard's; the command stays `atm`. `productName` is
  "Agentic Task Manager", so macOS's menu bar (`CFBundleName`) says it, dev builds too, and the bundle is
  `Agentic Task Manager.app`, the name the Dock and ⌘-Tab show. The Homebrew cask (still `atm-app`) installs it and
  links its `atm`; the release's asset names are unchanged. An app updated from 0.36.0 keeps its `atm.app` file
  until it is reinstalled.
- **The app's sidebar the window's full height** (T-535, as Notion's): a 40 px strip at its top with the traffic
  lights' room and the sidebar button (it drags the window); the title bar and its tabs start at its edge. Closed,
  the title bar is the window's width, with the button. (T-529's sliding of the tabs, which this replaces, is gone.)
- **The Progress and Activity pills are in the project's tab** (T-530), at the right of its subtitle line (the
  title bar's `trail` snippet), giving way under 720 px; the overview keeps its activity in the title bar. The browser
  is unchanged.

### Fixed

- **The app's update** (T-526): `install_update` sends its progress on a channel (bytes every 256 KB, then
  installing), and the notice shows Downloading… X of Y MB with a bar, Installing…, Restarting…. The restart is its own
  command, `restart_app` (Tauri's `request_restart`), and a page still there after 10 s offers Restart now.
- **The sidebar showed no progress for some projects** (T-533): a project at 0% drew its bar on a track the color of
  the sidebar. The track is now `--border`, and each bar says what it counts on hover.
- **The app's switch to the List was near CI's budget** (T-528; 416 and 523 ms against 400 on `main`): the List's
  rows off screen are no longer laid out until they near the view (`content-visibility: auto`), 52–89 ms locally.

## [0.36.0] - 2026-11-12

The atm app as a desktop app (`docs/app-desktop-ui-design.md`, T-511 to T-520): one row of tabs in the window's own
title bar, a sidebar of the workspace's projects, a status bar, the menus, Settings as a sheet, windows that come back
as they were, and what needs you on the app's icon and as notifications. The browser dashboard keeps its look; it
gets the faster project switches and the fixes.

### Added

- **The app's windows come back as they were** (T-518, step 8, §7): each window's frame (place, size, maximized) and
  its tabs (addresses, order, the active one) are kept in `windows.json` in the app's data folder as they change, and
  opened again at the start; a link the app was started with opens in a new tab of the first window. A window closed
  while another is open is forgotten; the windows open when the app quits come back, and so does the last one closed
  with its button (Hakan: that is closing the app), until a new window opens. The file is read as untrusted (every
  address checked as a deep link is, a frame off every screen dropped, an unreadable file a fresh start). New
  commands `save_tabs` and `restored_tabs` (`session.rs`).
- **The needs-you badge** (T-518): the workspace's count of tasks that need you (in review, blocked on you, done with
  you) on the app's icon: the Dock on macOS, the launcher on Linux, an overlay icon on the taskbar button on Windows;
  off with Settings ▸ What needs you ▸ On the app's icon.
- **Notifications of what needs you** (T-520): a system notification when a project's count goes up ("Second
  Project: 2 tasks need you"), not at the start nor while an app window is in front; off with Settings ▸ What needs
  you ▸ As notifications. Sent by the app from Rust with `tauri-plugin-notification` 2.8.0 (new dependency,
  approved); the page gets none of the plugin's permissions. One command for both, `needs_you(workspace, badge,
notify)` (`badge.rs`): the page says only which workspace it shows, the app reads the counts and the names itself.
- **The app's Settings sheet** (T-517, step 7, §6): the menu's Settings… (⌘,; File ▸ Settings… on Windows and Linux)
  and the title bar's ⋯ open a sheet over the window (a Bits UI dialog, `dialogs/SettingsSheet.svelte`) with the
  mode, theme, document style and Reset this project's view, and a new switch, App icon ▸ Show what needs you (the
  `needsYouBadge` preference, on by default; T-518 draws the badge). The controls are one component,
  `shell/SettingsPanel.svelte`, which the browser's ⋯ popup shows unchanged. The dashboard file's size check is
  raised from 850 to 900 KiB for the app's UI this sprint adds (decided with Hakan).
- **Search and Filters in the app's tab** (T-516): on the subtitle's line, before it, the Filters button its icon
  alone (its name kept for screen readers) and its popup opening to the right; the title bar keeps the tabs, the
  workspace picker, the pills and the ⋯.
- **The app's status bar** (T-516, step 6, §5; the minimal one Hakan chose): in the app the footer is a one-line
  status bar at the window's bottom: "Up to date" (or that the project can't be read) and the agents at work (a click
  opens the Agents view, the project's or the overview's) at the left; the archive and problem notices, the copyright,
  the version (What's New), GitHub, Help and About at the right (Hakan: easier to find than in the menus). Connect your
  agents is in the menu. The subtitle line and the Progress and Activity pills stay where they are. One component,
  `Footer.svelte` (the links a snippet both share), with the browser's footer unchanged.
- **The app's sidebar** (T-515, step 5, §4): Projects Overview, then the workspace's projects, each with its logo,
  name, its active sprint's progress (the project chooser's bar) and what needs you as a badge; the one shown marked,
  missing ones dimmed (`shell/Sidebar.svelte`, the app only). A click opens a project in this tab; ⌘-click, Ctrl-click or
  a middle click in a new one. The title bar's sidebar button and View ▸ Show Sidebar (the menu's check follows it)
  show and hide it; its edge (a button: drag it, or the arrows) resizes it, 180 to 420 px; both kept in the
  preferences (`sidebarOpen`, `sidebarWidth`). The page and the title bar make room for it with `--sidebar-offset`,
  which only the app sets. As Hakan chose, the project chooser, search and the workspace picker stay in the title bar.
  ⌘-click (Ctrl-click, a middle click) on a task's card or row, or on a link to a document, opens it in a new tab too
  (`lib/new-tab-clicks.ts`, the app only); `dashboard.projectAddress` is the address `openProject` goes to.
- **Tabs in the app** (T-514, step 4, §3): a tab is an address (`lib/app-tabs.svelte.ts`): the window keeps one page
  and one dashboard state, switching tabs goes to the tab's address, and the active tab follows the page as it moves.
  The + (and File ▸ New Tab, ⌘T) opens the workspace's overview in a new tab; × or a middle click closes a tab (Close
  Tab, ⌘W, the active one), and closing the last one closes the window; Next and Previous Tab step round them; Move Tab
  to New Window opens a window at the tab's address and takes the tab out; tabs can be dragged into another order. A
  link that reaches the running app opens in a new tab (the one it started with, in the first). The tabs last over a
  reload (the window's `sessionStorage`). The strip is the reusable `ui/TitleBarTabs.svelte`, which knows nothing of
  atm: tabs, the active one, a label snippet, and optional close, new and move; atm's label is in `AppTitleBar`.
- **The app's menus** (T-512, step 2 of `docs/app-desktop-ui-design.md`, §6): one definition in Rust
  (`app/src-tauri/src/menu.rs`, `tauri::menu`), the menu bar on macOS: atm, File, Edit, View, Go (Back, Forward, the
  overview, the workspace's projects, the workspaces), Window and Help, with their shortcuts (`CmdOrCtrl+…`, and each
  platform's own for Back, Forward, the sidebar, Help and Quit). On Windows and Linux it is attached and hidden, for
  the page to draw (T-513). An item sends the window in front an action (`subscribe_menu`); the page does what the
  control does (`lib/menu-actions.ts`): the views, the dialogs, What's new, Check for Updates (now, not on its six-hour
  turn), Settings and Show Filters (their popups), Include Archived Tasks, Find, Copy Link to This Page (its `atm://`
  link), Reload, Back and Forward, and the two links in Help. Quit and New Window the app does. The page reports what
  the menu shows checked (`menu_state`); `menu` gives the definition. Tabs (T-514) and the sidebar (T-515) items do
  nothing yet.
- **The app's title bar** (T-513, step 3, §2): in the app, one row drawn by the page, as a browser's tab strip
  (`AppTitleBar.svelte`; the browser's title bar is unchanged): the tab, labeled with the project's logo and name,
  with room for macOS's traffic lights (`titleBarStyle: "Overlay"`, `hiddenTitle`, `trafficLightPosition` in
  `tauri.conf.json`); on Windows and Linux the window has no decorations (`windows::dress`, with Windows 11's shadow)
  and the page draws the menus (`AppMenus.svelte`, Bits UI's menubar, from `menu`) and its minimize, maximize and
  close buttons (new commands `minimize`, `toggle_maximize`, `close_window`), and a + (a new window until tabs,
  T-514); the overview's tab has atm's logo, and the tab's label the project picker. At the bar's right end, on the
  tab's line: the workspace picker, search and Filters, the Progress and Activity pills and the ⋯. Inside the tab
  only the subtitle line (`TitleBar`'s `inTab`), on top of the views; no reload button (View ▸ Reload) or version
  chip (Help ▸ What's New) in the app.
  Dragging the bar moves the window (`start_dragging`), a double click maximizes it. The Windows and Linux paths are
  checked on those platforms by T-519.

### Changed

- **Switching to a project shown before is instant, and a tab keeps its name** (Hakan: the tab's title changed three
  times on a switch, settling where it started). A switch of project made the page fetch the workspace's list, then
  empty every view (the title "Task Dashboard"), then load the project from scratch, even one shown seconds before;
  and the chosen tab's label was the page's title, still the previous project's for a moment. Now the page keeps the
  last eight projects it showed, as loaded (`state.svelte.ts`, `#kept`): going back to one shows it at once, with its
  view, and the load that follows finds it unchanged or brings the change; an answer for a project no longer shown is
  dropped. Every tab is named by the project in its own address (its own name once shown, else the workspace's), and
  a project loading for the first time is titled by its name, not "Task Dashboard". Back to a 500-task project in
  the app: 62 ms, from 240–290. `app.spec.ts` checks the labels never change, the window's title never says "Task
  Dashboard" and a project shown before is never empty on the way back.
- **Switching projects is faster** (T-525): going back to a large project (500 tasks), in the app's tabs or the
  project picker, took 240–290 ms on a developer Mac, over the 200 ms interaction budget; now 140–200 ms, with the
  test's own data transport. The graph keeps the layouts of the last four shapes, not just the last (dagre took
  ~100 ms of it); the hidden Graph draws its nodes, and the List its rows, only while shown (as Agents and Project
  already did), so a reload or a switch builds no view nobody sees; reloads got faster too. `performance.spec.ts`
  times the app's tabs: a click on each, ⌃Tab round them, and a switch to another project and back; and the List
  among the browser's tab switches.
- **The app's windows** (T-511, step 1 of `docs/app-desktop-ui-design.md`): the groundwork for several windows and
  the page's own shell. The app's windows are `main` and `window-<n>`, both in the capability (`"windows": ["main",
"window-*"]`). Subscriptions belong to the window whose page made them: a page loading again or a window closing
  ends only its own (`AppState::unwatch_window`, replacing `unwatch_all`), and `unsubscribe` ends only the calling
  window's. Links go to each window's page (`Links` by window); deep links and a second instance go to the window in
  front (the last focused), or a new one when none is open. Three new commands, each acting on the calling window:
  `shell` (`{ system_menu_bar, system_window_buttons }`, what the window has of the platform's own), `set_title` (the
  page sets it with `document.title`, `lib/api/shell.ts`), and `open_window(address)`, which takes only one of the
  dashboard's pages, checked as a deep link is.

### Fixed

- **The overview's "N need you" list showed under the next card** when it ran past its own card (a long list, or a
  narrow window): a hovered card's lift (a transform) kept the list in the card's own layer. The card is now over the
  others while its list is open; `projects.spec.ts` checks the whole list is on top, with motion on.

### Development

- **`cargo tauri dev` follows the dashboard's sources:** its `beforeDevCommand` starts `pnpm run watch:page`
  (`dashboard/build/watch-page.ts`), which builds the page again a few seconds after a change; the Tauri CLI's server
  reloads the window. A page change no longer needs a build and a restart.

## [0.35.0] - 2026-11-10

Diagrams in the app (CompMD 0.6.0), the app updating itself from the next release on, and the app showing changes
as they happen instead of polling. The design for the app's desktop UI is accepted
(`docs/app-desktop-ui-design.md`, T-510); its steps are the next sprint.

### Added

- **The app updates itself** (T-483): Tauri's updater (`tauri-plugin-updater` 2.14.1, approved, on the system's TLS,
  `native-tls`, so `deny.toml` needs no new license) reads `latest.json`
  from the latest published release, and the app offers a newer version in a bar (its What's new folded in it):
  _Install and restart_ downloads it, checks its signature against the public key built into the app, installs it and
  restarts; _Not now_ doesn't offer that version again. The page has two commands for it, `check_update` and
  `install_update`, not the plugin's API; it checks on start and at most every six hours. The release workflow signs
  the app's update archive with the updater key (`TAURI_SIGNING_PRIVATE_KEY` and its password, new secrets;
  `createUpdaterArtifacts` in `tauri.release.conf.json`) and writes `latest.json` (`packaging/updater-manifest.mjs`).
  The cask says `auto_updates true`. The public key is in `PUBKEY` (`app/src-tauri/src/updates.rs`); 0.35.0 is the
  first version that can update itself, so the install is first checked end to end on the release after it.

### Changed

- **The app reacts to changes instead of polling** (T-506): in the atm app the page subscribes to its workspace and
  the open project (`subscribe_workspace`, `subscribe_project`, T-456; `lib/api/changes.ts`) and reloads when the app
  says something in them changed, ending the subscriptions when it moves to another workspace or project. It also
  reloads when the window regains focus, which covers what the watcher doesn't see (an open document, a missed
  event). The refresh interval and the auto-refresh switch are gone in the app (the reload button stays); their stored
  settings are ignored there, not deleted. The browser keeps polling until T-507. When the window's page loads again
  (a reload), the app ends the old page's subscriptions (`on_page_load`, `AppState::unwatch_all`), which it couldn't
  end itself.

- **CompMD 0.6.0** (`@compmd/processor`, `render`, `sandbox`, `vite`).

### Fixed

- **Mermaid diagrams draw in the app** (T-503, ADR-005, replacing ADR-004): the sandbox's frames now come from
  CompMD's own Tauri plugin, `tauri-plugin-compmd` 0.6.0 (crates.io, pinned to the packages' version), whose frames
  name their scheme in their policy (WebKit reads a sandboxed frame's `'self'` on a custom scheme as matching nothing,
  which stopped 0.5.0's frames) and are served at a path named by their content, so WebKit's cache never serves an old
  one. The page leaves their `base` to the plugin. What atm ships for the page itself (`compmd.js`, its WebAssembly,
  the Mermaid pack's module) comes from the app's own `atm:` scheme (`app/src-tauri/src/assets.rs`, embedded by its
  `build.rs`, at `atm serve`'s paths and headers; the deep links' scheme, which no asset address opens); the page
  fetches a pack's module from there, checked against its hash, and gives it to the frames as code
  (`sandboxOptions`, `fetchPackModules` in `lib/compmd.ts`). The window's `script-src` and `connect-src` name the two
  folders, `atm://localhost/assets/compmd/` and `compmd://localhost/frames/`. atm's own `crates/tauri-plugin-compmd/`
  is gone. A frame that never loads now shows a note too (CompMD 0.6.0 reports it). The pack's module is fetched from
  `atm:` even when its address is already on the page's origin, as `@compmd/vite` writes it (`moduleUrl`, T-508,
  which also found that WebKit asks the app again for each `atm:` file, so their paths stay as they are).
- **The app starts again** (T-483): the updater plugin reads `plugins.updater` in `tauri.conf.json` when it starts,
  and refused a configuration without it, so every build of the app stopped as it started. It has the section now,
  with the public key, which the bundler also checks the update archive's signature against (a test keeps it equal to
  `updates.rs`'s `PUBKEY`), and a test builds the app with its plugins (`with_plugins`,
  `the_app_starts_with_its_plugins`).
- **The app's Homebrew cask installs** (T-509): 0.34.0's first `Casks/atm-app.rb` had `conflicts_with formula:`,
  which Homebrew refuses (a cask declares conflicts only with casks, the Cask Cookbook), so `brew install --cask
atm-app` failed. Its caveats now say to uninstall the `atm` formula first, and `depends_on :macos` replaces the
  deprecated `depends_on macos: ">= :big_sur"` (Big Sur is older than any macOS Homebrew runs on). The tap's cask is
  written again for 0.34.0 by running the Homebrew workflow by hand.

## [0.34.0] - 2026-11-09

The first atm app (macOS, a notarized DMG and a Homebrew cask), workspaces, and atm's state in the platform's app
data folder. Diagrams in the app wait for CompMD 0.6.0 (0.35.0, T-503).

### Changed

- **atm's state moves to the platform's app data folder** (T-490, [ADR-003](docs/adr/ADR-003-workspaces.md) §2):
  `~/Library/Application Support/com.solo-swe.atm/` on macOS, `~/.local/share/com.solo-swe.atm/` (`$XDG_DATA_HOME`)
  on Linux, `%APPDATA%\com.solo-swe.atm\` on Windows, the folder the app's Tauri APIs name too; `ATM_STATE_DIR` puts
  it elsewhere, and `ATM_HOME` keeps working as its older name. The first run without either moves
  `~/.agentic-task-manager/` there (one rename; `MOVED.txt` is left saying where), and the registry, `projects.json`,
  becomes `workspaces/default.json`, renamed in place when found. The `dirs` crate (approved, already in the tree)
  finds the folder; a test checks the app's identifier is atm-common's `APP_ID`. The tests, the e2e fixture and the
  dev server use `ATM_STATE_DIR`, and the suite drops an inherited one.
- **Projects open through atm-lib, on store and version-control factories** (T-491, ADR-003 §1 and §4): a project's
  `.agentic-task-manager/settings.json` (`store`, `vcs`; `json-git` and `git` without one) is read before any store
  is chosen, and a store or vcs atm doesn't know is refused. `atm_db::open` and `atm_vcs::open` build them;
  `Project::open` and `open_tolerant` use them, and `project.store_maintenance()` has what only the JSON-in-git store
  has (its paths, `db init`'s merge driver, migrations, the lock test hook, the merge driver itself). atm-lib's
  `Workspaces` and `Workspace` (over atm-db's `workspaces/<id>.json` and `recent.json`) list a workspace's projects
  with their summaries, worktrees and logos, search them, and add and remove them; atm-api's project list and search
  call them, the summary cache moved with them. Nothing users see changes.
- **The atm-boot crate is removed** (T-492, ADR-003 §4): the CLI, the REST API and the app depend on atm-lib and
  atm-common only. The `atm db` commands, `atm project config` and `atm _lock-test` go through
  `project.store_maintenance()`; registering is `project.join_default_workspace()` (the hook's,
  `join_default_workspace_if_needed()`); the actor and `default_base` are atm-lib's (`actor`, `code`); the pid and
  signal helpers are the CLI's (`process.rs`); `hook_project` is gone. `tests/scripts/layers.test.mjs` checks each
  crate's `Cargo.toml` against the layer rule. `docs/layered-architecture.md`, the Rust guide, porting-to-rust.md and
  AGENTS.md describe the layers without boot. Nothing users see changes.

### Added

- **The app's security review** (T-461): `docs/security-architecture.md` gains boundary B7 (the app's window and its
  `atm://` links) and invariants I25–I29 (the capability is exactly the app's commands, the window's strict CSP, the
  commands are atm serve's reads, a deep link is only an address, the shipped app is the reviewed build with one
  `atm` on PATH), each with its check; two new checks in the app's tests
  (`the_capability_allows_exactly_the_apps_commands`, `the_windows_csp_is_strict`), and a by-hand checklist for the
  first signed DMG (§5).
- **The app's deep links** (T-459): `atm://projects/<id>[/<tab>]?task=…&doc=…` (and `atm://w/<w>/…`, `atm://board`, …)
  open the app at that page, whether the link starts it or it is running. The scheme is in the app's `Info.plist`;
  macOS hands the app its links (`RunEvent::Opened`, no plugin), `app/src-tauri/src/links.rs` checks each is one of
  the dashboard's pages (no other scheme, path, `..`, fragment or character an address doesn't hold) and sends its
  address on the page's channel (`subscribe_links`; the link that started the app waits for it). The page goes there
  only if it is one of its own pages (`lib/api/links.ts`): an address for its router, never fetched or run.
- **The app's "Connect your agents" button** (T-458): in the atm app, the footer's _Connect your agents_ opens a
  dialog (`?agents`) with each harness atm knows (Claude Code), whether it is found and connected, and a button that
  runs the same atm-lib code as `atm agents install` for it (the new `connect_agents` command, with `agents_status`),
  then lists every path it wrote and what it left alone. Opening the dialog only reads the status; nothing is written
  until the click. In the browser the dialog gives `atm agents install` to run instead.
- **The atm app as a signed, notarized universal DMG and a Homebrew cask** (T-460): the release workflow's
  `app-macos` job builds the app for arm64 and x86_64 in one DMG (`atm-app-<version>-universal.dmg`), with the `atm`
  CLI built with it inside (`atm.app/Contents/MacOS/atm`, a universal binary); Tauri's bundler signs and notarizes
  the app, `packaging/notarize-dmg.sh` the DMG (stapled). The Homebrew workflow also writes `Casks/atm-app.rb`
  (`packaging/homebrew-cask.sh`): `brew install --cask solo-swe/tap/atm-app` puts the app's own `atm` on PATH and
  `conflicts_with` the `atm` formula (one or the other, so the CLI and the app are always the same build); it only
  says to run `atm agents install`. The app's release config is `app/src-tauri/tauri.release.conf.json`
  (`pnpm run app:bundle`); the keychain import moved into `packaging/keychain-macos.sh`.
- **The dashboard's IPC transport** (T-457): in the atm app the dashboard reads through the app's commands, not HTTP.
  `browserFetch` picks it at start (`isTauri()`); `lib/api/ipc.ts`'s `ipcFetch` maps the dashboard's URLs (v1 as
  `default`'s, v2) to `list_workspaces`, `list_projects`, `search`, `project_tasks`, `claims`, `worktrees`, `document`,
  `file` and `logo`, errors to their HTTP statuses; logos come as `data:` URLs (`lib/api/images.ts`). One window,
  switching workspaces in place. New dependency: `@tauri-apps/api` 2.12.4 (approved). Tests: `tests/unit/ipc.test.ts`
  (on `@tauri-apps/api/mocks`) and `tests/e2e/app.spec.ts` (the page as in Tauri's window, the fixture answering the
  commands, no HTTP request made).
- **`atm workspace`** (T-493, ADR-003 §3): `list` (each with its project count; the last opened marked), `create`,
  `delete` and `rename` (`default` can't be deleted or renamed, and no workspace can take its name), `projects [<w>]`,
  `add-project [<w>] [<folder>]`, `remove-project [<w>] <project>` and `prune [<w>]`, each defaulting to `default`.
  A project can be in several workspaces. **`atm project list|add|remove|prune` are removed**: use
  `atm workspace projects|add-project|remove-project|prune`. The `atm-serve` skill names the new commands, and its
  Claude Code pre-approvals narrow to the two reads (`atm workspace list`, `atm workspace projects`); `atm docs
commands` lists them. The dev server adds its projects with `atm workspace add-project`.
- **Workspaces in the dashboard** (T-457, ADR-003 §5): addresses `/w/<w>/…` (`/w/<w>/projects/<id>/<tab>`,
  `/w/<w>/board`, …; without `/w/<w>`, `default`'s, so every link so far still opens), and `/` opens the workspace
  opened last. A workspace switcher sits next to the project selector when there is more than one. The dashboard reads
  `default` from the v1 routes and another workspace from its v2 ones (`lib/api/workspace.ts`, the URL builders in
  `lib/api/http.ts`); `/api/projects` now records `default` as the last opened, as `…/default/projects` does. atm
  serve's pages (`pages.rs`), the e2e server and `PAGE_PATH` accept the `/w/<w>` prefix.
- **Workspaces in the REST API, and the app's commands over them** (T-456, ADR-003 §5): `GET /api/v2/workspaces`
  (the workspaces, how many projects each lists, the last opened) and, per workspace, `…/<w>/projects` (which records
  it as the last opened in `recent.json`, only when that changes), `…/<w>/search` and
  `…/<w>/projects/<p>/tasks|documents|files|claims|worktrees|logo`. The v1 routes and `/p/<p>/…` are the `default`
  workspace's, unchanged. The app's commands mirror them (`list_workspaces`, `list_projects`, `search`,
  `project_tasks`, `claims`, `worktrees`, `document`, `file`, `logo`), through the same atm-lib reads (`Workspace`,
  `Member`), and a test checks each command answers what its route does. Live changes: `subscribe_workspace` and
  `subscribe_project` send on a channel when the folders the store reports change (`Store::watch_folders`; notify
  8.2.1 and notify-debouncer-full 0.7.0, approved, CC0-1.0 allowed in `deny.toml`), `unsubscribe` ends one. The main
  window's capability lists exactly these commands; the commands' JSON answers are typed `Json` for TypeScript.
- **The atm app's skeleton** (T-455, `app/src-tauri/`, the Tauri guide): a Tauri 2.12 app in the workspace, one
  instance (opening it again focuses its window), the user's registry of projects in its state, two commands
  (`version`, `list_projects`) mapping to atm, their TypeScript types generated with tauri-specta
  (`.generated/app/bindings.ts`), errors as one tagged enum, and a capability that lets only the main window's own
  pages call them. The window shows the built dashboard under the dashboard server's policy, with `connect-src` for
  IPC only; the dashboard talks to the app from T-457. `cargo build`/`test` build the app too: CI's Linux job installs
  WebKitGTK, and the e2e binary and the release build only the CLI (`-p atm-cli`). New dependencies (approved):
  `tauri`, `tauri-build`, `tauri-plugin-single-instance`, `tauri-specta`, `specta`, `specta-typescript`, and
  `@tauri-apps/cli` (the icons, from `branding/atm-logo.png`). `deny.toml` allows BSD-2-Clause and MPL-2.0 and
  ignores five "unmaintained" advisories of the app's tree (`paste`, `proc-macro-error`, `zbus_names`, `zvariant`,
  `zvariant_derive`; no vulnerability), each with its reason (approved).

### Fixed

- **A sprint whose name holds a comma can be chosen** (T-494): the Sprint filter in the address was a comma-separated
  list (`?sprint=a,b`), so "Library, gallery and blog" read back as two unknown sprints and the filter fell back to
  All tasks. It is now one `sprint=` per value (`?sprint=Foundations&sprint=backlog`), as HTML forms send a list;
  older links with commas no longer select several sprints. The scope menu also split its choice's key on commas;
  each choice is one value now (`ScopeBar.svelte`).
- **No more 404 for `/_app/version.json` in the browser's console** (T-495): SvelteKit checks it for a new deployment
  when the tab regains focus; atm serve now answers it with the page's own version (`{"version": …}`), so it never
  sees one (atm's reload offer stays whoami's).
- **The app's icon looks like a desktop app's** (T-504): the logo, its frame close to the shape's edge, in blue on a
  light face, in Apple's rounded shape with its margin and shadow, instead of edge to edge on dark. The `.icns`, `.ico` and PNGs and the GitHub avatar (`branding/atm-logo.png`) come from one
  source, `pnpm run branding --icons`. macOS 26 still shows it on a tile of its own until the app has an Icon Composer
  icon (T-505).
- **An older atm on the same machine no longer hides projects** (T-501): 0.34.0 moves `~/.agentic-task-manager/` to
  the state folder, and an atm from before keeps using the old folder, so its dashboard showed only the projects it
  listed since, and the moved `server.json` made `atm service status` call that atm's server its own. Now:
  - the projects an older atm lists in `~/.agentic-task-manager/projects.json` join the `default` workspace whenever
    it is read, when that file changed (`legacy-adopted.txt` in the state folder); only for the platform's state
    folder, never one set with `ATM_STATE_DIR`;
  - a record counts as the server's only when the server on its port gives this folder's `home` as well as the
    record's pid; `atm service status` names an older atm's servers (`older_atms` in `--json`) and leaves them alone;
  - `atm service` prints the project's page (`/projects/<id>`), not the old `/#project=<id>` link.
- **Mermaid diagrams in the app** (T-502): no diagram drew in the app's window. Tauri puts the window's CSP on every
  HTML file it serves, CompMD's sandbox frames included, and its `frame-ancestors 'none'` refused them in the page.
  The app's CSP no longer has `frame-ancestors` (its one window is its own); a test now checks what Tauri serves
  for CompMD's frames, not only `tauri.conf.json`.
- **Markdown and the layout in the app** (T-502): CompMD couldn't fetch its WebAssembly (`connect-src` allowed only
  Tauri's IPC), so task text showed as raw Markdown; it now also allows CompMD's folder. Tauri added a nonce to
  `style-src`, which made WebKit ignore `'unsafe-inline'` and refuse every `style` attribute (the footer wasn't
  pinned); `dangerousDisableAssetCspModification: ["style-src"]` leaves it as written. Debug builds (`cargo run`,
  `cargo tauri dev`) use a `devCsp`: the same policy plus the CLI's dev server (`http://127.0.0.1:1430`) and its
  live-reload socket, kept in step by a test. A test checks the policy Tauri serves the page with.
- **CompMD in the app comes from a scheme of its own** (T-503, ADR-004, `docs/tauri-compmd-design.md`): a new crate,
  `tauri-plugin-compmd` (no atm dependencies, for CompMD to take), serves CompMD's built folder on
  `compmd://localhost` (`http://compmd.localhost` on Windows) with `atm serve`'s headers, so Tauri's window policy no
  longer lands on CompMD's frames. Its `build::embed`, from the app's `build.rs`, embeds the folder and fails the
  build without it; it serves only those files, `GET` and `HEAD`, and answers anything else with a `404` or `405`
  that says why. The window's policy names that origin instead of Tauri's own, with `frame-ancestors 'none'` back,
  and `devCsp` adds only the CLI's live-reload socket. The page gives CompMD's sandbox a full `base` on the scheme
  (`compmdOrigin`, from `convertFileSrc`). When CompMD can't load, or a component draws nothing, the text now says so
  in a note, and the console says why (in the browser too). One table of the headers CompMD needs,
  `tests/scripts/compmd-host-headers.json`, tests both `atm serve` and the plugin. **Diagrams in the app need CompMD
  0.6.0:** WebKit gives a sandboxed frame no `'self'` on a non-http scheme, so CompMD 0.5.0's frames refuse their own
  runtime from `compmd://` (recorded in ADR-004's risks).
- **The local screenshots run again** (T-485): `pnpm run test:e2e:visual` and `test:e2e:visual:update` ran the
  macOS `target/debug/atm` inside the Linux Playwright container since T-478, and every test failed. They now first
  run `pnpm run build:atm-linux`, which builds the CLI in the official `rust:1.99.0-bookworm` image (pinned by digest,
  approved) into `target/linux/`, and the fixture takes it from `ATM_E2E_BIN`.
- **A release whose tasks merge in several PRs is released** (T-486): `atm vcs pushed --pr N` releases a planned
  release once every one of its tasks is merged, in that PR or an earlier one, with `released_at` its last merge;
  before, only the tasks of PR N counted, so a sprint that reached `main` in two PRs (0.32.0: #39, then #40) stayed
  planned. Its message says which tasks are "not merged yet". `atm doctor` warns about a planned release whose tasks
  are all merged and names the `atm vcs pushed` that releases it. `/atm-push` says so too.

## [0.33.0] - 2026-11-08

The Rust atm, without the plugin: the first release that is only the `atm` binary (`brew install solo-swe/tap/atm`, or
a release's archives), with the dashboard and the skills embedded. 0.32.0 was the plugin's last release; plugin users
move as its entry and the README's "Moving from the plugin" say (T-484, the release).

### Removed

- **The Claude Code plugin and the Python atm** (T-454): `plugin/` (the `/atm:*` skills' generated copies, the
  launcher and `atm.py`, its hooks, `plugin/CLAUDE.md`), `.claude-plugin/marketplace.json`, `atm-cli/` (its modules,
  `build.py`, `uv.lock`) and the dashboard's `build/python-copy.ts` and `pnpm run build:cli`. atm is the Rust binary
  only, installed with `brew install solo-swe/tap/atm` or from a release's archives; its skills come with it
  (`atm agents install`). The pre-commit hook is gone too (nothing generated is committed any more), with the
  `prepare` script's `core.hooksPath`: run `git config --unset core.hooksPath` in an existing clone.

### Changed

- **The skills are `/atm-…` everywhere** (T-454): atm's hints and messages (`Run /atm-create-tasks first`, `plan one
with /atm-plan-sprint`, `/atm-close-sprint`, `/atm-push`, `/atm-serve`), the dashboard's hints and Help, and the
  skills' own links; the skills no longer say that exit code 127 means Python is missing. `atm version`'s help says
  "atm's version".
- **The checks follow the code** (T-454): `security-invariants.test.ts` scans the Rust sources (I5: no shell);
  `security-headers.test.ts` reads atm-common's `page_csp`; `skills.test.ts` reads `skills/` and
  `skills/claude-code.json`; `check-versions.mjs` checks only `CHANGELOG.md` and `WHATS-NEW.md` against `Cargo.toml`;
  the ruleset (`.github/rulesets/main.json`) requires the three Rust jobs instead of the Python ones; the agent
  sandbox runs a Linux build of atm (`ATM_SANDBOX_BIN`) with its skills installed by `atm agents install`.
- **The README, `AGENTS.md`, `SECURITY.md` and the security architecture** describe atm as the binary: installing it,
  its skills, and moving from the plugin.
- **What Rust and the dashboard build from is out of `plugin/` and `atm-cli/`** (T-477), so the switch (T-454) can
  delete them: the JSON Schemas and `vocabularies.json` are in `crates/atm-common/schema/` (read by atm-common,
  `atm-cli/build.py` and the dashboard); the dashboard's TypeScript is generated by `dashboard/build/generate.ts`
  (`pnpm run generate`, no Python), not `build.py`; this changelog and `WHATS-NEW.md` are at the repository's root;
  and atm's version is `Cargo.toml`'s `[workspace.package]` (with the description, author, license and repository the
  About dialog shows), which `plugin.json` and `marketplace.json` must match until the switch.
- **The dashboard and CompMD's runtime are no longer committed** (T-477): `pnpm run build` in `dashboard/` writes
  them into `dashboard/dist/` (`tasks-dashboard.html`, `assets/compmd/<version>/`), which the Rust atm embeds
  (`cargo build` explains what to run when they're missing), and copies them into `plugin/templates/` and
  `plugin/assets/` (gitignored) for the Python atm. CI's Rust and Python jobs and `release.yml` build the dashboard
  first; the staleness checks of the committed copies (CI's, `check-compmd-assets.mjs`, the pre-commit hook's
  rebuild of the page) are gone.
- **`pnpm run dev`'s REST API is the Rust atm** (T-478): `atm _serve` from `target/debug/` (`cargo build` first),
  restarted when the binary is rebuilt; `dev-api.test.mjs` runs it from a copy of the binary.
- **The suite runs only against the binary** (T-478, lands with T-454): no `ATM_IMPL`, `--rust` or
  `rust-expected-failures.json` (the last expected failure, the merge driver's command, now expects the binary's
  path); `expectRust` became `expect`; the Python-only tests went (`build`, `vendor`, `lib` with `tests/lib/`,
  `test_architecture`, `bin`, and the two tests of the plugin folder in `serve.test.mjs`); `run.mjs` always runs each
  file in its own process with a watchdog, and prints a failing file's TAP even with `--quiet`. The e2e fixture runs
  the binary (`pnpm run test:e2e` builds it; CI's e2e job takes one built on Ubuntu 22.04). CI's Python jobs are gone,
  and the benchmark runs against the binary. The suite on Windows is T-480's (40 failures on CI's first run there).

### Fixed

- **atm on Windows** (T-480): paths in atm's output and files use `/` and the real, long form of each folder (never an
  8.3 short name), so a file under the project is never "outside the repository" (atm-common's `pathtext`: `Shown`,
  `real`, `canonical`); `HOME` is the home folder when set, as on Unix; text files are LF in every checkout (a root
  `.gitattributes`); and `atm service` and `atm claim hold` start their background process without the caller's
  pipes (`windows-sys`, the one `unsafe` in atm, approved), so the shell that ran them doesn't wait for it. The lock
  retries a folder Windows still has pending delete. On CI's Windows runner the suite went from 40 failures to a
  handful; it stays off there until T-482 (the `claim hold` watcher, serve, the dev server) and T-481 (stress).

### Added

- **The public skills repo, `solo-swe/skills`** (T-453, [ADR-002](docs/adr/ADR-002-atm-public-skills-repo.md)):
  publishing a release runs `.github/workflows/skills.yml`, which puts the release's `skills/atm-*` (the portable core)
  and a README section into `solo-swe/skills`, the repo our apps share, and tags it `atm-v<version>`, so
  `npx skills add solo-swe/skills` finds them. `packaging/skills-export.sh` changes only atm's part; the workflow
  needs `SKILLS_DEPLOY_KEY` and, without it, says so and does nothing.

## [0.32.0] - 2026-11-06

The sprint _Rust and distribution_: the groundwork for atm as an app that installs its own skills
(`docs/better-way-to-distribute-atm.md`) and for the Rust port (`docs/porting-to-rust.md`).

**The plugin's last release** (T-479). 0.33.0 is the Rust `atm` CLI on its own (`brew install solo-swe/tap/atm`, or
the release archives for macOS, Linux and Windows), with the dashboard and the skills embedded; the Claude Code plugin,
its marketplace entry and the Python atm are retired. To move: install the CLI, run `atm agents install` (the skills
as `atm-do-task`, `atm-loop-tasks`, … in `~/.claude/skills/`, no longer `/atm:…`), stop the plugin's server
(`atm service stop`), then `/plugin uninstall atm@solo-swe-plugins` and `/plugin marketplace remove solo-swe-plugins`.
Task files, commands and options are unchanged. The README's "Moving to the atm CLI" has the steps.

### Changed

- **Claims last without the plugin's hooks** (T-439): every atm command an agent runs renews its live claims once
  their last renewal is ten minutes old (as `claim heartbeat --auto` does; a command with `--agent` renews nobody's),
  and the default lease is two hours instead of 30 minutes (`meta.lease_minutes` still sets a project's own). A task
  back from review stays its agent's for that long too.

### Added

- **`atm docs [<topic>]`** (T-440): reference for agents that matches the installed atm: `rules`, `commands`,
  `states`, `claims`, `tasks`. Written in `docs/agent/*.md`, built into `atm.py` (`atm-cli/atm/cli/agent_docs.py`,
  generated by `build.py`); `atm docs` lists the topics, `--json` gives them as data, an unknown topic exits 2.
  The skills will point to it instead of repeating it (T-441).
- **`atm agents install [--harness claude] [--project] [--copy]`, `atm agents status [--project]` and
  `atm agents uninstall [--harness …] [--project]`** (T-442): atm's skills, this version's, where Claude Code reads
  them. Written to `<ATM_HOME>/skills/claude/` (Claude Code's copy, with its `allowed-tools`) and linked from
  `~/.claude/skills/atm-*`; `--copy` copies instead, and `--project` copies into the project's `.claude/skills/` to
  commit. Every path written is printed; a folder atm didn't write is left alone (exit 1); `<ATM_HOME>/agents.json`
  records what was written, so `uninstall` removes exactly that. `status` says, per skill, linked, copied, missing,
  stale or not atm's. Built into `atm.py` (`common/skills.py`, generated from `skills/`); harnesses are a table in
  `lib/agents.py`, so others (T-413) are an entry each. Opt-in only: nothing installs on its own.

### Development

- **Release machinery for the atm CLI** (T-452, `packaging/README.md`): a `v*` tag runs
  `.github/workflows/release.yml`, which builds atm for macOS (arm64, x86_64; signed with the Developer ID and
  notarized), Linux (x86_64, arm64) and Windows and drafts a GitHub release with the archives and `SHA256SUMS`;
  publishing the draft runs `.github/workflows/homebrew.yml`, which writes `Formula/atm.rb` to `solo-swe/homebrew-tap`
  (`brew install solo-swe/tap/atm`). `packaging/release.sh` checks the version and tags; `sign-macos.sh` and
  `homebrew-formula.sh` are the workflows' steps. Only the job that drafts the release can write (I18).
- **Generated files live in `.generated/`, never committed**: `atm-cli/build.py` writes the data model's types, the
  vocabularies, `atm docs`' topics and the skills as Python modules into `.generated/atm-cli/atm/` (the build reads
  them from there, beside `atm-cli/atm/`), and the dashboard's types and vocabularies into `.generated/dashboard/`
  (imported as `$generated/…`). `build.py --generated` writes only that; `pnpm install`, the dashboard's scripts
  (`pnpm run generate`) and `tests/scripts/run.mjs` run it first. What the plugin ships stays committed.
- **The command tree is one module per top-level command**: `atm-cli/atm/cli/commands/<group>.py` (task, loop, claim,
  vcs, db, release, component, project, sprint, agents; `maintenance.py` for doctor and service, `meta.py` for
  version, help and docs), each adding itself to the root in `cli/app.py`, with the small rendering helpers only it
  used folded in; `cli/main.py` keeps shell completion and the entry. No command, option or output changes.
- **The Rust port's skeleton** (T-443, `docs/porting-to-rust.md`): a Cargo workspace (`Cargo.toml`,
  `rust-toolchain.toml` at 1.99.0, `deny.toml`) with a crate per layer under `crates/`, and `atm version` from the
  binary. CI's new `rust` job builds, lints and tests it on Linux, macOS and Windows, checks its dependencies with
  cargo-deny, and runs the CLI suite against the binary (`node tests/scripts/run.mjs --rust`; `pnpm run
test:scripts:rust`) with the tests it doesn't pass yet listed in `tests/scripts/rust-expected-failures.json`.
- **The Rust atm reads a project** (T-444): the model and the vocabularies' checks (`atm-common`), reading
  `tasks.json` and the archive strictly with the task folder's symlink checks (`atm-db`, behind a store interface,
  with an in-memory store for tests), `task details` as text and `--json` (`atm-lib`, `atm-cli`), and the CLI's
  layout: `main.rs` with the global options (`-j/--json`, `-n/--dry-run`, a leading `--dir`), the errors and exit
  codes, and one module per command group in `commands/`. New dependencies: `serde_json` (keys in stored order) and
  `thiserror`. Nine scenarios left the expected-failures list.
- **`atm agents` and `atm docs` in the Rust atm** (T-450): `install|status|uninstall` for Claude Code as in Python
  (the harness table, the record in `<ATM_HOME>/agents.json`, links or copies, folders atm didn't write left alone),
  and `atm docs [topic]`. Build scripts embed `skills/` (`atm-common`) and `docs/agent/` (`atm-cli`) in the binary,
  checking each topic's first line as `build.py` does. Ten more tests left the expected-failures list.
- **`atm task list` in the Rust atm** (T-462): every filter (`--status`, `--sprint`, `--backlog`, `--release`,
  `--component`, `--type`, `--priority`, `--label`, `--agent`, `--ready`, `--blocked`, `--in-pr`, `--with-user`,
  `--archived`) and `--derived`, with what atm derives for a task (kind, readiness, `waiting_for`, effective priority,
  review and release, stage), text and `--json` as in Python. `--tolerant` comes with `atm serve` (T-449). Fourteen
  more tests left the expected-failures list.
- **The Rust atm's write path** (T-445): the task folder's lock as the Python atm's lock folder, the same protocol
  (`owner.json`, broken when its owner is gone or after a minute, released on SIGTERM), so both can work on one
  project at once; the claims store (in the git common folder, shared by worktrees) and its dashboard snapshot; and
  the change transaction, which writes only what changed, atomically. `atm _lock-test`, and `lock.test.mjs` passes.
  New dependencies: `sysinfo` (whether a lock's owner still runs, the host name) and `signal-hook` (Unix).
  `docs/porting-to-rust.md` §3 now says the lock is the lock folder, not `File::lock`.
- **`atm task deps` in the Rust atm** (T-463): what a task waits for and what waits for it, archived tasks included
  and marked, text and `--json` as in Python. Seven more tests left the expected-failures list.
- **`atm project status` in the Rust atm** (T-464): the overview with its scope options, text and `--json` as in
  Python: the active sprint, counts by status, sprint, type and label, what is in progress, in review, blocked (here
  or in another worktree) or waiting, the next task by the loop's rule with why there is none, the largest tasks,
  the archive and its hint, open tasks in closed sprints. The loop's selection and order (`atm-lib` `loop_rules.rs`)
  come with it, for `loop next` (T-467). Sixteen more tests left the expected-failures list.
- **`atm task state` in the Rust atm** (T-465): the task states as an enum of commands with their table of sources
  and destinations (checked against `docs/task-states.md` for every kind and command), the guards (dependencies,
  review modes and decisions, resolutions, `--status` of the right kind), the notes, timestamps and intervals each
  transition writes in Python's key order, claims taken on start and dropped on finish, expired leases (an agent's own
  explained, exit 4), the records shared by worktrees (completed, waiting, resolved), the archive hint once a day, and
  the actor (`--agent`, `ATM_AGENT`, the Claude Code session, git's user name). Seventy-nine more tests left the
  expected-failures list.
- **`atm task add` and `atm task note` in the Rust atm** (T-447): one task from options or many from `--json-file` (a
  list or `{"tasks": [...]}`), placeholder IDs replaced by the next IDs in the project's pattern (never behind the
  highest, `meta.next_id` advanced) and followed in dependencies and `related`; the whole file refused, nothing
  written, for an unknown type, priority or sprint, a closed sprint, a bad label, review or `with`, a missing
  dependency (an archived one is fine) or a cycle; `created_by`, timestamps, the sprint's history, `--components
auto` and the components a task's files suggest (`atm-common` `components.rs`, globs matched as Python's
  `fnmatchcase`). A note on a task in any status, at most 500 characters. Twenty-three more tests left the
  expected-failures list.
- **`atm task review approve|request-changes|reject` in the Rust atm** (T-466): a review's decisions on the state
  machine of T-465, each leaving the task in review with its `review_state`; `--reason` required as Click words it.
  Five more tests left the expected-failures list.
- **`atm loop next` in the Rust atm** (T-467): the selections (`--sprint`, `--tasks`, `--all`, `--backlog`, `--type`,
  `--with-user`) on T-464's loop rules, expired claims released and other worktrees' decisions applied first, the
  reason and exit code 3 when nothing is ready, and `--claim` starting and claiming the task in the same change.
  Forty-two more tests left the expected-failures list, among them the 16-agent stress test.
- **Claims in the Rust atm** (T-446): `atm claim list|heartbeat|hold`, `heartbeat --auto` as the plugin's hook (the
  session and folder from stdin, silent, never failing), and every command an agent runs renewing its own claims ten
  minutes on (not one run with `--agent`). `claim hold`'s watcher is the binary itself, started detached as the
  hidden `atm _claim-watch`, following the shell by pid and start time (`sysinfo`); invariant I24's check
  (`security-invariants.test.ts`) covers the Rust atm: it starts only `git` and itself. Fifteen more tests left the
  expected-failures list.
- **`atm task edit` in the Rust atm** (T-470): every option of the Python command (name, description or its file,
  sprint or backlog with the sprint's history, type, priority, release, review, `with`, `--components auto`, and the
  add/remove pairs for files, dependencies, labels, components, related tasks, requirements and use cases), checked
  before anything is written (cycles, missing or self dependencies, empty requirements), what changed in words, and
  `--json`. An unknown option is reported as Click words it (`No such option: --status`). Twenty-two more tests left
  the expected-failures list.
- **The `sprint` group in the Rust atm** (T-471): `atm sprint list|add|edit|start|close|delete|move|backlog` as in
  Python: generated names (`people`, picked with `ATM_SEED` in tests, or `time` in the local time zone, read with the
  new `jiff` dependency), goals, releases and due dates, one active sprint, closing with its report and the
  unfinished tasks carried to a sprint, a new one or the backlog (`--carry-to`, `--name`, `--reviewed`), deleting one
  made by mistake (`--move-to`, `--force`), and moving tasks with their `sprint_history`. A missing argument is
  reported as Click words it (`Missing argument 'NAME'.`). Forty-seven more tests left the expected-failures list.
- **The `release` group in the Rust atm** (T-472, split with T-473 and T-474): `atm release list|add|edit|archive|notes`
  as in Python: releases with their tasks by kind and stage (a task's release its own, else its sprint's), `--pr`
  giving a new release every task of those pull requests in both files, `--released-at`, `--name` and `--target`
  (empty removes them), archiving, and the Markdown notes draft. Thirteen more tests left the expected-failures list.
- **The `component` group in the Rust atm** (T-473): `atm component list|add|edit` as in Python: globs (`--path`,
  `--add-path`), `--label` and `--review` (empty removes them on edit), `--from-label` moving a label onto the
  component on every task of both files, `--assign` giving it to the tasks its globs match, and their checks. An
  unknown option is reported with the command's usage line, as Click does. Sixteen more tests left the
  expected-failures list.
- **The rest of `atm project` in the Rust atm** (T-474): `project config` (where the task files are, a legacy one
  too), `project workflow [set]` (its defaults, trailers, the remote's default base), `project logo [set|unset]`
  (meta.logo or one found in the usual places, refused outside the project, too large or not an image), and the
  dashboard's list of projects, `project list|add|remove|prune`, in `$ATM_HOME/projects.json` (`atm-db`
  `registry.rs`: a linked worktree registers its main one, an unreadable file is moved aside, project IDs from the
  path's SHA-1 as in Python); `claim heartbeat --auto` lists the project once a day. Forty-eight more tests left the
  expected-failures list.
- **`atm-vcs` and the `vcs` group in the Rust atm** (T-448, split with T-475 and T-476): git as the code's version
  control (`atm-vcs`: the files a commit stages, literal pathspecs, whole-tree pathspecs refused, deletions, `--dir`'s
  changes under a folder), `atm vcs commit` (the workflow's template and trailer rule, `--record` for an existing
  commit, refusing a file in another agent's claimed task), `vcs pr`, `vcs pushed` (merges recorded, releases
  completed by the PR released) and `vcs repository` (web addresses from remotes, PR links moved; `atm-common`
  `repository.rs`). Invariant I24's check lists git in `atm-vcs` too. Thirty-one more tests left the
  expected-failures list.
- **The merge driver in the Rust atm** (T-475): `atm db merge-driver` (`atm-db` `jsongit/merge.rs`) merges tasks.json
  task by task as the Python atm does: the side further along wins a task's progress, notes, blocks, reviews and the
  sprint history grow, `related` merges as a set, theirs' new tasks with a taken ID are renumbered with their
  dependents, sprints, releases and components merge item by item (the further state wins), and a real conflict keeps
  ours and says where. Seeded property tests check that an unchanged side changes nothing and that every task keeps
  an ID of its own. The real-git merge tests follow with `db init` (T-476). Seven more tests left the
  expected-failures list.
- **The `db` group and `doctor` in the Rust atm** (T-476): `atm db migrate` (`atm-db` `jsongit/migrate.rs`: a legacy
  `docs/tasks.json` moved with `git mv` or renamed, `.gitignore` entries, finish times filled in, phases turned into
  sprints, `interactive` labels into `with: user`, old per-project dashboards and servers cleaned up),
  `db init [--meta-file]` (meta merged or the task file created, `meta.id`, `meta.repository` from origin, the
  registry, the merge driver in git config and `.gitattributes`; `jsongit/setup.rs`, registering the Rust binary
  itself), `db archive [--sprint] [--before] [--keep-days]` and `db unarchive` (`atm-lib` `archive.rs`: what stays
  and why, duplicates dropped, the archive's `.gitattributes` line on the first move) and `atm doctor [--files]`
  (`atm-lib` `check.rs`). The store gained `exists`, `create` and `raw`. Eighty-nine more tests left the
  expected-failures list; the one that checks the merge driver points at Python's launcher stays until the switch.
- **`atm service` and its server in the Rust atm** (T-449): `atm service start|stop|status [--open] [--all] [--port]
[--dir] [--refresh]` (`atm-cli` `commands/maintenance.rs`, with `doctor`) starts the binary itself, detached, as
  `atm _serve <home> <port>`: one server per `ATM_HOME`, its record in `server.json`, the server lock so two starts
  start one, a stale record removed, `stop` ending only a server whose whoami confirms it (SIGTERM, then SIGKILL) and
  this folder's unrecorded ones, `--refresh` and every other command restarting an older dashboard on the same port
  (a newer one, or another install of the same version, is left alone). The server (`atm-api`, on `axum` and `tokio`,
  the new dependencies) listens on `127.0.0.1` and `[::1]`, moves past a busy port, answers only GET and HEAD for the
  Host `localhost:<port>` or `127.0.0.1:<port>`, sends `nosniff`, CORP same-origin and `no-store` on every response,
  and serves the dashboard and CompMD's runtime embedded in the binary (`atm-common` `dashboard.rs`; `atm-api`
  `build.rs`), the page at each of its paths with its CSP (the inline scripts' SHA-256, `atm-common` `sha256.rs`), and
  `/__atm/whoami`. Invariant I24's check lists the server and the browser opener; the read API follows (T-468).
  Eighteen more tests left the expected-failures list.
- **The read API of the Rust atm's server** (T-468): `/api/projects` (each registered project's summary, `atm-lib`
  `summary.rs`: counts by kind, the active and recent sprints, who works on what, next, needs-you, the git line, the
  board and its active-sprint view, the stats; a project that can't be read listed as missing), `/api/v1/projects/<id>/tasks`
  (the tasks with what atm derives, filtered by the query, the tolerant read of a malformed task file with its
  problems, T-377), `/p/<id>/claims.json`, `worktrees.json` (`atm-db` `jsongit/worktrees.rs`, `atm-lib`
  `worktrees.rs`) and `logo`, each with an `ETag` and 304s; the hidden `atm project summary`, and
  `atm task list --derived --tolerant`. `atm service stop` counts a process gone only after three missed checks in a
  row, re-sending SIGKILL while it is seen, and waits for it to be reaped. Twenty-eight more tests left the
  expected-failures list; the document viewer and search follow (T-469).
- **The document viewer's files and search in the Rust atm's server** (T-469): `/api/v1/projects/<id>/documents` and
  `files` (`atm-lib` `documents.rs`: the path checks, no hidden, ignored or key file, size caps, no symlinks, images
  by their bytes, code fenced in its language; `atm-vcs`'s reads of the working copy, a git submodule's files by its
  own rules) and `/api/search` (every word, in any field or the project's name, capped). `atm-common`'s errors gain
  `Refused` and `TooLarge` (403 and 413). `pnpm run test:e2e:rust` runs the dashboard's e2e suite with the Rust atm
  giving the fixture its task views and summaries; it passes. The last three `serve.test.mjs` tests left the
  expected-failures list.
- **Help, usage errors and shell completion in the Rust atm** (T-451, decided with Hakan): clap's help layout and
  usage lines, and its wording of usage errors (with its tips), behind atm's `atm:` prefix and, with `--json`, as
  `{"error", "code"}` (the message's first paragraph on one line); the Click rewording the Rust atm carried is gone.
  The help lists the commands everyday-first as before, `atm help` is a command of its own, and bare `atm` (or a
  group without its command) prints its help and exits 0. Shell completion is `clap_complete`'s dynamic completion
  (the new dependency), with atm's values: task IDs with their names, sprints, releases, components, statuses, types,
  priorities, `task state`'s targets, docs topics and harnesses; `atm completion <shell>` prints the line that turns
  it on. Help texts lost the backticks a lint had put into them. `atm vcs pushed` and `atm component edit
--from-label` no longer write `"meta": null` into a task file without a meta. Scenarios hold the Rust text as
  `expectRust` until the switch. All but one test (the merge driver's path, at the switch) left the
  expected-failures list.
- **The skills' one source is `skills/atm-*/SKILL.md`** (T-441), portable to any agent harness: frontmatter `name`
  and `description` only, a version check first (`atm version`, at least 0.32.0), links to each other as
  `/atm-<name>`, reference detail from `atm docs` instead of repeated (the rules, leases, how task text renders).
  The plugin's `plugin/skills/` are generated from them by `atm-cli/build.py`, with Claude Code's `allowed-tools`
  (`skills/claude-code.json`), the `/atm:` links and the plugin's own `bin/atm` fallback; `build.py --check` (CI)
  fails when they are stale. CompMD's guide for agents moved from `plugin/docs/` to `docs/agent/compmd-llms.txt`
  and is `atm docs compmd`.

## [0.31.0] - 2026-11-06

The sprint _CLI ergonomics_ (release 0.31.0).

### Changed

- **atm's commands are a tree of groups** (T-412–T-425, `docs/improving-atm-cli-ergonomics.md`), built with Typer
  on Click (`atm-cli/atm/cli/main.py`): `task` (`list`, `details`, `deps`, `add`, `edit`, `note`, `state`,
  `review`), `loop` (`next`), `claim` (`list`, `heartbeat`, `hold`), `vcs` (`commit`, `pr`, `pushed`, `repository`),
  `release` and `component` (`list`, `add`, `edit`, …), `project` (`status`, `config`, `workflow`, `logo`, `list`,
  `add`, `remove`, `prune`), `sprint` (`list`, `add`, `edit`, `start`, `close`, `delete`, `move`, `backlog`); `db`
  (`migrate`, `init`, `archive`, `unarchive`), `doctor` and `service` for maintenance; `help` and `version`.
  `db merge-driver`, `project summary` and `_lock-test` work but aren't listed.
- **`atm task state <id> <state>`** (`in_progress`, `in_review`, `done`, `todo`, `blocked`, `skipped`) is every
  status change: `todo` runs the one for where the task is (in progress: a failure with `--reason`, else a release
  with an optional `--note`; in review: a rejection; blocked: the answers, `--answer`; done or skipped: a reopen,
  `--reason`), here or, for a task claimed, blocked or in review in another worktree, there (`todo_command` in
  `lib/status.py`). It refuses options that aren't for the change (`--commit: not for in_progress (start)`) and asks
  for the ones it needs. The agent comes from `--agent`, `ATM_AGENT` or the session, as before.
- **A review's decisions are `atm task review approve <id> [--note]`, `request-changes <id> --reason` and `reject
<id> --reason`** (T-425, T-438): the decision first, so a permission rule tells them apart. No skill pre-approves
  them (I23). Each leaves the task in review with its `review_state` (`approved`, `changes_requested`, `rejected`)
  and opens one way out, which atm guards for agents and people alike: approved, `done` (or `in_progress` for what
  is left); changes requested, `in_progress`; rejected, `todo` (its work dropped; atm-lib `drop_task`) or
  `skipped`. Without the decision, atm refuses (`can't finish T-1: its review isn't approved …`). The task's
  `waiting` record carries the decision, so an exit taken in another worktree meets the same guard. A rejected task
  isn't handed out by `atm loop next`. The dashboard labels `rejected`. `reject_task` is the decision now (it used to
  send the task back to to do).
- **`skipped` from any open state** (T-438): to do, blocked, in progress (its claim dropped) or in review (once
  rejected). **`done` takes no `--resolution`**: a done task is done; one that ends without its work done is skipped,
  with its resolution. atm-lib's `done_task` loses `resolution` (`tests/lib/public-surface.json`).
- **`--json` (`-j`) and `--dry-run` (`-n`) go anywhere on the line** (before a `--`); `atm --dir PATH <command>`
  as before. Errors are `atm: <message>`, or `{"error", "code"}` with `--json`; a usage error (Click's: a missing
  argument, an unknown option or command) has the command's usage line and exit code 2. Shell completion for zsh,
  bash and fish (`atm --install-completion`), with task IDs, sprints, releases, components and the vocabularies.
- **Messages and hints name the new commands** (`atm db archive` would move …, `atm sprint move <id> --to backlog`,
  `Run atm task state T-1 in_progress, then atm task state T-1 done again.`, `run atm doctor`, …).
- **The merge driver is `atm db merge-driver %O %A %B`**: `atm db migrate` and `atm db init` register it again.
- **The plugin's hooks** run `atm claim heartbeat --auto` and `atm service --refresh`.
- **The skills, `plugin/CLAUDE.md` and the README** use the new names; each skill pre-approves its commands one by
  one (`Bash(atm task state:*)`, …), never a review decision; `/atm:close-sprint` pre-approves no
  status change, so a skip asks for permission. An approval or a request for changes is the user's.
- **Typer and Click ship with the plugin** (T-425), copied as they are into `plugin/scripts/vendor/` (click 8.1.8,
  typer 0.15.4, as `atm-cli/uv.lock` pins them; without Typer's rich support, so help is plain Click output on every
  machine); `atm.py` puts the folder first on its import path. Nothing is installed; CI's pip step is gone.
- **The task state machine** is `transitions` (T-417, T-418), vendored and built into `atm.py`, with the same
  refusals, notes and exit codes as before.
- **The dashboard is a SvelteKit app** (T-428, the Svelte guide): SvelteKit 3.1.1 with the static adapter, its
  options in `vite.config.ts`'s `sveltekit({ … })` call (no `svelte.config.js`); rendered in the browser only, from
  the adapter's fallback page with every script and style inlined (`output.bundleStrategy: 'inline'`), so it is still
  one self-contained file, which `build/finish-page.ts` stamps (version, favicon, build ID) and writes to
  `plugin/templates/tasks-dashboard.html` (`pnpm run build:page`). About 60 kB more (SvelteKit's runtime; 23 kB gzipped): the size guardrail is
  650 KiB. The dev page's Content-Security-Policy is now worked out from each page as sent (SvelteKit renders it per
  request, with its own inline start-up script): its inline scripts by hash, as `atm serve` allows the built page's
  (`dev-api.test.mjs` checks it). `vite-plugin-singlefile` is gone.
- **The dashboard's views have addresses** (T-429, SvelteKit routes): `/projects/<id>/<tab>` a project on a tab
  (`/projects/<id>` on its saved one), `/projects` the overview's cards, `/board`, `/progress` and `/agents` its other
  tabs, `/` the landing page (a single project then takes its own address). What is open over a page is in the query:
  `?task=T-1` a task's details (new: linkable; opening them is a history entry, so Back closes them), `?doc=` a
  document, `?sprint=` the Sprint filter, `?about`, `?help`. `atm serve` answers those paths with the page
  (`PAGE_PATH`, `docs/multi-project-api.md` §2.7) and nothing else under them. Old `#project=…&view=…` links still
  open and move to the new address. A link in task text to a dashboard page opens in place. The page's API requests
  are from the server's root (`/api/…`, `/p/<id>/…`), and so is a project's logo. `lib/routes.ts` and `lib/address.ts`
  (instead of `lib/hash.ts`), `lib/navigation.ts` (SvelteKit's `goto`), `lib/sprint-param.ts` (was `sprint-hash.ts`).
- **The dashboard's dialogs, menus and popovers are Bits UI's** (`bits-ui` 2.20.6, T-431): `Dialog.svelte` (About,
  Help, What's new) on its dialog (focus trapped while open, the page under it doesn't scroll); the "need you" list
  and the scope bar's sprint menu on its dropdown menu (roving focus, typeahead; the sprints as radio items); the
  settings, the Filters popup, the project selector and the ⓘ tips on its popover. Each is placed where it was (its
  static content, no floating positioning), with the same ids and classes; the menus aren't modal. About 150 kB more:
  the size guardrail is 850 KiB, only to catch a runaway build (no size target until the Rust/Tauri move sets new
  ones). `runed`'s SvelteKit 2 peer is allowed for 3 (`pnpm-workspace.yaml`).
- **The dashboard's design tokens are one file**, `src/tokens.css` (T-433): the colors (moved from `app.css`; the
  themes set them, as before), a spacing scale (`--space-1` … `--space-10`: 2, 4, 6, 8, 10, 12, 16, 20, 24, 32 px),
  radii (`--radius-sm|md|lg|xl`: 4, 6, 8, 12 px, `--radius-pill`, `--radius-round`), text sizes (`--text-2xs` …
  `--text-4xl`) and the page's font. Every padding, margin, gap and radius uses them: a value off the scale moved to
  the nearest step (105 of 571; mostly 1 to 2 px), radii of 16 px and over are pills; text sizes were replaced where
  one matched, the others kept, and `em` values and layout sizes stay as they are. `tests/unit/tokens.test.ts` keeps
  it so.
- **What can be clicked on the dashboard is a control** (T-434): a card's task name and its dependency links, and
  the details panel's dependency rows, are buttons (reached with Tab, pressed with Enter), looking as before.
  `tests/unit/accessible-controls.test.ts` fails on a click handler on a `div` or `span` (but a card that is a
  button by ARIA, and three containers, each with its reason) and on an icon-only button without `aria-label`.
- **The dashboard's components are grouped by area** under `src/lib/` (`shell/`, `ui/`, `kanban/`, `tasks/`,
  `graph/`, `details/`, `dialogs/`, `documents/`, `progress/`, `agents/`, `overview/`; T-430). SvelteKit's app
  version is the plugin's, so the same sources build the same page.
- **The icons come from Lucide's package** (`lucide` 1.69.0, T-432) instead of embedded SVG copies: imported by
  name, drawn by `Icon.svelte` as elements, never as markup, so `{@html}` is left only in `Logo.svelte` (I15). Its
  Svelte package was 14 kB larger (a component per icon); this is about 3 kB more than the embedded copies. Lucide
  now calls `history` `rotate-ccw-clock`.
- **The dashboard's development uses pnpm** (T-427): `pnpm-lock.yaml`, overrides in `pnpm-workspace.yaml`, CI and
  the hooks on pnpm 12.14.0.

### Added

- **`atm claim hold <id> [--max MINUTES] [--every SECONDS]`** (T-437): keeps a claim alive while the shell that ran it
  lives (`atm claim hold T-1 && npm test`), and runs nothing. It renews the claim (refused when it isn't yours), leaves
  a detached watcher and returns; the watcher renews three times per lease (at least once a minute) and stops when
  the shell ends (checked by its pid and start time), a renewal fails (the claim was released, finished or taken
  over), or `--max` is up (240 minutes by default, at most 720). `--json`: `{task, claim, watcher, watching,
until}`. The skills pre-approve it and use it before long commands.

### Removed

- **The old flat commands** (`atm start`, `done`, `review`, `block`, `show`, `list`, `sprints`, `commit`, `serve`,
  `check`, …): "No such command". No aliases.
- **`atm loop run <id> -- <command>`** (formerly `atm run`, T-437): atm runs no command it is given (I24,
  `docs/security-architecture.md`); `atm claim hold` replaces it.
- **`atm2`** and its launcher: the tree is `atm`.

### Docs

- **ADR-001**: filtering and search stay in the dashboard (T-435). The coding guides (`docs/guides/`) are linked from
  `AGENTS.md`.

## [0.30.0] - 2026-11-04

The sprint _Viewer fixes_ (release 0.30.0).

### Added

- **`atm commit <id> --dir FOLDER`** (T-405, repeatable, beside `--file`): every change git lists under the folder
  (modified, new, deleted, renamed), for a generated folder the task rebuilt, such as CompMD's runtime after an
  upgrade (T-398 named 230 files one by one). Refused for the repository's root or above, a path outside it, the task
  folder, a file, a folder with nothing changed, and, as a whole, when a changed file under it is one another agent's
  claimed task lists in its `files`. atm-lib: `folder_changes(project, task_id, folders, cwd)`
  (`tests/lib/public-surface.json`); the vcs: `changes_under`; `host/git.py`'s `run_git` takes `strip=False`.
  `/atm:do-task`, `/atm:loop-tasks` and `plugin/CLAUDE.md` say when to use it.

### Changed

- **CompMD 0.5.0** (T-406): `@compmd/processor`, `render`, `sandbox` and `vite` at 0.5.0, the runtime in
  `plugin/assets/compmd/0.5.0/` (0.4.0's removed). Its frames speak frame protocol version 4, so page and frames ship
  together; Shiki and Temml ship once, beside the frames (`highlight.js`, `math.js`), not also beside `compmd.js`.
  `plugin/docs/compmd-llms.txt` is its `llms.txt` at `v0.5.0`, unchanged since `v0.4.0` but for atm's header.
- **A Markdown document's gutter numbers every line** (T-406), 1, 2, 3…, as an editor's does, instead of each block's
  first line (T-400): each line beside its own text, where CompMD drew it (the view's `lines()`, re-read on its
  `layout` event), a paragraph's later lines too; lines that share a visual line share a row (`3–4`); lines that draw
  nothing (blank lines, frontmatter, fences, a diagram's source after its first line) spread over the gaps between,
  fainter. `:L<n>-L<m>` marks exactly those lines, in the gutter and on their text's boxes, not their whole blocks.
  `gutterRows` in `lib/compmd.ts` replaces `blockSources` and `placeBlocks`; `CompMd.svelte`'s `onlines` replaces
  `onblocks`.

### Fixed

- **The document viewer's contents stay readable with many headings**: the list's entries were squeezed to fit its
  height (a flex column whose entries' `overflow: hidden` let them shrink); now each keeps its height and the list
  scrolls.
- **A card on the Omniboard opens its task over the Omniboard** (T-411), instead of switching to the project's
  page: `openOnBoard` in `lib/state.svelte.ts` loads the card's project's data underneath (tasks, claims, worktrees,
  as its page would; not its saved view) and opens the details, kept current by the refresh until they close or the
  page changes (`peeking`); the document viewer opens for that project too. The project chip and "+ N more" still open
  the project; a card whose task its project's data doesn't have opens the project, as before. The Omniboard's ⓘ
  says so.
- **`atm help` lists every command's options again** (T-409): its overview had drifted from the commands' own
  `--help`: `edit`'s requirement, use-case, component, related, release, review and `--with` options, `add`'s, `status`
  and `list`'s `--release`/`--component` (and `list --archived`), `check --files`, `commit --record` and
  `sprints close --reviewed` / `sprints delete` are in it now; `add --requirement`'s help says an entry may be a link.
- **Files inside a git submodule open in the document viewer** (T-408): the viewer refused them as if git ignored
  them, since `git check-ignore` in the project's repository refuses a path inside a submodule and the check fails
  closed. The vcs layer now asks the submodule's own repository (`ignored` and `tracked`, down to the innermost
  submodule; any git error still refuses), and the documents route gives `submodule` (`{path, commit, repository}`,
  the vcs's new `submodule_of`), so **Open on GitHub** links to the submodule's repository at its commit (or doesn't
  show when its remote isn't a web address).

## [0.29.0] - 2026-11-03

The sprint _Document Viewer_ (release 0.29.0): open the documents and files a task refers to inside the dashboard
(`docs/compmd-viewer-design.md`).

### Added

- **A project's files for the document viewer** (T-392): `atm serve` answers
  `api/v1/projects/<id>/documents?path=` (what the file is, and the CompMD document atm wraps it in: Markdown as it
  is, code in a fence of its language, an image as a Markdown image) and `…/files?path=` (an image's bytes). Read-only
  and checked by atm-lib (`lib/documents.py`): a relative path without hidden parts, no key files, no file git
  ignores, no symlink on the way, 1 MB at most (5 MB for an image). The version control gains `file_stamp`,
  `read_file`, `ignored`, `tracked` and `head`.
- **The document viewer's window** (T-393): `#doc=<path>[:L<n>[-L<m>]]` in the URL opens a file of the project in a
  window over the details panel, rendered by CompMD from the document atm wraps it in (`DocumentViewer.svelte`,
  `lib/documents.ts`). It moves by its title bar and resizes from a corner grip (the arrow keys too: Shift resizes),
  stays inside the window and keeps where it was (`documentViewer` preference); on a window narrower than 720 px it
  fills it. The document is a page on a desk (border, shadow, margins), which a theme may restyle (`--doc-page-*`):
  Hand-drawn writes it on its ruled notebook page, Sticky Notes tapes a sheet to its board. Scrolled, the title bar
  compacts, as the dashboard's and the dialogs' do (`compactAt` in `lib/scroll.ts`, shared by the three). Back (its
  button, Escape, the browser's) returns to the document before; × closes it, back past every document opened in
  it. The title bar has
  the document's first heading and path, **Copy path** (with `#L<n>`) and **Open on GitHub** (or GitLab, Bitbucket,
  Gitea: the file at the current commit, for a file git tracks). The file is asked for again on the dashboard's
  refresh, a 304 while unchanged; a missing file says "Not in the project", one atm doesn't show "Can't be shown here".
- **Lines and images in the viewer** (T-394): a code or text file has its line numbers in a gutter (its lines don't
  wrap; the block scrolls sideways), and `#doc=…:L40` or `:L40-L45` scrolls to the lines and marks them. A changed file
  re-renders where the reader is. A relative image in a document loads from the files route (resolved from the
  document's folder); any other image still shows its alt text. Markdown documents get their line numbers from
  CompMD's renderer once it gives them (T-400, blocked on that release).
- **Relative links and the Files list open the viewer** (T-395): a relative link in task text (`docs/x.md`,
  `docs/x.md#routes`, `src/app.ts#L40-L45`) opens the file in the document viewer, resolved from the project's root;
  one inside a document is resolved from its folder; one leaving the project stays text. `#L…` opens at the lines,
  another fragment at the heading with that slug (Copy path keeps it). Every file in the details panel's Files list
  is a link (a folder stays text). Help and What's new come with the plugin: their relative links stay text.
- **Line numbers in Markdown documents** (T-400): the viewer's gutter numbers each top-level block of a Markdown
  document with its first source line, counted from the file's first (a frontmatter's lines too), beside where the
  block was drawn; `#doc=…:L<n>-L<m>` scrolls to and marks the blocks those lines fall in. The mapping is CompMD
  0.4.0's: the document's request asks for `origins`, and the view's `rectsAt` places each block, measured at its first
  and last offset (`blockSources`, `placeBlocks` in `lib/compmd.ts`; `CompMd`'s `onblocks`). Every line numbered, as an
  editor does, waits for CompMD 0.5.0's text-precise positions (T-406).
- **Text-fragment links** (T-391): a link ending in `#:~:text=…` ([text fragments](https://web.dev/articles/text-fragments))
  opens the document at the first match, marked (the CSS Custom Highlight API), until the next click; prefix, suffix
  and ranges work, and text it doesn't find opens the document at the top with a note. A `requirements` or `use_cases`
  entry written as a link (`[SR-2.1](docs/x.md#:~:text=SR%2D2.1)`) is a link in the details panel; cards show its
  text. `/atm:create-tasks`, `/atm:do-task`, `/atm:loop-tasks` and `plugin/CLAUDE.md` tell agents to write references
  that way: relative links for files, text fragments for requirements and places in a document, with `-`, `,` and `&`
  encoded. Help says references open the document.
- **Contents in the viewer** (T-402): a Markdown document with two or more headings has a faint contents button at
  its top left, in view as it scrolls; hovered or focused, the button grows into the list of headings (h1 to h3, by
  level; at once with reduced motion), so the pointer is inside it all along, the section being read marked; a pick
  scrolls there and the list hides, as it does when the pointer leaves or on Escape (which closes the list before
  the viewer). Read from the headings CompMD rendered.
- **`atm edit` changes requirements and use cases** (T-401): `--add-requirement`/`--remove-requirement` and
  `--add-use-case`/`--remove-use-case` (each repeatable) take an ID or a Markdown link to where it is defined
  (`[SR-2.1](docs/x.md#:~:text=SR%2D2.1)`); an entry already there isn't added twice, and an empty one is refused
  (exit 2, nothing written). atm-lib: `edit_existing_task` gains `add_requirements`, `remove_requirements`,
  `add_use_cases` and `remove_use_cases` (`tests/lib/public-surface.json`). `/atm:create-tasks`, `/atm:do-task` and
  `plugin/CLAUDE.md` list the flags.
- **Requirements and use cases one a line** (T-403): the details panel lists them as it lists Files (`.detail-refs`,
  sharing `.detail-files`' styles), one entry a line; an entry written as a link looks like a file link, a bare ID is
  text. Cards keep their badges.
- **Document styles** (T-404): **Document style** in the ⋯ menu, under Theme (`#doc-style-select`, the `docStyle`
  preference, `DOC_STYLES` in `lib/appearance.ts`): **Auto** (the theme's page, as before), **GitHub** (a README:
  sans-serif, 980px, ruled `h1`/`h2`, striped tables), **Docs** (an 18px serif column 44rem wide) or **Magazine**
  (Didot/Bodoni headings, a double rule under the title, a drop cap, pull quotes, one red accent), each in light and
  dark. They are host styles, the dashboard's own (`themes/doc-styles.css`, after the ideas of CompMD's editor's
  `frame.css`), set on the viewer as `data-doc-style`; the themes' pages (Hand-drawn, Sticky Notes) apply to Auto
  only. A code or text file keeps its gutter and only takes the style's paper and colors. The single file grows by
  11 kB, to 571 kB.
- **The single file's guardrail goes from 550 to 600 KiB** (`tests/e2e/guardrails.spec.ts`, decided with Hakan): the
  document viewer took it to 559 kB, and CompMD's coming upgrade needs room.
- **Help has a Documents section** (T-396): what opens the document viewer, where it opens (a heading, lines, a
  piece of text), what it shows and how its window works.
- **A link to the dashboard itself opens in place** (T-394): a web link to the page's own address with a `#…` (a
  document's or a view's URL) follows its hash in the same tab, a history entry for Back; every other web link still
  opens in a new tab, without access to the page.

### Changed

- **CompMD 0.4.0** (T-398): `@compmd/processor`, `@compmd/render`, `@compmd/sandbox` and `@compmd/vite` 0.4.0 (the
  Mermaid pack stays 0.1.1); the runtime is `plugin/assets/compmd/0.4.0/`. **Math typesets** (Temml, as MathML) in
  task text, Help, What's new and documents, which 0.28.0 showed as TeX; **code blocks are highlighted** by CompMD
  (Shiki, GitHub's light and dark, following the dashboard's mode), in task text and in the document viewer, its
  gutter unchanged. No atm code changed for either, and the page's CSP is the same. `plugin/docs/compmd-llms.txt` is
  CompMD's guide at `v0.4.0` (its body unchanged). The runtime folder grows from 11 to 18 MB: Shiki's grammars ship
  in the page's runtime and again in the frames' (CompMD's packaging), each loaded only for a block of its language.
  CompMD 0.4.0 also maps a rendered block to its source lines (`origins`), which T-400 needs.

## [0.28.0] - 2026-11-03

The sprint _Rich Markdown_ (T-284 to T-397): task text renders with CompMD (`docs/compmd-rendering-design.md`). Also
designed in it: opening referenced documents in a viewer (T-336, `docs/compmd-viewer-design.md`; built by the backlog
tasks T-391 to T-396).

### Added

- **Task text renders with CompMD** (T-284): the details panel renders a task's description, notes, the review note
  and a blocked task's questions with CompMD (Markdown with components) instead of the dashboard's own Markdown subset:
  GFM tables, task lists, strikethrough, footnotes, nested lists, alerts, and CompMD's layout and control components.
  The dashboard puts one frontmatter in front of every text when it renders it (never stored), giving the text its
  task as `md.data.task`: its fields and atm's derived values. Until CompMD has loaded the text's place is empty; if
  it can't load, the text shows as written. Readers never see CompMD's diagnostics.
- **Mermaid diagrams** (T-285): a ` ```mermaid ` block draws a diagram, through the `@comp-markdown/mermaid` pack
  (0.1.1), ambient, run by `@compmd/sandbox` in a strict frame (an opaque origin with no network). Diagrams follow
  light and dark mode; one that Mermaid can't read shows its code.
- **CompMD's guide for agents ships with the plugin** (T-286): `plugin/docs/compmd-llms.txt`, CompMD's `llms.txt` as
  of `v0.3.0`. `/atm:create-tasks` lists what renders in atm and points to it, as do `/atm:do-task`,
  `/atm:loop-tasks` and `plugin/CLAUDE.md`; agents read the local copy and never fetch it. Help describes what task
  text renders.

### Changed

- **`atm serve` serves the plugin's assets at `/assets/`** (T-284, T-285): the CompMD runtime
  (`plugin/assets/compmd/<version>/`: `compmd.js` and the processor's WebAssembly), the sandbox's frame documents and
  the Mermaid pack's module, built by `@compmd/vite` from `dashboard/compmd.config.json`. GET and HEAD only; `.js`,
  `.wasm` and `.html`; plain path segments; regular files reached through no symlink; readable cross-origin (the
  frames have an opaque origin), a frame document sandboxed (`Content-Security-Policy: sandbox allow-scripts`).
- **The page's Content-Security-Policy** adds `'wasm-unsafe-eval'` and the asset folder (with the page's own origin)
  to `script-src`, and `frame-src` for the same folder; never `'self'`.
- **Task text is made safe before it renders:** an image that isn't `data:` shows its alt text and is never
  requested; a link other than `https:`, `http:`, `mailto:` and `#` becomes text; a component the text defines in a
  fence is never given to the sandbox.
- **One Markdown renderer:** Help (`docs/help.md`) and What's new (`plugin/WHATS-NEW.md`) render with CompMD too,
  loaded the first time one of them opens; the dashboard's own Markdown parser (`src/lib/markdown.ts`,
  `Markdown.svelte`) is gone. Tooltips and card excerpts show text without its marks (`src/lib/plain-text.ts`). The
  single file is 9 kB smaller. About names what renders Markdown (_Rendering_: CompMD, with its version, license and
  site, read from the installed package at build time), and Help links CompMD's and Mermaid's sites where it
  describes task text, and draws its diagram example.
- **Help and What's new are one kind of dialog** (`Dialog.svelte`'s `scrollItem`): the title stays, with a hairline
  under it, and the content scrolls below it without a scrollbar, the ▲/▼ hints counting Help's sections or the
  releases; once it has scrolled, the title compacts, as the dashboard's title bar does. What's new now moves focus in
  and back like the other dialogs.
- **What's new shows the newest 10 releases** (`RECENT_RELEASES` in `dashboard/build/changelog.ts`, the only ones
  embedded), ending with a link to `plugin/WHATS-NEW.md` on GitHub, which keeps every release.
- **README:** the Tenets section (T-389), and CompMD named, with its site, where it describes the dashboard.
- **`npm run size`** (T-342) lists what the single file is made of, largest first; Help and What's new are embedded as
  text and parsed when the page loads.
- **Development:** `npm run build` also builds the CompMD runtime (`vite.compmd.config.ts`); `npm run check` rebuilds
  it into a temporary folder and fails when the committed files differ. The dev server forwards `/assets/`.
- **Development dependencies:** `minimatch` (used by ESLint and typescript-eslint) is pinned to 11.0.1 through
  `overrides` in `dashboard/package.json`, for GHSA-g3hv-75wg-m249 (a denial of service through crafted patterns).
  `deepmerge` 4.3.1 (used by `@sveltejs/vite-plugin-svelte` on its own configuration) has GHSA-gcqx-w48m-w2h4 and no
  fixed release yet; neither ships with the plugin.

### Fixed

- **An ⓘ explanation near a popup's right edge was cut off** (Activity's _Where the time went_): the popover now moves
  left to fit inside what clips it (`InfoTip.svelte`).
- **`atm serve` lost track of running servers** (T-390): `stop` removed the server's record after five seconds even
  when the server was still running, and two `atm serve` at once (two sessions' hooks) could each start one, the
  second record replacing the first; the lost servers kept running, unseen by `status` and `stop`. Now `stop` ends a
  server that outlives the wait (SIGKILL) and drops the record only once it is gone; starting holds a lock
  (`ATM_HOME/server.lock`), so two starts make one server; and `status` and `stop` find a server of this atm folder
  that the record doesn't name, on the 20 ports from `--port` (`whoami` and the record now carry `home`, a hash of
  the folder's path): `status` reports it (`unrecorded` in `--json`), `stop` stops it.

### Known

- Math shows as its TeX source: `@compmd/sandbox`'s host mode doesn't typeset it yet (a CompMD fix to come).

## [0.27.0] - 2026-11-03

The sprint _Layered Architecture_ (T-360 to T-388): atm-cli rebuilt in layers (`docs/layered-architecture.md`).
Commands, their output, exit codes and files are unchanged unless listed below; the atm-cli suite checked that at
every step.

### Added

- **A malformed task file no longer blanks the dashboard** (T-377): the dashboard reads the project leniently and
  shows what atm finds wrong in a footer notice, with the details in a list. Entries that aren't tasks are left out,
  tasks with bad IDs stay, a dependency list that isn't a list shows as the IDs it can read, and unusable vocabulary
  lists fall back to the defaults. A task with a problem is never _ready_ (`derived.problems`, and `problems` on the
  response). Commands still refuse such a file. `atm list --derived [--tolerant]` prints the same views as JSON.
- **`GET api/v1/projects/<id>/tasks`** (T-364, T-365, T-372): a project's tasks as views `{task, derived}`, where
  `derived` holds atm's own kind, readiness, `waiting_for`, effective review mode and release, stage and problems.
  Also returns `meta` and `bytes`. Filters are query parameters; `?archived=true` returns the archive. Answers 304
  with an ETag, and 400, 404 or 413 on errors. The dashboard loads tasks and the archive only from this route.
- **atm-lib, a Python surface for tools** (T-376, T-383, T-384): `atm.lib` (its `__all__`) and `atm.boot`
  (`open_project`, `open_memory_project`, `open_registry`), imported from the repository's `atm-cli/`, not from the
  shipped `atm.py`. There is one function per status change (`start_task`, `review_task`, `done_task`,
  `reject_task`, `approve_task`, `request_changes`, `block_task`, `unblock_task`, `reopen_task`, `skip_task`,
  `fail_task`, `release_task`). Sprint, release and task edits take keyword arguments (`add_sprint`, `edit_sprint`,
  `close_sprint`, `delete_sprint`, `add_release`, `edit_release`, `edit_existing_task`). `commit_task` takes
  repository-relative paths. Also `expire_claims`, `get_workflow` and `task_views`. The names and signatures are
  frozen in `tests/lib/public-surface.json`.
- **Schemas for atm's data and answers** (T-362, T-367, T-382): in `atm-cli/atm/common/schema/`, generated into
  Python TypedDicts and the dashboard's TypeScript types. They include nullable fields, maps, the project summary
  and the `atm status` report.

### Changed

- **atm-cli is built in layers** (T-361 to T-376, T-378 to T-381, T-385): common, host, db, vcs, atm-lib, boot, cli
  and api, each in its own folder. The build refuses any import the layer rule forbids. Every command and the REST
  API go through atm-lib, and only `host/` runs git.
- **The CLI and the server are two processes** (T-379): `atm serve` starts the server through the plugin's internal
  launcher `plugin/scripts/atm-serve` (the same `atm.py`, run with `--server`), not `atm _serve-child`. Nothing
  changes for users, skills or permissions.
- **The dashboard takes its rules from atm** (T-366, T-371, T-372, T-387). It used to work these out itself:
  - a task's readiness and what it waits for;
  - whether it can be done together with you now;
  - its review mode and its release;
  - the archive notice.

  Worktree copies (`worktrees.json`) now give their tasks as `{task, derived}` views, computed in their own
  worktree. Every request the dashboard makes goes through `src/lib/api/http.ts` (T-365).

- **One meaning of "the branch"** (T-385): with a detached HEAD, the short commit ID is used wherever a branch is
  shown: claims, the project summary's `git.branch`, `working` and the worktree list. A repository with no commit
  yet reports its branch (e.g. `main`) instead of none.
- **Status changes are conditional writes** (T-368): when two agents start the same task at once, one gets it and
  the other gets _claimed_. `tasks.json` is written only when its data changed (T-369), so a read-only `atm next`
  doesn't make open dashboards reload.
- **The server checks the task folder's symlinks on every request** (T-374), not once at start: a file linked after
  the server started is refused too, and a task folder with a linked file is refused whole.
- **Development:** `npm run dev` runs the real REST API from this checkout on a temporary `ATM_HOME` (T-375, T-386).
  It restarts when `atm.py` is rebuilt, lists a folder without a task file as missing, and serves the page under the
  server's Content-Security-Policy plus what Vite needs.

### Removed

- **The raw routes `p/<id>/tasks.json` and `p/<id>/tasks-archive.json`** (T-374): they answer 404. A 0.26.0 page left
  open across the update keeps its board and offers the reload (checked in T-388).

### Fixed

- **`atm serve` could judge a project by another project's archive** (T-378): the archive lookup was global. Each
  project now uses its own.
- **The dashboard showed a task as waiting on an archived dependency** (T-366): an archived task counts as done, as
  it does in atm.
- **A task file with a string where a list belongs broke the page** (T-377).

## [0.26.0] - 2026-11-02

### Added

- **`atm archive` says what stays, and why** (T-352, found in T-277): after what moves (or would, with `--dry-run`),
  a line on the finished tasks kept in `tasks.json`, grouped by reason: in an open PR, finished in the last
  `keep_days` days, finished on or after `--before`, not in the `--sprint` chosen (`kept: [{id, reason}]` in
  `--json`).
- **`atm unarchive` says when the next archive moves a task back, and what a wrong ID is** (T-357, found in T-277):
  a task brought back that is still finished and old gets a line saying the next `atm archive` moves it back unless
  reopened (`moves_back` in `--json`); an ID it can't bring back is named as _already in tasks.json_ or _no such
  task_, instead of one list for both.
- **`atm deps` lists archived dependents** (T-358, found in T-277): _is waited on by_ also names the archived tasks
  that depended on the task, marked `(done, archived)` as the _waits for_ side already marks them (also in `--json`).
- **`atm --dir PATH <command>`** (T-351, or `--dir=PATH`): runs any command on the project at PATH, as if started
  there (relative paths in the command count from PATH), without changing directory first; a missing folder is an
  error. `atm serve --dir` keeps its own meaning.
- **Graph auto-fit** (T-341): _Auto_ (`#graph-auto-fit`, on by default, saved as `graphAutoFit`) refits the graph
  when the filters, data, Hide/Dim or panel size change; panning or zooming turns it off.
- **Fit All or Matches** (T-341): `#graph-fit-all` (F) and `#graph-fit-matches` (Shift+F, without the grayed-out
  tasks; disabled when the same). The last one pressed is what auto-fit fits (`graphFitTarget`). `fitBox`, `nodesBox`.
- **`atm commit <id> --record <rev>`** (T-343): records an existing commit on the task without committing, for a
  task whose commit a rebase or cherry-pick replaced; the revision must be a commit on the current branch. A hint
  when its message doesn't mention the task. `--file` is now checked by atm (needed unless `--record`).
- **Animated fits** (T-341): fits, zoom buttons and filter changes glide (280 ms, `interpolateView`); not with
  reduced motion.
- **`atm sprints delete <name> [--move-to S|backlog] [--force]`** (T-339): deletes a sprint created by mistake. An
  empty one goes at once, closed too; an open one's unfinished tasks move (backlog by default). Refused for a closed
  sprint that had tasks, while a task in it is in progress, and without `--force` for an open one with history.
  `/atm:plan-sprint` mentions it, for when the user asks.
- **Open tasks left in closed sprints** (T-330): `atm status` warns about them (`open_in_closed_sprints` in
  `--json`), `atm check` warns about each, and `atm reopen` of a task in a closed sprint suggests `atm move <id> --to
backlog` or `--to active` (`hint` in `--json`), moving nothing. `/atm:plan-sprint` shows them first as candidates.
- **An Agents tab on the Projects Overview** (T-333, `#overview&view=agents`, remembered as `overviewTab`): every shown
  project's agents on one timeline, a lane per agent or person across projects naming the projects it worked in, a
  bar opening its task in its project. It reads each project's `tasks.json` and `claims.json` while shown
  (`lib/overview-agents.ts`; conditional on refresh), with its own zoom and Live. `AgentsTab` takes a timeline, view
  state and click handler. A project's own `#view=agents` no longer changes the overview's remembered tab.
  The overview's _Active only_ is now _Hide inactive projects (N)_, the same setting, shown only when a project would
  be hidden; the separate "N inactive projects hidden" note is gone.
- **Activity on the Projects Overview** (T-328): the title bar's Activity chart and popup for every shown project
  together (statuses read by kind, task IDs as "Project: T-1"), its own period, and a task opening in its project.
  Stacked and colored by project (the Progress tab's colors): the pill's bars, the completions, who was working
  and the time-per-task dots (`projectTasks`). The insights popups now scroll inside the window rather than run under
  the status bar. The overview now loads every project's
  `tasks.json` and `claims.json` while shown (`lib/overview-data.ts`, which `lib/overview-agents.ts` became), rather
  than the summary growing; `ActivityWidget` takes the tasks, period state, a click handler and the breakdown.
- **A Progress tab on the Projects Overview** (T-329, `#overview&view=progress`): a row per shown project with its
  done of total, its active sprint (done of total, due date, goal on hover) and open releases, opening the project's
  own Progress tab; then the burndown of every project's tasks together (last 14 days or all time, with the forecast)
  and the velocity: tasks done per day (last 14), week (last 10, the default) or month (last 6, 30 days each), stacked
  in a color per project with a legend (the projects' sprints don't line up). `projectProgress`, `velocityByPeriod`
  in `lib/overview-data.ts`. The shipped file's size guardrail goes from 525 to 550 KiB (T-342 trims).

### Changed

- **Archive tests** (T-359, after T-277): scenarios for archiving a second time (the archive grows, `meta.archived`
  counts all), archiving with nothing to move, bringing back several tasks at once and `list --archived --json`;
  component tests for the subtitle's archived toggle and the List's _N archived tasks hidden_ (new
  `TaskGrid.component.test.ts`).
- **The Omniboard shows the active sprints by default** (T-340): each project's active sprint's tasks, with their own
  counts and _+ N more_, from the new `board_active_sprint` in `api/projects` summaries (`null` without an active
  sprint; `atm summary` too). _All tasks_ (`#board-scope`, remembered as `boardScope`) shows every task, as before; a
  note names the projects without an active sprint. An older server's summary falls back to the whole board.
- **Graph toolbar** (T-341, `.graph-toolbar`): grouped, with segmented switches and a compact zoom; under 920 px the
  hint hides and the toolbar wraps. e2e runs with `reducedMotion: 'reduce'`; `openDashboard(…, { graphAutoFit:
false })` opens a project without auto-fit. The shipped file's size guardrail goes from 500 to 525 KiB (T-342 looks
  for what makes the file grow).
- **The tabs sit right under the title bar** (T-334), 12 px below the subtitle instead of 38 px (`.topbar`'s bottom
  padding and margin), on the overview and on a project's page alike; `.landing` lost its 24 px top padding.
- **One look for the tabs** (T-346): a project's view tabs look like the overview's, on a line with the selected tab
  open onto the page; the views no longer sit in a framed, filled panel (`.view-panels`), and their content lines up
  with the page's edges.
- **Richer Task List cards** (T-338, `TaskCard`, `lib/cardfacts.ts`): the description's first two lines and the
  latest outcome or handoff under the chips, and a column on the right with who created it, worked on it and (when
  someone else) finished it, when it was done, started or created, and its work time. One column under 760 px.
- **A new project card on the overview** (T-335, `ProjectCard`): some depth (a soft shadow, a light top edge, a lift on
  hover); a title band with the name on one line, a hairline under it and the 14-day sparkline at its right; what needs
  you as a badge on the card's top-right corner; the active sprint's ring marked; quiet labels (_Sprint_, _Now_,
  _Next_) and the last finished task led by its time; the stats line as a caption under the sprint line. The task at
  work (or next up) is a mini task card on a stack of tilted cards, one per other task in progress or ready (at most
  three, from the summary's board counts), with _+ N more_. A card with nothing to show centers its note.

### Fixed

- **A dependency on an archived task** (T-356, found in T-277): `atm add` (`--dep`, or `dependencies` in
  `--json-file`) and `atm edit --add-dep` accept an archived task, as `atm check` does (it counts as done); before,
  they said it didn't exist. An ID in neither file is still refused.
- **`atm show` marks an archived task** (T-353, found in T-277): `· archived` in its header, `archived: true` in
  `--json`; before, only its archived dependencies said so.
- **The Projects Overview counts each project's archive** (T-355, found in T-277): its Activity, Progress and Agents
  load each project's `tasks-archive.json` with its `tasks.json` (conditionally; a missing one is empty) and count the
  history as the project's own pages do (`withArchive`: a task in both files is the live one).
- **The archive one click away** (T-354, found in T-277): the subtitle's _N archived_ is a toggle for Include archived
  (_showing N archived_ while on, `aria-pressed`), and the List ends with _N archived tasks hidden · show_; before,
  only the checkbox at the foot of the Filters popup showed them.
- **The Activity popup's periods and hover** (T-350): a period still running (Today, This week, This month) spans
  all of it on the charts' time axis, what's to come empty (`rangeAxis`): on a Monday, This week was one bar across
  the whole chart. The hover's tooltip sits beside the pointer, on the side with room, inside the popup (it was
  offset by half a bar's width, so a wide bar pushed it out), lists at most five tasks, and keeps showing when the
  pointer moves straight from one chart to another. It is placed against the window, so near the popup's bottom it
  no longer grows the popup's scroll area (the popup flickered). The same in a project's and the overview's popup.
- **Scrolling honors “reduce motion”** (T-345): the detail panel's paging and sections, dependency links, Markdown
  anchors and scroll hints jump at once when the system asks to reduce motion (`scrollBehavior`), rather than glide.
  For development: screenshots have Linux baselines only, made in Docker (`npm run test:e2e:visual[:update]`), of
  parts rather than whole pages, with a small pixel tolerance; `npm run test:e2e` leaves them out; traces only on
  CI's retry; three tests that read the page before it was drawn now wait for it.
- **Projects Overview has an icon in the project selector** (T-348): a grid (`layout-grid`), where each project shows
  its logo.
- **The Omniboard's Active sprints shows the sprints' tasks, no more, no less** (T-349): its To Do column was the
  loop's list, missing the tasks done with you and those waiting on dependencies (and, in _All tasks_, every other
  sprint's), and Done held only the last 24 hours. Now To Do has every to-do task (`todo_order`: the ready ones in the
  loop's order first, then with you, then waiting; a card says _With you_ or _Waits on T-…_, from `with_user` and
  `waiting_for`), and the active sprints' Done every finished task of them. _All tasks_ keeps the last 24 hours'
  Done. The column is _To Do_, not _To Do · ready_.
- **“Needs you” counts only what you can take up now** (T-347): a to-do task to do with you (`with: user`) counts only
  when it is in the active sprint (any, without one) and its dependencies are done; before, every such task did, also
  in planned sprints and the backlog. Reviews and questions for you count as before. The same in `atm summary`
  (`needs_you.together`, `needs_you_tasks`) and a project's title bar (`needsYouReason`'s scope).
- **The “needs you” list on a project card stays inside the window** (T-332): lined up with the chip's right edge, it
  ran off the left of the window on cards in the first column; `NeedsYouMenu` now shifts it back in when it opens.

## [0.25.0] - 2026-11-01

### Fixed

- **The sprint table lists the active sprint first** (T-323): the open sprints follow the loop's order (the active
  one, the planned ones, the backlog), as the table says, not the order they were added in; a sprint started after
  others were planned was listed after them. The Progress panel's sprint rings follow the same order.

### Added

- **`atm components`** (T-324): lists the project's components (`meta.components`) with their label, globs, review
  mode and how many tasks have them, archived ones too. **`atm components add <id> [--label T] [--path GLOB]...
[--review MODE] [--from-label L] [--assign]`** defines one in a single locked write: `--from-label` turns a label
  into the component on every task, in `tasks.json` and `tasks-archive.json`, and drops it from `meta.labels` (its
  text becomes the component's label); `--assign` also gives it to every task whose files its globs match. For
  projects that marked their parts with labels before components existed. It refuses a component already there, a
  bad ID or glob, and a label no task has (a typo), writing nothing. `plugin/CLAUDE.md` lists it among the _Define_
  commands.
- **`atm components edit <id> [--label T] [--add-path GLOB]... [--review MODE] [--from-label L] [--assign]`**
  (T-326): changes an existing component the same way, so a second label can move onto it (`--label` and `--review`
  empty remove them); it refuses an unknown component, naming them.

### Changed

- **The scope bar replaces the sprint header** (T-323, SR-7.2): the Kanban, List and Graph open on the active sprint,
  and the bar above them (`#scope-bar`) says which tasks they show, kept in step with the Sprint filter. Its menu
  (`#scope-trigger`) picks one: the active sprint, a planned one, the backlog, all tasks, or one of the last five
  closed; several, picked in the filters, show as _Filtered: N selected_. It carries the one progress figure for its
  tasks, and _showing N, filtered_ (with ✕ to clear the other filters and the search) when they narrow the board
  further. Hints name the skill to run next: close the sprint (`/atm:close-sprint`) once its work is done, with its
  release ready to ship and the backlog to pull from; settle what's in review or blocked first; start a planned
  sprint, or one at all when none is active (`/atm:plan-sprint`). A project without sprints has no bar. The Sprint
  filter now scopes only the Kanban, List and Graph: the Progress tab shows every sprint (it focuses one itself, by
  its rows), and the Agents tab grays out by the other filters alone.
- **The active sprint, whichever it is**: the Sprint filter's value for the active sprint is `:active`, so a saved
  view follows the project to its next active sprint; while none is active it selects nothing. New views and views
  saved before this version without a Sprint filter open on it (the saved view's `version` is 2).
- **Markers for sprint states**: ▶ the active sprint, ✓ a closed one, in the scope bar and its menu, the Sprint
  filter and the Kanban's sprint lanes.
- **The List groups by sprint: the planning view** (T-323): where it shows more than one sprint (All tasks, or
  several picked in the filters), a section per sprint in the order of the work: the active sprint, the planned ones
  in order, the backlog (with how to plan it, `/atm:plan-sprint`), then the closed ones folded into one row
  (`#list-closed-toggle`; open while a search or filter narrows the list, and in a project not migrated yet, whose
  finished phases are read as closed sprints). Each section's header has its tasks, how
  many are done and the sprint's goal. _Group_ (`#list-group`) also groups by label or by component, as
  `/atm:plan-sprint` groups the backlog, or not at all; it is part of the saved view (`listGroupBy`,
  `listShowClosed`). Group and Order sit at the scope bar's end, like the Kanban's options.
- **The Progress tab opens the burndown on the active sprint** (T-323): its tasks, since it started, its due date
  marked; _Show all sprints_ and the range buttons still widen it, and with no active sprint it shows them all. The
  focus is `:active` in the saved view (`progressSprint`), so it follows the next sprint; views saved before this
  version without a focus take it too.
- **Velocity** (T-323, `#velocity`): under the sprint table, a bar per closed sprint, the last ten in order, with the
  tasks it got done (from its report, else its tasks done), the average as a dashed line, and what it carried over or
  had added mid-sprint on hover.
- **Released releases fold into one row** (T-323, `#release-released-toggle`): the open releases first, then
  "✓ 19 released · last 0.24.0", newest first when opened, each with its release date. A release recorded without
  tasks (recovered from git history) shows its name, date and PR only, no empty counts or notes draft.
- **List cards name their sprint**, instead of the phase badge left from before sprints, when the list shows several
  sprints and doesn't group by them (`.task-card-sprint`, as on the Kanban).
- **Search and filters move into the title bar** (T-323): the filter row under the title is gone. A compact search
  box (`#task-search`; `/` focuses it, and it widens while in use) and a **Filters** button (`#filters-toggle`) sit
  with the charts; the button's badge (`#filters-badge`) counts the groups that narrow the board. It opens a popup
  (`#filter-panel`): how many tasks match (`#match-count`) and what is selected (`.filter-chip`), one line per group
  with its most used values first and the rest behind "+N" (Labels with a find box once there are more than ten), and
  _Clear filters_ at its top (`#clear-filters`: the other filters and the search; the sprint stays, it is the scope
  bar's), and Include archived at its foot. _Reset view_ (`#reset-view`), which forgets the whole saved view (filters,
  tab, each tab's options and zoom), moved to the settings menu as _Reset this project's view_. Values are quiet text
  chips with a muted count, a selected one tinted; there
  is no "All" chip any more: nothing selected is all, and a group with a selection has _clear_ by its name. The search
  is a magnifier until used. Escape or a click outside closes it. The scope bar's note names what narrows
  the board: "showing 12, filtered: Type Feature · Labels ux ✕".
- **A ⋮ settings menu** (T-323, `#settings-btn`, `#settings-menu`) at the title bar's right end holds auto-refresh
  (on/off, the interval, when it last loaded), mode, theme and, on a project's page, _Reset this project's view_. The
  reload button stays beside it, showing the auto-refresh state; the separate refresh and appearance menus are gone.
- **The Kanban's toolbar row is gone**: its completion ring of the tasks shown repeated the scope bar's progress, and
  its options (_Group by sprint_, only when the board shows more than one sprint, and _Show skipped_) moved to the
  scope bar's end. A project without sprints keeps _Show skipped_ above the board.
- **The sprint is in the URL** (T-323): `#sprint=active`, `#sprint=Foundations,backlog` or `#sprint=all` opens the
  board on those sprints (names in any case; unknown ones, like a renamed sprint in an old link, are dropped). Picking
  a sprint in the scope bar or the filters writes it, so the address shares what is shown and Back returns to the
  previous sprint; a link with it wins over the saved Sprint filter, and opening another project drops it.
- **Components by their labels** (T-323): cards (now List cards too), the detail panel, the Component filter and the
  List's groups show a component's label ("REST API") rather than its ID, in the project's order. The Progress tab
  has a **By component** table (`#component-table`) for the focused sprint, or all: done, progress and what is left
  per component, tasks in none last; a row filters by its component. The Project tab lists the components with their
  task counts and globs.
- **The Project tab shows sprints, not phases**: its Vocabulary has _Sprints_ (the active one ▶, the planned ones,
  the backlog, the closed ones folded) and its Stats _N sprints · M closed_.
- **Planned and closed sprints** (T-323): a planned sprint's hint says it starts once the active one is closed
  (`/atm:close-sprint`, then `/atm:plan-sprint`); a closed sprint's board folds its empty columns into slim strips so
  Done gets the width, its cards in a grid, and its release reads "released" once shipped.
- **Open tasks left in closed sprints** (T-323): a task reopened after its sprint closed (or merged back open) is
  work no loop takes. The scope bar warns on All tasks and Backlog ("N tasks open in closed sprints", a link to those
  sprints) and on the closed sprint itself; the List keeps such a sprint unfolded; their cards' sprint badge is marked
  ✓ with a dashed outline. atm's side is T-330.
- **The title bar**: the pills on the right line up with the title, and a hairline separates the title row from the
  line under it.

## [0.24.0] - 2026-10-31

**Before the first run in a shared project, update every agent's plugin:** this version turns the project's phases
into sprints, and atm 0.23 or older reads a migrated `tasks.json` as tasks without phases (`atm next` would order by
priority alone, `--phase` would select nothing; nothing is lost or rewritten).

### Changed

- **The skills end tasks by their review mode** (T-315, SR-5.4, SR-4.4): `/atm:do-task` and `/atm:loop-tasks` run
  `atm done` and follow the mode instead of reading "a review is asked for" from descriptions: `none` and `batch`
  are done (a `batch` note is what the end-of-sprint review checks); `blocker` and `async` go to review, `blocker`
  first (the user reviews it now, or an unattended loop stops), `async` while the loop goes on. Reviewing a task
  can approve it or ask for changes (`atm approve`, `atm request-changes`). `/atm:close-sprint` starts with the
  end-of-sprint review of the tasks waiting for it (fixes live, follow-ups `related` in the next sprint), then
  closes with `--reviewed`.
- **`/atm:create-tasks` proposes sprints** (T-303, SR-5.5): for new tasks, the active sprint, a planned one, a new
  one (added with `atm sprints add`, planned, never started) or the backlog, instead of phases and phase names; tasks
  go in with `"sprint"` (or none, the backlog). It pre-approves `atm sprints` and `atm backlog` instead of
  `atm phases`. `atm add` no longer needs a phase.
- **Sprints in the detail panel, the header and the overview** (T-298, SR-7.6, SR-7.7, SR-4.5): the detail panel's
  phase badge is the task's sprint (or _Backlog_, `#detail-sprint`), with its effective release
  (`#detail-release`), and a _Sprint history_ when it was in more than one, flagged once carried twice. The header
  counts sprints and the backlog ("12 tasks across 3 sprints · 2 in the backlog"). `atm serve`'s project summary adds
  `active_sprint` (with progress, due date and goal) and `recent_sprints` (up to four: the open ones, then the latest
  closed), and its `next` follows the loop's default selection (the active sprint); a project card with sprints
  shows rings for them and the active sprint's line ("Ada Lovelace — 1 / 3 · due in 3 days", or "No active
  sprint"). Projects without sprints lost their phase rings with T-320 (Removed, below).
- **Kanban: Group by sprint** (T-296, SR-7.3) replaces _Group by phase_ (`#kanban-group-by-sprint`): one lane per
  sprint with tasks, in the project's order, the backlog last (`buildLanes` in `lib/kanban.ts`, lanes
  `data-sprint`). A card names its sprint (`.kanban-card-sprint`, colored by the sprint's place in the list) only
  when the ungrouped board shows more than one; the "Phase N" badge is gone. The saved view's `kanban.groupByPhase`
  is `groupBySprint` (an old view's value is kept).
- **The loop and do-task work by sprint** (T-302, SR-5.1, SR-5.2): `/atm:loop-tasks` takes a selection, passed to
  every `atm next`: `--sprint S` (repeatable; replaces `--phase`), `--tasks T-1,T-5`, `--all`, `--backlog`; none
  means the active sprint, or every task in a project without sprints. It stops when its selection has nothing
  ready and says why; for a finished sprint, what it got done and what's left, and that `/atm:close-sprint` closes
  it. `--continue` goes on to the next planned sprint (`--sprint` of it); the loop never closes or starts a sprint.
  It pre-approves `atm sprints` to read them. `/atm:do-task` without an ID takes the next task of the active sprint.
  The Kanban's **Next up** follows the same selection (since T-321 it is `atm next`'s own answer, below).
- **Phases become sprints** (T-292, `docs/sprints-and-releases-design.md` SR-8.1): `atm migrate`, which every skill
  runs first, converts a project with phases once, in `tasks.json` and `tasks-archive.json`. Each phase with tasks or
  a name becomes a sprint named after it ("Phase n" when unnamed, " (phase n)" added to a taken name), in phase order;
  one whose tasks are all finished is `closed` (start, end and a report from its tasks), the others `planned`, none
  active (it says to plan one with `/atm:plan-sprint`). A task's `phase` becomes `sprint` with a `sprint_history`
  entry from its `created_at`; `phase` and `meta.phases` are removed. The files are staged, not committed, and
  `atm migrate --json` lists the new sprints as `sprints_from_phases`. A task with a phase merged into a migrated
  project joins its phase's sprint at the next `atm migrate`. `atm serve` migrates the projects it serves too.
- **Progress tab by sprint** (T-297, SR-7.4): the phase table is a sprint table (`SprintTable.svelte`, `#sprint-table`,
  rows `data-sprint`): one row per sprint with tasks, in the project's order, then the backlog; a sprint's state and
  due date next to its name; a closed sprint shows when it closed and its report (carried to, added mid-sprint), and
  two or more fold into one row. Estimates add up in the loop's order: the active sprint, the planned ones, the
  backlog (`forecastSprints`, `nextInLoop` in `lib/forecast.ts`; `forecastPhases`, `phaseRanges` and `activePhases`
  are gone). The burndown focuses on a sprint; its default range is since that sprint (or the one the loop works on)
  started; a closed sprint's chart ends where it closed, and the due date of an open one is marked. The saved view
  keeps the focused sprint (`progressSprint`; a saved `progressPhase` is dropped, a `phase` range reads as
  `sprint`). The Progress panel's _By phase_ is _By sprint_: a ring per open sprint and the backlog, one chip for
  the closed sprints.
- **The Kanban's Next up comes from atm** (T-321): the project's Kanban marks the first task of its summary's `next`
  in `api/projects` instead of applying the loop's rule itself, so it is always the task `atm next` hands out, also
  when the browser can't see why another isn't (a claim, a task done or waiting in another worktree). The summary's
  `next` now follows `atm next` exactly, tasks back from review first (`loop_order` in `claims.py`, shared by both).
  The dashboard's `nextUp()` and `next-up-parity.test.ts` are gone; the To Do column orders ready tasks by priority,
  then ID, for reading only.
- **Releases recovered from past PRs** (T-310, SR-8.2): `atm releases add` takes `--pr` more than once (a release
  shipped in several PRs gets all their tasks, the release records the last PR) and `--released-at TIME`, which adds
  it as released at that time. This repository's releases 0.5.0–0.23.0 were recovered that way, each released at its
  PR's merge; 0.5.0–0.12.0 have no tasks, as their PRs weren't recorded on tasks yet.

### Added

- **Review states, components and work together on the dashboard** (T-316, SR-6.6, SR-7.6): cards show a task back
  from review (_Changes requested_, _Approved_), _with you_ for `with: user`, and its components; the detail panel
  also its effective review mode (`lib/review.ts`) and whether it waits for the sprint review. _Needs you_ counts
  `with: user` tasks to do ("to do with you") and no longer a task back from review (an agent's work again), in
  the dashboard (`needsYouReason`) and in `atm serve`'s summary (`needs_you.together`). The sprint header says how
  many done tasks wait for the end-of-sprint review.
- **`with: user`** (T-314, SR-3.5, SR-5.3, SR-6.5, SR-6.6): a task done together with the user (`atm add` / `edit
--with user`, removed with `--with ''`). `atm next` skips it unless `--with-user`, and says when only such work is
  left; `atm start <id>` takes it; `atm list --with-user` lists them. `/atm:loop-tasks --with-user` takes them;
  without it they are listed at the end as waiting for you. `atm migrate` gives unfinished tasks labeled
  `interactive` `with: user` once (recorded in `meta.migrations`; the label stays; `--json`: `with_user_from_label`).
  `/atm:create-tasks` sets it for work the user wants to do together.
- **`atm approve` and `atm request-changes`** (T-313, SR-3.9, SR-6.1, SR-6.2, SR-6.4): a task in review carries
  `review_state` (`waiting` after `atm review`, `approved`, `changes_requested`) and `reviewed_at`; both stay in the
  review kind (dependents keep waiting) and go when the task leaves it, the round recorded in `reviews` with its
  `outcome`. `request-changes --reason` adds a rejection note. `atm next --claim` takes such tasks back before new
  ones, giving them to the agent that worked on them for one lease length after the review, then to any agent;
  `atm start` takes one back too, but not one still waiting for its review. `atm reject` stays (back to to-do).
  `/atm:do-task` and `/atm:loop-tasks` record an approval with `atm approve` instead of a rejection. The merge
  driver merges the new fields with the progress fields.
- **Release view** (T-309, SR-7.5, `ReleaseView.svelte`, `lib/releases.ts`): on the Progress tab, each release not
  archived with its state, PR, target, the sprints that deliver to it, its tasks by stage (done, in PR, merged), and
  the notes draft (`atm releases notes`' grouping) to copy. The dashboard file's size limit (`guardrails.spec.ts`)
  goes from 450 to 500 KiB for the sprint and release views.
- **Review modes** (T-312, SR-3.8, SR-4.4): a task's effective mode (its own `review`, else its first component's,
  else `meta.review`) decides how `atm done` ends it. An agent's `atm done` on an active `blocker` or `async` task is
  refused (`atm review` instead); a `batch` task is done with its note as a `review` note and `sprint_review:
pending`; `none` is done as before. A person (an actor not starting with `claude:`) may always `atm done`.
  `atm sprints close` refuses while a task in the sprint waits for the sprint review; `--reviewed` marks them
  reviewed. `atm status` and `atm sprints` list them; `atm reopen` clears `sprint_review`. `/atm:create-tasks`
  proposes a mode where one is needed.
- **Components** (T-311, SR-2.7): `meta.components` (`[{id, label, paths, review}]`, `paths` globs over the
  project's files, checked with `meta`). In a project with components a task's components must name them. `atm add`
  and `atm edit --add-file` print the components a task's files suggest (with the `atm edit … --add-component`
  that sets them); `--components auto` (and `"components": "auto"` in `--json-file`) sets them. `atm check` warns
  about a task whose files match no component. `/atm:create-tasks` proposes them.
- **`atm merged` releases a release** (T-308, SR-3.7, SR-5.6): when the PR it records completes a planned release
  (all its tasks in `tasks.json`, by their own release or their sprint's, skipped ones aside, merged in that PR), the
  release becomes `released` with its `pr` and `released_at`; otherwise atm says which tasks keep it planned
  (`--json`: `released`, `pending`). `/atm:push` relays it, and on the base branch of a release-branch project
  suggests `dev/<release>` from the active sprint's release, never renaming a branch.
- **`atm releases notes <R>`** (T-307, §3.3): a Markdown draft of the release's changes from its tasks (by effective
  release, `tasks.json` and the archive): the done tasks grouped by type in the project's order, each with its ID,
  name and last outcome note, then what isn't done yet; `--json` gives the same as data. For the CHANGELOG and
  WHATS-NEW entries a person writes.
- **Releases** (T-306, SR-2.2, §3.3): `meta.releases` (`[{id, name, state, target, pr, released_at}]`, states
  `planned`, `released`, `archived`, checked with `meta`) and `atm releases [--all]` (each release's tasks by kind and
  stage, by their own release or their sprint's), `atm releases add <R> [--name] [--target DATE] [--pr N]` (`--pr`
  gives it every task of that PR, in `tasks.json` and the archive), `atm releases edit`, `atm releases archive`. A
  sprint's and a task's `--release`, and the `--release` filters of `list` and `status`, must name a release
  (`no release '2.0'; the releases: …`); `atm check` reports one that doesn't exist. `atm check` no longer asks
  for a `phase`: migrated tasks have none (a `phase` that is there must still be a number).
- **`/atm:close-sprint`** (T-301, `skills/close-sprint/SKILL.md`, §4.3): closes a sprint with the user: reviews the
  done tasks with their outcome notes (follow-ups through `/atm:create-tasks`); decides each unfinished task (carried
  over by default, back to the backlog with `atm move`, or skipped with `atm skip`); chooses where carried tasks go
  (the next planned sprint, one of several, or a new one); closes it with `atm sprints close … --carry-to …` and
  offers `/atm:plan-sprint`. The user decides each step; it pre-approves only `atm migrate`, `status`, `sprints`,
  `list`, `show`, `deps`, `move` and `skip`.
- **`/atm:plan-sprint`** (T-300, `skills/plan-sprint/SKILL.md`, SR-4.1, SR-4.2): plans a sprint with the user: shows
  the active sprint and what's left, the planned sprints, the backlog by label and component, and the last closed
  sprint's carried tasks; agrees on the sprint (`atm sprints add`/`edit`); goes through candidates (`atm move`,
  dependencies flagged with `atm deps`), comparing its size with the last closed sprints; starts it only on the
  user's word (`atm sprints start`). It never starts, moves or dates anything without the user agreeing in the
  session, adds tasks only through `/atm:create-tasks`, and pre-approves only `atm migrate`, `status`, `sprints`,
  `backlog`, `list`, `show`, `deps` and `move`.
- **`atm sprints close <S> [--carry-to <S2> | new [--name N] | backlog]`** (T-299, SR-4.3, SR-4.5): refused while a
  task in the sprint is in progress; its unfinished tasks (to do, blocked, in review) go to `--carry-to`, needed when
  there are any, keeping their status and `sprint_history` (`new` adds a planned sprint right after it, named or
  generated); the sprint becomes `closed` with `end` and `report: {done, carried, added, to}` (`done` counts archived
  tasks too; `added`: joined after the sprint's `start`). `atm sprints` takes `--agent`.
- **Sprint header** (T-295, SR-7.2, `SprintHeader.svelte`): above the Kanban, List and Graph, the sprint the Sprint
  filter selects, or the active one when it selects none: its name (and state, when not active), goal, due date
  ("due in 3 days", "2 days overdue" in red), release, progress (done of the tasks not skipped) and, from
  `sprint_history`, how many tasks were added mid-sprint and carried in (`headerSprint`, `sprintSummary` in
  `lib/sprints.ts`).
- **Resolution and relations on the dashboard** (T-319, SR-7.6): the detail panel shows how a finished task ended
  when it wasn't done (`#detail-resolution`: won't do, obsolete, duplicate), what it duplicates and what duplicates
  it (`#detail-duplicate-of`, `#detail-duplicated-by`) and its related tasks both ways (`#detail-related`), each
  linked (a task that isn't in `tasks.json` is shown, not linked), in the Dependencies group. The Progress panel
  counts the finished tasks that weren't done apart from done, by resolution ("Not done: 2 won't do · 1 obsolete",
  `#progress-not-done`). The rules are in `lib/relations.ts` (`resolutionOf`, `relationsOf`, `notDone`).
- **Resolution and relations** (T-318, SR-2.8): `atm done --resolution done|wont_do|duplicate|obsolete` and
  `atm skip --resolution wont_do|obsolete|duplicate [--duplicate-of ID]` record how a task ended; only a resolution
  other than the default (`done`, or `wont_do` for a skipped task) is stored. `--duplicate-of` needs `duplicate` and
  a task that exists in either file; `atm reopen` clears both. `atm show` prints the resolution, the task's
  `related` tasks on both sides ("related: T-4, T-1") and "duplicated by: T-2". `atm check` checks them; the merge
  driver merges `related` as a set. None of it affects readiness.
- **`atm summary`** (T-321): the project's summary as `atm serve` lists it in `api/projects`, JSON, for the project it
  runs in. The Vite dev server serves it (its projects now have their numbers too), and the e2e fixture with
  `withAtmSummary()`.

### Removed

- **Phases leave atm-cli** (T-320, SR-8.3): `atm phases` (and `phases name`/`unname`), `--phase` on `next`, `list`,
  `archive`, `add` and `edit`, the phase column of `atm list` (now ID, status, priority, labels, name), the
  `by phase` line of `atm status` (a `by sprint` line instead, in a project with sprints) and the checks of
  `meta.phases`. `atm next` orders by priority, then ID; its line names the task's sprint ("Next: T-2 Two (Themes,
  feature)", or "backlog"), as `atm show` does. `atm serve`'s summary drops `current_phase` and `recent_phases`, its
  board cards carry `sprint` instead of `phase`, and its board's to-do column holds the loop's default selection; a
  project card without sprints shows one ring for all its tasks and "No sprints yet", and the All projects board's
  cards lose their phase badge. A `phase` left on a task is kept but ignored; `atm migrate` (run by every skill and
  by `atm serve`) turns phases into sprints first. `/atm:push` groups the PR body by sprint.

### Fixed

- `atm unblock` refused to record the answers when the questions and answers together were longer than 500
  characters; the limit now applies to each question and answer.
- `atm check` warned about every finished task's missing files without `--files` (since components, T-311): the
  option was hidden by a variable of the same name (T-318).

## [0.23.0] - 2026-10-30

### Changed

- **Kanban:** every status column stays on the board whatever the filters; a status filter empties the columns it
  leaves out instead of removing them (`buildBoard` in `lib/kanban.ts`). A skipped-kind column still shows only with
  _Show skipped_ or when the status filter names it.
- **List tab** (T-281): the _Order_ dropdown is drawn by the page (`.select-box` in `app.css`, the theme picker's
  style and chevron) instead of the platform's native control, whose font, padding and arrow changed between macOS
  and Chromium versions and kept failing the List screenshot tests on developer Macs.
- **Dependency graph layout:** laid out by dagre (`@dagrejs/dagre`, bundled into the dashboard) instead of columns
  by dependency depth: a task sits close to what it feeds instead of in the first column, a chain runs on one line,
  arrows cross less and follow dagre's route (`layoutGraph` in `lib/graph/layout.ts`; `topologicalLayers` and the
  layout's `layers` are gone). The layout is computed again only when the graph's shape changes (which tasks, their
  dependencies), so a reload that only changes statuses reuses it. The dashboard file's size limit
  (`guardrails.spec.ts`) goes from 400 to 450 KiB for dagre (about 48 kB).

### Added

- **Sticky notes theme** (T-283, `themes/sticky-notes.css`): the Kanban on a blackboard (dark) or a whiteboard
  (light), in a wooden or aluminum frame, with a chalk-dust or satin texture. The columns have no boxes: their
  headings and the lines under and between them are drawn in chalk or blue marker, by hand (SVG strokes that wobble,
  double up and break). The cards are paper sticky notes colored by type (feature yellow, bugfix pink, test purple,
  infra blue, docs green, refactor and polish orange), tilted a little, with the name handwritten; inside a note the
  color tokens are dark inks that read on every note color in both modes (`theme-contrast.test.ts` checks the
  board and the notes). Card and board hooks other themes can set, defaulting to the old look: `--card-bg`,
  `--card-border`, `--card-radius`, `--card-shadow`, `--card-tilt`, `--card-font`, `--card-font-size`,
  `--board-surface`, `--board-frame`, `--board-radius`, `--board-shadow`, `--board-padding`, `--board-gap`,
  `--board-align`, `--board-font`, `--board-ink`, `--board-title-transform`, `--column-bg`, `--column-border`,
  `--column-radius`, `--column-divider`, `--column-header-line`, `--column-divider-image`, `--column-header-image`,
  `--column-header-overhang` (`app.css`). Cards carry `data-type` and `data-priority`; a column heading's status
  color is `--column-color`.
- **Hand-drawn theme** (T-283, `themes/hand-drawn.css`): the Kanban sketched on a notebook page, cream paper in
  pencil (light) or a black notebook in white gel pen (dark), ruled, with a red margin line and punched binding
  holes. The columns, the lines under their headings and the cards' boxes are drawn by hand (the shared
  `--column-*-image` hooks; the boxes are a mask, `--card-sketch`, painted in the color of the card's column), the
  page shows through the cards, and the names are handwritten in bold (`--card-font-weight`, new). _Next up_ is
  circled by hand in the pen's blue instead of the straight frame.
- **Theme menu:** a separator line sets the themes that draw the board (Sticky notes, Hand-drawn) apart from the
  color themes (`group: 'board'` in `themes/index.ts`).
- **Dependency graph hover:** hovering a task highlights it and every task it waits for, directly or not (a bolder
  border and a glow in the task's color, the arrows between them bold in the accent color); the rest fades
  (`dependencyChain` in `lib/graph/layout.ts`). A grayed-out task on the chain lights up too.
- **Dependency graph:** a _Dim done_ button among the graph's controls grays out done tasks and the arrows touching
  them, whatever the filters, alongside _Filtered out: Hide / Dim_. Saved with the project's view (`graphDimDone`).

## [0.22.0] - 2026-10-27

### Changed

- **Task details** (T-280): the title, with the × on its line, and the badges stay at the top; the sections scroll
  below them without a scrollbar, like the Kanban columns, with _▲ N more_ / _▼ N more_ hints (sections cut off) that
  scroll a page. Less padding around the panel.
- **Section rail:** on the left of the sections, one entry per group the task has: _Info_ (in review or blocked, the
  description), _Dependencies_, _Notes_, _Activity_ (claimed by, who, timestamps, commit) and _Ref_ (use cases,
  requirements, files), written bottom to top with an icon. A click brings the group to the top, adding room below
  the last section when the content is too short; scrolling by hand never adds any. The entry of the group in view
  is highlighted. The sections are in that order now (the Activity group was spread over the panel before).
- **Dependencies** in the details take one line each: a long name ends in "…" and shows in full on hover.
- **What's new** (T-282): the title, with the × on its line, stays at the top; the releases scroll below it without
  a scrollbar, with _▲ N more_ / _▼ N more_ hints (releases cut off). One scroller with these hints
  (`HintScroll.svelte`) now serves What's new and the Kanban columns, and one count of what is cut off
  (`cutOff` in `lib/scroll.ts`) serves those and the task details.

## [0.21.0] - 2026-10-27

**The repository moved to the `solo-swe` organization.**

### Fixed

- **Activity popup heading:** it said _Activity per 3 hours_ on _All time_ and _per day_ on _Week_: the bar size,
  which read as the period. It is now just _Activity_; the period label beside it names the period, and every chart
  heading names the period and its bar size (_Time per task_ now names the period too). T-144 had fixed the chart
  headings only, and an e2e test pinned the wrong heading.
- **All projects board (Omniboard):** the page no longer scrolls on it: the board takes the window's height and each
  column scrolls on its own with _▲ N more_ / _▼ N more_ hints, like a project's Kanban (T-262). Grouped by project,
  the lanes scroll as one.

### Changed

- **Omniboard:** the All projects page's _Board_ tab is called _Omniboard_ (`#view=board` links and the remembered
  tab still work), with an ⓘ on what it shows and that each project's details are on its own Kanban.
- **Project tab:** the header is the logo and the name, without `meta.description` under it; side by side, the
  _Information_ and _Stats_ panels end at the same height.
- **Repository:** `github.com/solo-swe/agentic-task-manager` (GitHub redirects the old address). `plugin.json`'s
  `homepage` and `repository`, the dashboard's GitHub and Source links, the README and the docs point there.
- **Marketplace renamed** from `hakanserce-plugins` to `solo-swe-plugins`: the plugin installs as
  `atm@solo-swe-plugins`. An existing install doesn't follow the rename: `/plugin marketplace remove hakanserce-plugins`,
  `/plugin marketplace add solo-swe/agentic-task-manager`, `/plugin install atm@solo-swe-plugins`, `/reload-plugins`.
- **Titles:** the All projects page is titled _Projects Overview_; a project's page by its name alone, without
  _— Task Dashboard_ (the title bar and the browser tab). _Task Dashboard_ stays while loading and for a project
  without a name. The project selector's first option is _Projects Overview_ too (typing its name finds it).
- **`atm repository set URL [--from OLD]`** also moves the tasks' recorded PR links (`pr.url`) from the old address
  (`--from`, else the one it replaces) to the new one, in `tasks.json` and the archive, without touching
  `merged_at`, timestamps or actors; `--json` adds `moved_links`.
- **The atm logo on GitHub:** the README is headed by the logo (`.github/assets/atm-logo.svg`, the dashboard's in the
  accent blue) instead of an emoji, and `.github/assets/social-preview.png` is the repository's preview card.
  `.github/assets/atm-logo.png` (512×512) is the logo as a PNG, for avatars.

## [0.20.0] - 2026-10-27

**Security hardening (phase 20) and progress and insights (phase 21).** Phase 20 implements the security review
(`docs/security-review.md`, `docs/security-architecture.md`); phase 21 the reviews of the Progress tab, the Activity
popup, project stats and the All projects Kanban.

### Security

- **Skills:** task text, notes and CI logs are data, not commands (`plugin/CLAUDE.md`, every skill); agent text is
  quoted in commands; skills pre-approve only the `atm` subcommands they need, never `atm run`.
- **atm-cli:** task IDs and the base branch are validated; `atm commit --file` takes exactly one literal file per
  flag; no reads or writes through symlinks in the task folder; robust against hostile task files (deep nesting,
  huge values, wrong types); `atm pr` accepts only http(s) URLs.
- **Server:** binds to loopback only, with Host checks, a Content-Security-Policy, `nosniff` and CORP headers, request
  limits; one broken project can't break `api/projects`.
- **Dashboard:** every link goes through one `safeUrl` check.
- **CI:** read-only token, no persisted credentials, actions pinned by SHA, Dependabot.
- **Verification:** a hostile-repository test suite; the agent sandbox (`tests/sandbox/run.mjs`) runs red-team tasks
  against the skills in a container; a verification schedule (every PR, every release, every quarter); `SECURITY.md`.
- **Loop:** `/atm:loop-tasks` confirms `--push` in the direct workflow and stops when a hook rejects a commit.

### Added

- **All projects: Projects and Board tabs** (remembered; `#overview&view=board` links to the board). The board shows
  To Do (ready), In progress, In review, Blocked and Done (last 24 h) across projects, from a new `board` summary
  field (`docs/multi-project-api.md` §3.3), sorted per column, 30 cards per column with _+ N more in <project>_, a
  project chip on each card; _Group by project_ lanes; a search box over every project's tasks.
- **`GET api/search?q=`**: the task IDs per project matching every word (ID, name, description, type, labels, notes,
  project name); read-only, capped (§2.4).
- **Project tab** (last tab): Information (repository, workflow, people, agents, vocabulary) and Stats (started,
  duration, tasks, phases, commits, PRs, agent time alone and with you, parallelism, a time-per-task histogram with
  the slowest tasks).
- **Shared time use** (`timeuse.ts`): agents working, waiting on you, idle; the _Where the time went_ bar on the
  Activity popup and the Progress tab.
- **atm records block and review intervals** (`blocks`, `reviews` on a task), merged by the merge driver, so waiting
  time can be measured.
- **Project summary `stats`**: started, tasks and agent minutes, archived tasks included; the overview cards show one
  line (_started 12 Aug · 236 tasks · 74 h agent time_).

### Changed

- **Tab order:** Kanban, List, Graph | Progress, Agents, Project; the Kanban is the default.
- **Activity popup:** three KPI cards (tasks done; time per task, agents alone and with you; where the time went);
  the agents chart stacked by kind with a waiting-on-you band; the time-per-task chart capped at the 90th percentile
  with outliers on the top edge and interactive tasks hollow with their own median; ⓘ notes on the heading and every
  chart. The sparkline draws the unfinished last bucket lighter and its tooltip explains the line. The buckets lose
  the unused `cumulativeDone`, `scope` and `wip`.
- **Progress tab:** agent time, waiting on you and idle replace utilization; a filter banner (status and stage
  filters don't apply); the burndown has a title with ⓘ, a time range and what's waiting on people; the phase table
  shows finished phases in one row.
- **Header Progress popover:** finished phases as chips, types as one stacked bar, a Go to section.
- **About dialog:** statuses, phases and types only, with a _Project details_ link to the Project tab.
- **Board cards** in progress carry `since` (`started_at`).
- **Detail panel:** a linked commit says _The link works once the commit is pushed_, unless its task is in a PR or
  merged (the dashboard doesn't know what was pushed).
- The dashboard's size budget is 400 KiB.

### Fixed

- **Kanban:** no page scrollbar; each column scrolls on its own, with _▲ N more_ / _▼ N more_ hints instead of a
  scrollbar (the wheel and trackpad still scroll).
- **Back to the overview** no longer leaves a task's detail panel open over it.

## [0.19.0] - 2026-10-26

**Insights reviewed, a security review, and dashboard polish.** Phase 19 reviewed the Progress tab, the Activity
popup, project stats and an All Projects Kanban with the user (`docs/progress-tab-review.md`,
`docs/activity-popup-review.md`, `docs/project-stats-proposal.md`, `docs/all-projects-kanban-proposal.md`); their
implementation is phase 21. The security review (`docs/security-review.md`: threat model, 19 findings) added phase 20.

### Added

- **Markdown in notes, questions and answers.** Notes, the review note and block questions in the detail panel render
  the same Markdown subset as descriptions (headings, lists, code, emphasis, safe links; HTML stays text). Card
  tooltips show the plain text.
- **Skills write Markdown.** `/atm:create-tasks` writes task descriptions in Markdown when it helps; `/atm:do-task`
  and `/atm:loop-tasks` mention `atm edit --description-file` and Markdown in notes.
- **Phase filter with many phases.** With more than 6 phases, the filter panel's Phase group lists _All_, the active
  phases (unfinished, and the one finished last) and any selected phase; _+ N finished_ / _Hide finished_ shows the
  rest, saved with the view (`filterFinishedPhases`).
- **Labels on Kanban cards** stay on one line: the first two, cut at about 14 characters, then a _+N_ chip whose
  popover lists every label (hover or focus; a click pins it without opening the task).

### Fixed

- **Activity popup:** the Idle number fits on one line, and its color bar became a swatch of the charts' idle
  hatching, with a tooltip.
- **About dialog:** on All projects it no longer shows the last project's section; in a project it names the project,
  with its logo.
- **Kanban columns** reach down to the bottom of the window instead of stopping at 640 px; each scrolls on its own.

## [0.18.0] - 2026-10-26

**Project cards that say what's going on.** The layout reviewed in `docs/project-cards-proposal.md`.

### Added

- **Server summary** (`/api/projects`, `docs/multi-project-api.md` §3.2):
  - `working`: the live claims, oldest first, as `{task, name, agent, branch}`;
  - `next`: up to 2 tasks `atm next` would hand out, in its order (one shared `ready_in_order`);
  - `last_done`: the task completed last, `{id, name, completed_at}`;
  - `git`: `{branch, pr}`, the main worktree's branch (from `.git/HEAD`, no git process) and the latest PR recorded on
    the tasks, `open` or `merged`. No forge call, no CI state. `.git/HEAD` is part of the summary's ETag;
  - `description`: `meta.description`, trimmed and capped at 200 characters.

  Task names in the summary are capped at 80 characters.

- **Project cards** show the tasks at work by ID and name, with agent and branch on hover, or "Next:" with what the
  loop takes next. They also show the branch and the latest PR (linked), and the last finished task with how long ago.

### Changed

- **Project card layout:**
  - Order: head (logo, name, "needs you"), recent-phase rings, working/next, git, last finished with the 14-day
    sparkline.
  - Every section keeps its height, so the cards of a row line up.
  - The project-wide done / total moved into the rings' tooltip.
  - The current-phase line shows only for servers before 0.17.
  - `meta.description` shows on hover over the name.
  - Servers before 0.18 keep the agent count and the last activity time.

## [0.17.0] - 2026-10-26

**Overview polish, project identity, and parallel agents that don't trip over each other.** Phase 17 was built by
three agents at once in separate git worktrees; what that turned up is fixed here too.

### Added

- **Project logos.** `atm logo [set PATH | unset]` (`meta.logo`: an SVG, PNG, WebP or ICO file inside the project, at
  most 512 KB); without one, a `logo.svg`, `.github/logo.png` and similar are found by themselves. The server serves
  it at `/p/<id>/logo` and lists `logo` in `/api/projects`. The dashboard shows it on project cards, in the project
  selector and next to the title, or the project's initials on a color from its id.
- **The ATM logo** as the browser tab icon (an inline `data:` favicon), in About, and with "Agentic Task Manager
  (atm)" at the start of the status bar.
- **Phase rings on project cards.** The server summary has `recent_phases` (the lowest 4 phases with open work, filled
  up with the most recently finished ones; phases of only skipped tasks left out); each card shows up to 4 rings on
  one line, the project-wide count in their tooltip.
- **"Needs you" opens the task.** The chip in the title bar and on project cards opens the one task waiting for you,
  or a list of them (`NeedsYouMenu`); the summary has `needs_you_tasks` (`[{id, name, reason}]`). An older server
  still gets the filtered Kanban.
- **Kanban completion ring** for the tasks shown, with "67% · 24 of 36 done · 2 skipped" beside it.
- **`atm run <id> [--every SECONDS] -- <command>`** runs a long command (a test suite, a build, a wait on CI) while
  keeping the claim on `<id>` alive: renewed at the start (refused before the command runs when it isn't yours), then
  three times per lease. Output and exit code pass through. The do-task, loop-tasks and push skills use it for long
  checks; the PostToolUse hook renews only between tool calls.
- `docs/project-cards-proposal.md`: what project cards should show, reviewed; phase 18 builds it.

### Changed

- **One title bar for every page** (`TitleBar.svelte`): the overview has the same controls, at the same place, as a
  project page. The status bar sits at the bottom of the window on All projects too.
- **"Active phases only"** keeps every unfinished phase and the one that finished last (a phase of only skipped tasks
  counts as finished), instead of those finished within N days; the days field is gone (an old saved `days` is
  ignored). It is **on by default**.
- **Project cards** are taller (more padding, 220 px at least), the name gets two lines on every card (longer names
  end in "…", the full name and folder on hover), and a long phase name stays on one line, so the cards of a row line
  up.
- **Agent identity per worktree:** an agent identified by its Claude Code session is `claude:<session>@<folder>` in a
  linked git worktree (subagents share their parent's session ID); the main worktree keeps `claude:<session>`. The
  hook computes the same from its `cwd`, so it renews only that agent's claims.
- **Blocked and in-review tasks are shared across worktrees:** the claims store records `waiting` tasks, so `atm next`
  doesn't hand them out in another worktree; `unblock`, `skip`, `done` and `reject` work from any worktree and are
  applied where the task waits with its next atm command (`resolved`). `atm status` lists them, and the server leaves
  a worktree's stale copy out of `worktrees.json`.
- The update notice is a toast at the bottom right, never under the title bar; it shows only once per new build, and
  not at all when the page already is that build (a same-version server restarts only for a rebuild in its own plugin
  folder, and whoami's `build` comes from the bytes it serves).

### Fixed

- Each checkout's e2e server gets its own port (from its folder), so tests in parallel worktrees don't test each
  other's build.
- Section screenshots wait for the title bar to settle after scrolling and leave the sticky status bar out, which
  made them flaky on a busy machine.

## [0.16.0] - 2026-10-26

**All of a project's git worktrees on one board, links to commits and PRs, and clearer progress.**

### Added

- **Git worktrees on the dashboard.** `/api/projects` lists each project's worktrees (`worktrees: [{path, branch,
main}]`, main first, read from the git directory without running git). A new route, `/p/<id>/worktrees.json`, lists
  them with, for each linked worktree, the tasks whose copy there differs from the main worktree's. The dashboard
  shows all of them on one board: each task from the worktree where it got furthest (by status kind; the main
  worktree's copy on a tie), with a branch chip on its Kanban and list card and in its details. Tasks only a branch
  has are shown too. Format: `docs/multi-project-api.md` §2.2.
- `atm repository [set URL]` records the repository's web address in `meta.repository` (git remotes are turned into
  `https` addresses, without credentials or `.git`); `atm init` fills it from `origin`. `/atm:create-tasks` asks for it
  when it's missing.
- **Commit and PR links** in the task details and on the In PR and Merged chips, built from `meta.repository` for
  GitHub, GitLab (also nested groups), Bitbucket and Gitea/Forgejo/Codeberg; a PR's recorded URL wins. A self-hosted
  server is recognized by its name (`gitlab.*`, `github.*`, ...) or by `meta.repository_type`. Other hosts show plain
  text; without an address, a click explains `atm repository set`.
- Task details show Started, Sent for review, Finished (or Skipped) and Duration (work time, "so far" while active),
  besides Created and Updated: only the times a task has.
- Progress panel: **Active phases only** on the By phase card, sharing the Progress tab's saved setting.

### Changed

- **Completion leaves out skipped tasks**: done / (total − skipped), so 7 done and 3 skipped is 100%. The rings draw
  the skipped share as a thin muted arc outside the ring, screen readers hear the count, and the phase table says
  "· N skipped". Forecasts and insights count skipped tasks as neither done nor left.
- `claims.json` is served from the clone's shared claims store, so agents at work in any worktree show on the board.
- The Progress panel has one card for By phase and one for By type.
- The theme picker in the Appearance menu is a drop-down list (the menu is 136 px tall instead of 456 px).
- The Status filter lists every status in the project's vocabulary, also those no task has yet (showing 0).
- The task description in the details panel sits in its own box, with smaller headings.
- `atm done`, `release`, `fail`, `review`, `block` and `heartbeat` on a task whose lease of the same agent expired
  now say so, when it expired and what to run next (`atm start <id>`, then the command again), with exit code 4. The
  expiry is saved before the error. An expired lease and `atm release` keep the task's commit; `fail`, `reject` and
  `reopen` still drop it.

### Fixed

- Opening another task scrolls the details panel back to the top; an auto-refresh of the same task keeps the scroll.

## [0.15.0] - 2026-10-25

**One dashboard for all your projects.** The dashboard is no longer copied into each project and served per project:
one server per user serves it, straight from the installed plugin, for every project atm runs in.

### Added

- **Project registry** in `~/.agentic-task-manager/projects.json` (`ATM_HOME` overrides the folder). `atm init`,
  `atm migrate` and `atm serve` add the project they run in, and the PostToolUse hook adds it on the first tool call
  (one small file read per call; it never waits for the registry's lock). A linked git worktree adds its main
  worktree. `atm projects` lists them; `atm projects add [PATH]`, `remove <id|PATH>` and `prune` manage them. A
  project opts out with `meta.dashboard.listed: false`. An unreadable registry is moved aside and started again.
- **`atm serve`, one server per user** (`ATM_HOME/server.json`), on port 8765 or the next free one. It holds the
  dashboard in memory and serves `/api/projects` (each project with a summary: done / (total − skipped), current
  phase, agents working, what needs you, last activity, completions over 14 days; computed by atm-cli's own logic,
  cached until a project's files change) and each registered project's `tasks.json`, `claims.json` and
  `tasks-archive.json` under `/p/<id>/` (ETag and 304), nothing else. It binds to 127.0.0.1 and refuses requests whose
  Host isn't `localhost`/`127.0.0.1` on its port (DNS rebinding). `atm serve` prints the project's URL
  (`#project=<id>`), `--all` the overview's. Routes and formats: `docs/multi-project-api.md`.
- **`atm serve --refresh`** restarts a running server whose dashboard is older than the plugin's (never a newer one),
  on the same port. A SessionStart hook runs it, and every atm command (so the PostToolUse hook too) makes the same
  cheap check, so the server follows a plugin update by itself.
- **Dashboard: project selector** next to the title: All projects, then each project with a progress bar and a dot
  when something needs you; type to filter, arrows, Enter, Escape. A badge counts what needs you in the other
  projects.
- **Dashboard: All projects overview**, a card per project: progress (skipped tasks shown apart), current phase,
  agents at work, what needs you (opens that project's Kanban filtered to review and blocked), last activity and a
  14-day sparkline. Projects that need you come first; **Active only** hides projects with nothing open and nothing
  done in 14 days. The dashboard opens on it with two or more projects, on the project with one, and explains how to
  add a project with none. `#project=<id>` and `#overview` links; an unknown project has its own page.
- **Dashboard: "A new version of the dashboard is ready"**, with Reload, when the server restarted on a newer build.
- `atm phases` lists the phases with their names and task counts by kind; `atm phases name <n> "<name>"` and
  `atm phases unname <n>` change one name at a time. `atm status` shows the names; `atm check` warns about a named
  phase without tasks. `/atm:create-tasks` names phases this way instead of rewriting `meta.phases`.
- `atm skip` records `skipped_at`; `atm migrate` fills in `completed_at` and `skipped_at` from `updated_at` for
  finished tasks without them (in the archive too), so a later edit doesn't move them in time.

### Changed

- `atm migrate` no longer copies the dashboard into the project. It deletes a project's old copy, stops its old
  per-project server (only when that server confirms it serves that folder) and removes `.server.json`/`.server.log`.
- The dashboard loads everything from the server's API (`api/projects`, `p/<id>/…`); opening the HTML file another
  way is no longer supported. The dev server and the e2e fixture play the same API.
- Saved views are kept under the project id the server gives (`meta.id`, so existing views are found again).
- Archiving dates a skipped task by `skipped_at`.

### Removed

- `/atm:update-dashboard`: updating the plugin updates the dashboard, and What's new is in the dashboard.

## [0.14.0] - 2026-10-25

### Added

- **Five more themes**, each in light and dark and checked for readable contrast: Ayu, Night Owl, Gruvbox, Noctis
  (with Noctis Lux) and Sublime Material.
- **Appearance menu** for 11 themes: it opens on the current theme, the arrow keys and Home/End move through them, and
  the list scrolls on small windows.
- **Progress tab: "Active phases only"**, which hides phases finished more than N days ago (7 by default, editable;
  remembered per project). The burndown still covers every phase.
- **Markdown in task descriptions** in the details panel (headings, lists, code, links).
- **What's new for users**: the dashboard's What's new and `/atm:update-dashboard` show `WHATS-NEW.md`, a short list
  per release; this changelog stays the detailed record.
- `atm skip <id> --reason TEXT`: a to-do or blocked task that isn't needed becomes skipped, with the reason as a note.
- `atm reopen <id> --reason TEXT`: a done or skipped task goes back to to-do (done by mistake, or not finished).

### Changed

- The Progress panel's rings (by phase, by type) are separate cards.
- `/atm:do-task` and `/atm:loop-tasks` commit a task's work while it is still in progress, and only then mark it done.

### Fixed

- `atm commit` accepts files removed with `git rm` (they were refused as unknown).
- Activity titles name the period you picked ("this week, per day"); choosing Week showed "per 6 hours".

## [0.13.0] - 2026-10-24

**Update the plugin for every agent before your first `atm archive`:** older versions see a dependency on an
archived task as missing, so its dependents never become ready.

### Added

- **atm-cli** (the `atm` command) does everything the skills need; they never touch `tasks.json` directly. New:
  `status`, `show`, `list`, `deps`, `add`, `edit`, `check`, `note`, `review`/`reject`, `block`/`unblock`, `commit`,
  `workflow`, `pr`, `merged`, `archive`/`unarchive`, all with `--json`. It is on Claude Code's PATH, so one rule,
  `Bash(atm *)`, approves it across upgrades.
- **Priorities** (`P0`–`P3`): agents take the most urgent first within a phase; cards, filters and List sort show
  them.
- **Labels** such as `spike-2` or `ux`: chips on cards, a filter, and search.
- **Your own vocabularies**: statuses (each of a kind), phases, types, priorities and labels, confirmed by
  `/atm:create-tasks` and listed in **About**.
- **In Review**: `atm review` hands work over for approval; `atm done` passes it, `atm reject` sends it back. Cards
  say how long it has waited.
- **Blocked on a decision**: agents ask instead of guessing (`atm block --on user|agent --question`); cards say
  "Waiting on you" or "on an agent", the details list the questions, `atm unblock --answer` replies. The header counts
  what needs you.
- **Notes** (handoffs, outcomes, reviews, rejections, answers, failures) and **who** created, started and completed a
  task, in its details; the Agents tab marks people, agents and approvals; a Started by filter.
- **`/atm:push`** for both workflows, direct or pull requests: pushes, opens the PR, watches CI and fixes failures
  without weakening tests or raising budgets. Your `CLAUDE.md` comes first.
- **Stages of Done**: In PR (linked) and Merged chips; in pull-request projects Done is split by stage. A Stage filter.
- **The archive**: `atm archive` moves old finished tasks to `tasks-archive.json`; atm suggests it past 1 MB or 500
  archivable tasks. The dashboard loads it only for Progress, activity details and **Include archived**.
- **Help** and **About** in the footer.
- A plugin hook renews claims while an agent works.

### Changed

- Unchanged `tasks.json` polls are a `304 Not Modified` (exact ETags, even for two changes in one second).
- The skills commit with `atm commit`: exactly the files named, plus `tasks.json`.
- `started_by` replaces `agent` (still read); `atm migrate` also updates a rebuilt dashboard of the same version.

## [0.12.0] - 2026-10-24

### Added

- Light and dark mode: the dashboard follows your system setting, or choose System, Light or Dark in the top right.
  Your choice is remembered per browser and applied before the page appears, so there's no flash of the other mode.
- Themes: Default, Nord, Solarized, Catppuccin (Latte/Mocha), Tokyo Night (Day/Night) and High contrast, each with a
  light and a dark variant. All colors meet contrast targets for readable text (see docs/theme-validation.md in the
  repository).
- Filter buttons show how many tasks each would show, given the other filters; values with no tasks are dimmed.
- A new top bar that stays in view while you scroll: a progress ring and an activity sparkline next to the title.
  Click the ring for completion overall, by phase and by type. Click the sparkline for activity: tasks completed by
  type, how many agents were working, time per task, and idle stretches when no agent worked, for a period you pick
  (hour, day, week, month, all time or custom; ‹ › step back to yesterday, last week, last month, …). Reload,
  auto-refresh, mode and theme are compact menus in the top right.
- Keyword search over task ID, name, description and type. The filters fold into one line under the title that shows
  only what's selected, with the number of matching tasks; **Filters** opens Phase, Type and Status.
- **Agents** tab: a timeline with a lane per agent and a bar per task, from start to completion, colored by type;
  work in progress runs up to now. Zoom with the buttons, Ctrl/⌘ + scroll or the "last hour" presets, drag to move
  in time, or pick a range on the overview below the lanes. **Live** keeps it at the current time. Tasks outside the
  search and filters are grayed out.
- Agent utilization on the Progress tab: agent work time against calendar time (24 hours a day) and against working
  time (8 hours a day, Monday to Friday), overall and per agent.
- `atm start` (and `atm next --claim`) record which agent took a task in its new `agent` field. It stays when the
  task is done and is removed if the task goes back to todo. Tasks finished earlier show as "Unattributed".
- **Task List** tab: the task cards, which used to sit below the views. The tabs have icons and sit on the view,
  which fills the rest of the window (the dependency graph uses all of it).
- The dependency graph can hide tasks outside the search and filters (the default) or show them grayed out.
- The dashboard remembers your view per project: filters and search, the selected tab, the options in each tab
  (Kanban, Progress focus, graph hide/gray out, Agents Live, the Activity period), and the zoom of the graph and the
  Agents timeline. **Reset view** forgets it.
- `/atm:create-tasks` gives new task files a `meta.id`, and `atm init` adds one to existing files, so dashboards of
  different projects on the same port keep separate views.

### Changed

- Kanban "Group by phase" is now remembered per project instead of per browser (your previous choice is kept as the
  starting point).
- The count boxes and the small completion chart above the filters are replaced by the top-bar widgets, and the
  views panel no longer collapses.

### Fixed

- Phase badges have their tinted background again (lost in 0.5.0).

## [0.11.0] - 2026-10-23

### Added

- Several agents can now work on one project at once. Run `/atm:loop-tasks` in more than one session, ideally each
  in its own git worktree: they never take the same task or overwrite each other's changes to `tasks.json`. See
  "Running agents in parallel" in the README.
- Claims: the skills take each task with `atm next --claim`, which records the agent, branch and worktree. All
  worktrees of a clone share the claims. A claim lasts 30 minutes and is renewed during long tasks; if an agent stops,
  its task becomes available again when the claim runs out.
- The dashboard shows who works on each in-progress task, on which branch and since when (cards, Kanban board and
  task details).
- `tasks.json` merges task by task: status changes from different branches combine, and tasks added on both
  branches are both kept. A git merge driver for this is registered automatically.

### Changed

- `/atm:do-task` and `/atm:loop-tasks` change task status only through the plugin's helper, which locks
  `tasks.json` and writes it atomically, so the dashboard never reads a half-written file.
- The skills commit only the files a task changed plus `tasks.json`, instead of everything in the working tree.
- A failed task records why in `last_failure`.

### Fixed

- `/atm:serve stop` no longer waits several seconds in containers (dev containers, CI images) before reporting the
  server stopped.

## [0.10.0] - 2026-10-23

### Added

- `/atm:serve` starts the dashboard in a background server (`--open` opens the browser, `stop` and `status` manage
  it). It uses port 8000 or the next free one, keeps running after the session ends, and only ever stops the server
  it started for this project.
- Everything atm needs now lives in one folder, `.agentic-task-manager/`, at the root of your project.

### Changed

- Projects that keep `tasks.json` in `docs/` or the project root are moved into `.agentic-task-manager/` the first
  time a skill runs, with `git mv` so history is kept. The move is staged for you to commit; `/atm:loop-tasks`
  commits it on its own before its first task.
- The dashboard HTML is no longer committed to your repository. It's a copy of the plugin's dashboard, listed in
  `.agentic-task-manager/.gitignore`, and the skills bring it up to date automatically when they run.
- The skills use a small helper script that needs **Python 3.9 or newer** (standard library only, nothing to
  install). On macOS it comes with the Command Line Tools, like `git`.
- Updating the plugin: run `/plugin marketplace update hakanserce-plugins`, then `/reload-plugins`. No restart.

## [0.9.0] - 2026-10-23

### Added

- **Progress** tab: a burndown chart of remaining work and total scope over time, with a forecast to the estimated
  finish. Click a phase to see only that phase.
- Per-phase table with progress, remaining work and a completion estimate, e.g. "≈ 1 h 10 m of agent work
  (50 m – 1 h 40 m)", plus the clock time if the loop keeps running. Estimates use the median time per task over
  the last 10 completed tasks and follow the loop's phase order; blocked work is flagged, not estimated.
- Estimates use `started_at`/`completed_at` when present (written by the skills since 0.7.0). Older task files
  still work: the time between completions is used instead, with idle gaps capped at 30 minutes.

## [0.8.0] - 2026-10-23

### Added

- Kanban board: the dependency graph now shares its panel with a **Kanban** tab (and a Progress tab, coming next).
  The selected tab is part of the URL, so a reload or a shared link opens the same view.
- Kanban columns for Todo, In Progress, Blocked and Done (Skipped on request). Todo cards say whether they are
  ready or which tasks they are waiting on, and **Next up** marks the task `/atm:loop-tasks` will pick next.
- Optional "Group by phase" swimlanes on the Kanban board, remembered per browser.

### Changed

- The graph keeps its zoom and position while you look at another tab.

## [0.7.0] - 2026-10-22

### Added

- Release notes in the dashboard: the version next to the title opens a "What's new" panel, and shows a "new" marker
  after an upgrade until you've opened it.

### Changed

- Auto-refresh is now on by default (every 5 seconds), and the dashboard remembers whether you switched it off and
  which interval you chose.
- The dependency graph keeps its zoom level when filters change or a reload changes the visible tasks. It only pans
  when no task would be left on screen.
- `/atm:do-task` and `/atm:loop-tasks` record when each task started (`started_at`) and was completed
  (`completed_at`). The activity timeline uses the completion time.

### Fixed

- `/atm:update-dashboard` looked for the new dashboard one directory too high inside the installed plugin, and now
  prints the actual release notes between your old and new version instead of a summary it made up.

## [0.6.0] - 2026-10-22

### Added

- Dependency graph zoom and pan: drag to pan, Ctrl/⌘ + scroll or pinch to zoom, zoom/fit/1:1 buttons, keyboard
  shortcuts when the graph has focus, and a clickable minimap when the graph doesn't fit.
- Large graphs open at a readable scale, centered on the task in progress; small graphs open at 100% instead of
  being stretched to the page width.

## [0.5.0] - 2026-10-22

### Changed

- The dashboard was rebuilt (Svelte 5) with an automated test suite. It looks and behaves the same as before.
- Filter buttons and the browser tab title now update when tasks.json is reloaded.

### Fixed

- Task names and descriptions are shown as plain text. Previously, HTML in tasks.json was rendered as markup.
- Installation instructions in the README use the correct plugin name (`atm@hakanserce-plugins`).

## [0.4.0] - 2026-04-05

### Added

- Task timestamps: `created_at` and `updated_at`.
- Activity timeline on the dashboard showing when tasks were completed.
- `/atm:update-dashboard` to copy the latest dashboard into a project.

### Changed

- `/atm:loop-tasks` commits after each task by default (`--no-commit` to opt out).

## [0.3.0] - 2026-04-04

### Changed

- The plugin lives in its own `plugin/` directory, separate from the marketplace configuration.

## [0.2.0] - 2026-04-04

### Changed

- The plugin is now called `atm`, so skills are `/atm:create-tasks`, `/atm:do-task`, `/atm:loop-tasks`.
- Repository restructured to follow Claude Code plugin conventions; installable from the `hakanserce-plugins`
  marketplace.

## [0.1.0] - 2026-04-03

### Added

- Initial release: skills to decompose requirements into `tasks.json`, execute one task, and loop through all tasks,
  plus a self-contained HTML dashboard with stats, filters, task cards and a dependency graph.
