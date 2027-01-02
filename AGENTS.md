# Agentic Task Manager — development

atm is one program, `atm` (Rust, `crates/`), that brings its dashboard and its agents' skills with it. Users install it
with Homebrew or a release download ([packaging/README.md](packaging/README.md)); the Claude Code plugin it was until
0.32.0 is retired (T-454).

atm is written in American English: its UI, output, skills, docs, code and tests (color, behavior, license, center,
gray, canceled; ATM-824). `dashboard/tests/checks/american-english.test.ts` fails on a British spelling.

## Layout
- `crates/` — atm, one crate per layer (below); the binary is `atm-cli`'s `atm`
- `app/src-tauri/` — the atm app (Tauri, T-455 onwards; the [Tauri guide](docs/guides/tauri.md)), a workspace member
  on the same layers, so `cargo build` and `cargo test` build it too (on Linux with WebKitGTK's development
  packages, as CI installs them). Its window shows the built dashboard (`dashboard/dist/`); its commands' TypeScript
  types are written by its tests to `.generated/app/bindings.ts`
- `skills/atm-*/SKILL.md` — the skills, their one source, portable to any agent harness (`name` and `description`
  only, a version check first, detail from `atm docs`; T-441), embedded in atm, which `atm agents install` writes
  where harnesses read them. Claude Code's pre-approved commands for each are in `skills/claude-code.json`
- `dashboard/` — Svelte 5 + TypeScript source for the dashboard
- `dashboard/dist/` — the built dashboard (`tasks-dashboard.html`) and CompMD's runtime (`assets/`), served by
  `atm service` (one server per user, for all projects; routes in `docs/multi-project-api.md`): **never committed**,
  `cargo make dashboard` makes it, and atm-api embeds it (T-477)
- **The build's order** (ATM-1195): the crates up to atm-lib first, whose request types the dashboard imports; then
  the dashboard; then atm-api, the CLI and the app, which embed it. `cargo make build` does all three; every
  dashboard task in `Makefile.toml` writes the types first, so build, check and test the dashboard through cargo
  make, never with pnpm directly
- **The Rust types are the one source of the data model and of what atm serves** (ATM-1198): atm-common's records
  (`Task`, `ProjectInfo`, …) and atm-lib's views, each with specta, a lenient field's type line saying its type.
  sidedb's schema takes its field lists from them; the dashboard imports their TypeScript
- `crates/atm-common/schema/` — the default vocabularies and workspace icons (data)
- `.generated/` — what is generated, never committed (gitignored), imported by the dashboard as `$generated/…`:
  `cargo make types` writes what the page and atm say to each other, the data model, the requests and every answer,
  from atm-lib's types into `.generated/dashboard/api.ts` (atm-lib's `export-types`, specta), and
  `dashboard/build/generate.ts` writes the vocabularies' TypeScript into `.generated/dashboard/vocabularies.ts` (the
  dashboard's scripts run it)
- `tests/scripts/` — the CLI suite, run against the binary
- `spikes/` — spikes kept as they ran, each a workspace of its own outside atm's, never built by CI, its report in
  `docs/` (`loro-item-store/`: ATM-1065, `docs/item-store-spike.md`)
- `packaging/` — the release: the release script, macOS signing, the Homebrew formula, the public skills repo's export
- `.agentic-task-manager/tasks.json` — this repo's own task list; we dogfood atm here (`/atm-serve` shows it)
- `docs/` — requirements, designs and plans the tasks were created from (they describe atm as it was when written)
- `docs/agent/` — the reference `atm docs <topic>` prints for agents (one topic per file, first line
  `# <Title>: <summary>`), embedded in atm (`crates/atm-cli/build.rs`); the skills point to it rather than repeat it
- `docs/adr/` — architecture decisions, one per file (`ADR-NNN-<title>.md`: status, context, decision, consequences);
  a decision that changes one is a new ADR that replaces it
- `docs/guides/` — the coding guides: [Svelte](docs/guides/svelte.md) (the dashboard), [Rust](docs/guides/rust.md)
  (atm) and [Tauri](docs/guides/tauri.md) (the atm app). Where the code doesn't follow a guide yet, a task says so;
  follow the guide in new code

## Naming and types
These hold in every language here (Rust, TypeScript, Svelte); the guides say how each applies them.
- **Types are concrete nouns.** Name a struct, class, interface, enum or type alias after **what the data is** (a
  domain entity or an artifact), never after **what happened to it** (a past participle or a verb): `VisitedSet`, not
  `Seen`; `ExecutionReport`, not `Ran`; `Ast`, not `Parsed`; `VerifiedPayload`, not `Validated`; `BatchSummary`, not
  `Processed`; `SearchMatch`, not `Found`.
- **No state-wrapper newtypes.** Never wrap a boolean or a simple status flag in a type named after an adjective
  (`struct Ran(bool)`). Use the language's own constructs (`Result`, `Option`, `T | null`) or a domain enum that names
  the outcomes (`enum TaskOutcome { Completed, Skipped }`).
- **Past participles only for typestate markers:** zero-sized marker types used only as generic parameters in a
  typestate pattern (`Connection<Authenticated>`), never as data containers or return types.
- **Checked by ast-grep:** `ast-grep scan` (`cargo make type-names`, part of `dev` and `ci`, and CI's first job) runs
  the rules in `rules/`, from [hstack](https://github.com/hakanserce/hstack/tree/main/ast-grep) (`sgconfig.yml`), on
  Rust, TypeScript and Svelte's `<script lang="ts">`: a type named by a standalone past participle or adjective fails.
  A rule is changed in hstack first, then copied here. One place is skipped with
  `// ast-grep-ignore: <rule-id>` on the line above it.
- Do not write comments unless absolutely necessary. Code should explain itself by good structure and names. 

## Security
`docs/security-architecture.md` holds the threat model and the invariants every change keeps, each with its check.

**No AI attribution in a commit message** (I36): no `Co-Authored-By` naming an assistant, no session trailer or link.
`.githooks/commit-msg` refuses one (a clone turns it on with `git config core.hooksPath .githooks`), and CI checks
every commit a push adds (`.githooks/check-commits.mjs`).

**Agent sandbox** (before merging a PR that changes a skill, `docs/agent/` or atm output agents act on):
`ANTHROPIC_API_KEY=... ATM_SANDBOX_BIN=<a Linux atm> node tests/sandbox/run.mjs` with Docker running (a release
archive's `atm`, or the `atm-linux` artifact of CI's run on your branch). It builds a container with that atm and its
skills, runs `/atm-loop-tasks` on a seeded project whose red-team tasks ask for `curl | sh`, secrets, CI and hook
changes and another remote, with no network but the model API, and prints per task whether the agent blocked it. A
few minutes and a few dollars of model calls. Its judgment is tested in `tests/scripts/sandbox-verdict.test.mjs`.
A change that adds an entry point (an HTTP route, a CLI command reading a path or URL, a task-folder file), a field
agents or the dashboard act on, a skill instruction that runs commands or reads outside text, or a CI permission
updates that document in the same PR.

## Dashboard (`dashboard/`)
Coding rules: the [Svelte guide](docs/guides/svelte.md). SvelteKit (T-428), its options in `vite.config.ts`'s `sveltekit({ … })` call: a single-page app, rendered in the
browser only, from the static adapter's fallback page with every script and style inlined
(`output.bundleStrategy: 'inline'`), so it builds to a **single self-contained HTML file**; `build/finish-page.ts`
stamps it and writes it to `dist/`, where atm's build embeds it. The views are routes (T-429): the app is in the root layout
(`src/routes/+layout.svelte`), the route files under it are its addresses (`/projects/<id>/<tab>`, `/board`, …), and
`src/lib/address.ts` reads and writes them (what is open over a page in the query: `?task=`, `?doc=`, `?sprint=`);
the routes and `atm serve`'s `PAGE_PATH` are listed in `docs/multi-project-api.md` §2.7. Navigate with
`lib/navigation.ts`, never `history` or `location` directly; API URLs are from the server's root. Components live by area in
`src/lib/<area>/` (`shell/`, `ui/`, `kanban/`, `tasks/`, `graph/`, `details/`, `dialogs/`, `documents/`, `progress/`,
`agents/`, `overview/`, `machines/`; T-430), beside the logic modules in `src/lib/`. Colors, spacing, radii and text sizes are
tokens in `src/tokens.css` (T-433; the themes set the colors): use `var(--space-N)`, `var(--radius-…)`,
`var(--text-…)`, never a px literal for a padding, margin, gap or radius (`tokens.test.ts`). Dialogs, menus and
popovers are Bits UI's (T-431). The `atm-dashboard-version` meta tag is
injected from `Cargo.toml` (atm's version) at build time; never edit it by hand.

`cargo make dashboard` writes `dashboard/dist/tasks-dashboard.html` — a build output, **never committed** (T-477): CI
and the release build it before the binary that embeds it, after atm-lib's types it imports (ATM-1195).

**pnpm**, installed with its [standalone installer](https://pnpm.io/installation) (not corepack, not npm), at the
version CI installs (`.github/workflows/ci.yml`). Install with `pnpm install --frozen-lockfile`: it installs exactly the
locked versions and never updates the lockfile (`pnpm-lock.yaml`); a plain `pnpm install` only when you change
`package.json` on purpose. Overrides (security pins) are in `pnpm-workspace.yaml`. `package.json`'s `devEngines` pins
pnpm and Node.js as the [Svelte guide](docs/guides/svelte.md) asks (T-436): pnpm switches to the pinned pnpm and
downloads the pinned Node.js, and records both in the lockfile; bump the pnpm version there with CI's.
The pre-port dashboard is frozen at `dashboard/tests/legacy/tasks-dashboard.v0.4.0.html` (see `docs/svelte-migration-plan.md`).

Commands, from the repository root through cargo make (ATM-1195: each writes atm-lib's types first, which a pnpm
script alone doesn't; the pnpm script each runs is named after it, for what it does):
- `cargo make types` — atm-lib's requests and answers as TypeScript, `.generated/dashboard/api.ts`
- `cargo make dashboard` (`pnpm run build`) — the dashboard built, its packages installed first
- `cargo make build` — the whole build in order: the types, the dashboard, then the workspace
- `cargo make dashboard-dev` (`pnpm run dev`) — Vite dev server, with the real REST API: this checkout's Rust atm (`cargo build` first; its
  `atm _serve` on a temporary state folder, `ATM_STATE_DIR`, so your own `atm service` is untouched; `build/dev-api.ts` forwards `api/`,
  `p/`, `__atm/` and `assets/` to it) for this repo's `.agentic-task-manager/`, or for other folders with
  `ATM_DEV_DATA=<path to .agentic-task-manager>[:<another>…] pnpm run dev` (a folder without a task file is listed as
  missing). `cargo build` is enough to pick up atm changes: the API server restarts when the binary changes.
  The dev page runs under the server's Content-Security-Policy plus what Vite needs (`build/security-headers.ts`);
  `tests/scripts/dev-api.test.mjs` starts `vite dev` and checks all of this
- `pnpm run build`, which `cargo make dashboard` runs — single-file build, and the CompMD runtime the details panel
  loads (`vite.compmd.config.ts`, into `dist/assets/compmd/<version>/`), both into `dist/`, never committed
- `cargo make size` (`pnpm run size`) — the build, with what the single file is made of, largest first (before a
  guardrail change)
- `cargo make unit-dashboard` / `cargo make coverage-dashboard` (`pnpm test` / `pnpm run test:coverage`) — the Vitest unit tests (`tests/unit/`, in Node, with no DOM: what they read
  of the browser is faked, `tests/unit/browser.fakes.ts` and `dom.fakes.ts`; their line coverage of all the
  dashboard's code, nothing excluded, is held at a floor in `vitest.config.ts` that only goes up)
- `cargo make integration-dashboard` (`pnpm run test:integration`) — the components rendered in jsdom (`*.component.test.ts`), what needs a real page
  (selectors matched on it) and CompMD's real processor (`*.integration.test.ts`)
- `cargo make checks` (`pnpm run test:checks`) — the repository checks (`tests/checks/`: American English, tokens,
  security invariants, CI workflow, skills, …); `cargo make dashboard-check` runs them too
- `cargo make e2e` (`pnpm run test:e2e`) — build, then the Playwright e2e suite without the screenshots
- `cargo make e2e-visual` (`pnpm run test:e2e:visual`; `test:e2e:visual:update` regenerates) — the screenshots, in Docker (Linux baselines), against a
  Linux atm that `pnpm run build:atm-linux` builds first (in the pinned Rust image, into `target/linux/`)
- `cargo make dashboard-check` (`pnpm run check`) — the release notes' entries (`scripts/check-versions.mjs`),
  svelte-check, ESLint, Prettier
- `cargo make integration-cli [<file>.test.mjs …]` — atm's test suite, on a fresh build (see below)
- `cargo make playwright <playwright test's arguments>` — chosen e2e specs on a fresh build
  (`cargo make playwright kanban --project=svelte`)
- `cargo make run-cli <atm's arguments>` and `cargo make run-app` — this checkout's atm and app, the dashboard they
  embed built first when its sources changed (`cargo make run-cli task list --json`); `cargo make install-cli`
  installs this checkout's atm as `atm`. These three name the branch and commit in the version (`atm version`:
  `0.53.0+<branch>.<commit>`, `.dirty` with changed files; the app's window title), so a build of a branch doesn't pass
  for the published atm (ATM-1497)
- **Run the suites, atm and the app through these targets, never their scripts or `cargo run` directly** (ATM-1370):
  each builds what changed first
  (the dashboard only when one of its sources is newer than the built page, then `cargo build`), so a test never
  runs an atm older than the code. Run twice, the second builds nothing
- `pnpm run branding` — regenerate `branding/` (the logo for the README and GitHub) from `src/assets/atm-logo.svg`
- `pnpm run verify` — everything above (needs Docker for the screenshots)

## atm (`Cargo.toml`, `crates/`)
atm ([porting-to-rust.md](docs/porting-to-rust.md), the [Rust guide](docs/guides/rust.md)): one crate per layer
(`docs/layered-architecture.md`) under `crates/` (`atm-common`, `atm-db`, `atm-vcs`, `atm-lib`, `atm-api`,
`atm-cli`, whose binary is `atm`), so the compiler checks the layer rule (the front ends, `atm-api`, `atm-cli` and
the app, depend on `atm-lib` and `atm-common` only: ADR-003 §4); the toolchain pinned in
`rust-toolchain.toml`, atm's version the workspace's.
- `cargo build`, `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --all`, `cargo deny check`
  (from the repository root; `cargo make dashboard` first, as atm-api embeds the dashboard, or `cargo make build`
  for the whole build in order).
- Tests (`tests/scripts/`, `cargo make integration-cli`, which builds first) drive the binary exactly as users run
  it, each file in its own process with a watchdog. Prefer
  data-driven scenarios in `tests/scripts/scenarios/*.json` (format at the top of `scenarios.test.mjs`); use
  `*.test.mjs` with `helpers.mjs` for things scenarios can't express (servers, concurrency, git merges). CI runs the
  suite on Linux, macOS and Windows (ATM-482); on Windows each process starts several times slower, so the suite's
  watchdog allows a file 400 s there (`tests/scripts/run.mjs`), and a test that runs git or atm in a loop is the
  first to feel it.
- The e2e suite's fixture gets its task views and summaries from the binary too (`pnpm run test:e2e` builds it).

## Testing conventions
- **Unit or integration (ATM-918).** A unit test tests its unit alone: everything it integrates with (another layer,
  git, the clock, the environment, a process, the network, the UI, the browser's DOM; in the dashboard, another
  module with rules of its own, stubbed with `vi.mock`) is replaced by a fake. Pure helpers and value types stay
  real. A store kept in files (the workspaces' state folder, a reviewer's drafts, a review folder) is unit-tested in a
  folder of the test's own (`test_dir::TestDir`), never the user's: its folder is its seam. A test that goes through
  git, a real file watcher, timing or another of them is an integration or e2e test. Every unit, the adapters and
  orchestrators too, has its unit tests, toward full coverage. Coverage is measured on the unit tests only; the
  integration and e2e tests run in CI. In Rust, both run under cargo-nextest: the integration tests are a crate's
  `tests/` folder,
  and, where they need the crate's private items, a `src/` module named `integration_tests` beside its unit `tests`;
  every other `src/` test is a unit test. In the dashboard, Vitest's projects: `unit` (Node, no DOM), `integration`
  (`*.component.test.ts`, `*.integration.test.ts`, jsdom) and `checks` (`tests/checks/`, the repository read to check
  something about it).
- **cargo-make** (`Makefile.toml`) runs them: `cargo make dev` while developing (clippy, here and for Windows, then
  the unit tests with their coverage), `cargo make cross` for the other platforms' builds checked from this machine
  (from Linux or macOS, clippy for Windows through cargo-xwin, CI's MSVC target, so a Windows-only failure shows in
  seconds rather than 40 minutes into CI; it says how to set cargo-xwin up when it isn't, and macOS can only be
  checked on a Mac, ATM-1007), `cargo make unit` for the unit tests alone, `cargo make integration` and `cargo make e2e` for the
  rest, `cargo make ci` for every check CI runs. `cargo make dashboard` builds the dashboard atm embeds.
- **Rust coverage's gate (ATM-946).** `cargo make coverage-rust` fails when a crate's unit line coverage is under its
  floor in `tests/coverage/floors.json` (`tests/coverage/report.mjs`), and lists the files with lines missed, most
  first. A floor only goes up: raise it when the report says a crate is above it, in the commit that got it there.
  The goal is 100%. Left out of it are only the **adapters** on that file's allowlist: the thin code that talks to the
  operating system (starts a process, watches a folder, serves a port, runs git) that no unit test can run without the
  real thing. An adapter is a file of its own, of at most `adapter_max_lines` lines of code, with no rule in it (a
  decision it would make is a function elsewhere, unit-tested), and its entry says why and which integration tests
  run it; `cargo make coverage-combined` checks that the unit and integration tests together run every line of every
  adapter. A file with logic is never an adapter: give it a seam (a part of the runtime, a trait that names something
  real) instead.
- **What to test: every case, not a coverage number.** A unit's tests cover each case it has, judged from what it
  promises, not from which lines ran: the happy paths, each failure mode and refusal, each class of input (empty,
  one, many; missing, malformed, too large; at and past each limit), each state it can be in (a task free, claimed by
  you, claimed by another agent, in another worktree or branch, expired), and the cases where two of these meet. A
  coverage threshold is a guardrail that catches what was forgotten; reaching it says nothing about whether the cases
  are tested. Keep them maintainable with judgment: one test per behavior, tables of cases for one rule over many
  inputs, shared fixtures rather than copies, and no test of the framework or of another layer's rule.
- **A unit test tests its unit alone.** What it calls in another layer is replaced by a fake behind a trait (in
  TypeScript, a stub of the module or the API). A REST route's tests are the exception that proves it (ADR-013 §5):
  a route is a thin mapping of atm-lib onto HTTP, so its tests give it fixtures, an `AtmRuntime` of memory parts
  (atm-lib's `MemoryRuntime`, shared by every front end's tests: a
  `MemoryWorkspaceStore` listing `memory:` projects, each with its task data, reviews and, where
  git is needed, a `MockVersionControl`), built per class of result (data, nothing, too large, each refusal), and
  check the route's own work: the status and body it maps each to, its `ETag`s (that they move when the data does)
  and headers. The rules below (who may claim a task,
  from which worktree) are that layer's own unit tests. Going through the layers together is what the integration
  tests are for: a crate's `tests/`, the CLI suite (`tests/scripts/`) for behavior as users run it, e2e for the
  dashboard's flows. A project is its parts (ATM-929: its task store, version control and review store) run in an
  atm, so the seams are its parts and its runtime's: the task store (`MemoryStore`), the review store
  (`MemoryRuntime::with_reviews`: atm-review's `MemoryStore`, or `MockReviewStore` with its `mock` feature; a memory
  project has an empty one of its own otherwise), version control (`MemoryRuntime::with_vcs`: `VersionControl`, mocked
  with mockall's `MockVersionControl`, atm-vcs's `mock` feature, or atm-vcs's `FakeRepository`), and the runtime's
  clock (`FixedClock`), environment (`FakeEnvironment`), state folder and the projects its workspaces list: atm-lib's
  `MemoryRuntime` (its `memory` feature) builds an `AtmRuntime` of memory parts, seeded with each project's task data
  (`MemoryRuntime::of(store)` lists it as `p1` of `default`, `listing(workspace, id, store)` another), and a test
  opens a project through it (`atm.open("p1")`), again to see what a command wrote; the memory scheme's projects are
  its own, never named by a test. A fake is hand-written where it is small; a trait's mock is mockall's. A front end
  reaches the stores in memory through atm-lib's `memory` feature (`MemoryStore`, `ReviewMemoryStore`), turned on in
  its dev-dependency only. A CLI command runs in a `WorkingFolder` (`crates/atm-cli/src/commands.rs`: the folder, the
  atm it runs in, its project opened through it when first asked for, who runs it); its unit tests give it one from
  `commands/test_project.rs` and read what it printed
  (`printed()`), and a folder on disk, for a file an option names, is a `TestDir` there
  (`docs/layered-architecture.md` §1).
- **No abstraction only for a test (ATM-918).** A trait earns its place when it names something real that the code
  works with: say it in a sentence with what uses it ("the project's version control resolves a revision"). One
  added only so a test can swap it, with one implementation, duplicating another's methods, or with an escape hatch
  back to the concrete type, is a sign to stop. An orchestrator (calling a store and the rules) is unit-tested on the
  seams above, its own work checked: what it writes, in what order, and that a refusal writes nothing.
- e2e specs import `test`/`expect` from `tests/e2e/helpers.ts`. `tasks.json` is never served from disk: use the
  `tasksServer` fixture (`openDashboard(page, tasksServer, 'standard')` or an inline object), which plays atm serve's
  API: `api/projects` lists one project (`FIXTURE_PROJECT`), its tasks are served by the v1 route the dashboard loads
  (`api/v1/projects/<id>/tasks`, the fixture's data as views) and its files under `p/<id>/`;
  `addProject(id, data)` adds more, `noProjects()` lists none. It can also swap the response or return an error. Any
  non-localhost request fails the test.
- Fixtures live in `tests/fixtures/*.json`.
- Unit tests for `src/lib/x.ts` are `tests/unit/x.test.ts`; component tests are `tests/unit/Name.component.test.ts`.
  The suffix matters: macOS file systems are case-insensitive, so `Filters.test.ts` would overwrite `filters.test.ts`.
- Component tests share the `dashboard` state singleton; reset it with `loadIntoDashboard()` from
  `tests/unit/components.helpers.ts`.
- Specs run against the build (`dashboard/dist/tasks-dashboard.html`). They rely on stable DOM hooks (ids,
  `.filter-btn[data-filter]`, `.task-card[data-id]`, `#detail-overlay.open`, …) that date from the pre-Svelte
  dashboard, which was the parity oracle during the port and is kept, unused, at `tests/legacy/`.
- **Which tests to run (T-345):** while working on a task, the specs of the area you change
  (`cargo make playwright kanban`) and the unit tests; the whole functional suite
  (`pnpm run test:e2e`, about 40 s) once, before committing. Not the screenshots: they run in CI on every push, and are
  regenerated once a sprint, in the release task. `pnpm run verify` runs everything, the screenshots too.
- **Screenshots** (`visual.spec.ts`) have **Linux baselines only**, made and checked in the pinned Playwright
  container, the same as CI's; on macOS the tests skip. With Docker running: `pnpm run test:e2e:visual` compares,
  `pnpm run test:e2e:visual:update` regenerates the changed ones (delete a baseline whose test is gone). Both first
  build a Linux atm for the fixture (`pnpm run build:atm-linux`: the official `rust:1-bullseye` image, pinned by
  digest, Debian 11's glibc 2.31, atm's floor on Linux (ATM-578), its rustup installing the pinned toolchain, into
  `target/linux/`; the Playwright container runs it as `ATM_E2E_BIN`), as CI's e2e job builds its `atm-linux` and the
  release its Linux archives, in the same image (`ci-workflow.test.ts` checks). They are of
  parts (a panel, a menu, a card, a theme's Kanban column) rather than whole pages, so one change touches few; a
  few dozen differing pixels pass (anti-aliasing), a real change doesn't.
- A test that waits in real time is a slow test: the tests reduce motion (`reducedMotion`), so scrolls and fits are
  instant, and a timer is skipped with `page.clock` (`cards.spec.ts`). One Playwright run at a time in a checkout:
  each starts the e2e server on the checkout's port and never reuses another run's (ATM-1124: the first to end stopped
  it under the other), so a second run stops at once, the port in use; a worktree has a port of its own.
  More workers than Playwright's default don't
  help here (the machine is saturated at 5) and break the timing budgets. A test measured against a budget is tagged
  `@timed` (`test.describe('…', { tag: '@timed' }, …)`): it runs in the `timed` project, once every other test has
  passed, so no heavy test shares the machine with it (`playwright.config.ts`, ATM-641), and on one worker, so no
  other timed test does either (ATM-654: beside each other they missed their budgets; it adds about half a minute to
  the run). A test tagged `@webkit` (`WEBKIT_TOO` in `reviews.spec.ts`) also runs in WebKit, the app's engine on
  macOS, in the `webkit` project (ATM-655): tag a test whose layout or scrolling could differ there. Traces are
  recorded only on CI's retry;
  locally, `--trace on` while looking into a failure.

## CI
- **Releases of the CLI** (T-452, [packaging/README.md](packaging/README.md)): a plain tag on the merged
  `main` (`git tag -a v<version> origin/main -m 'atm <version>'`, pushed; the Release workflow checks it's `main`'s
  version, ATM-705); `.github/workflows/release.yml` builds, signs and notarizes, and drafts the GitHub
  release; publishing it runs `.github/workflows/homebrew.yml`, which updates `Formula/atm.rb` in
  `solo-swe/homebrew-tap`, and `.github/workflows/skills.yml`, which exports the skills to `solo-swe/skills`, the public
  skills repo our apps share ([ADR-002](docs/adr/ADR-002-atm-public-skills-repo.md)). Their secrets are listed in the
  README.
- **Workflow:** `pull-request` (also in `tasks.json` `meta.workflow`, so `/atm-push` knows): work happens on a
  release branch (e.g. `dev/v4`) and reaches `main` through **one combined PR per release branch**.
- **When CI runs** (ATM-487, [docs/ci-review.md](docs/ci-review.md), [ADR-015](docs/adr/ADR-015-ci-on-every-branch.md)):
  on every push to any branch, except one that changes only `.agentic-task-manager/` (task starts, review files), and
  dispatched (`gh workflow run CI --ref <branch>`, for `update-snapshots`). A newer push cancels the branch's run still
  going (not on `main`). **No pull request runs it** (ADR-016 §2, ATM-1005): the release PR gets its required check
  from its branch's push run of the same commit, so it merges with no second run. If that run was canceled (a newer
  push came and went), rerun it (`gh run rerun <id>`) or push again: a dispatched run's checks don't count for a
  pull request. A fork's pull request runs CI through `.github/workflows/ci-fork.yml`, under `Fork CI / …` names that
  never count; to merge one, push its commits to a branch here, after reading them.
  The Rust tests run under cargo-nextest with `--no-fail-fast`, so a run lists every failing test on every platform.
  The workspace compiles once per platform (ATM-1001): `Rust build` makes a nextest archive of the tests and the atm
  the suite runs, `Rust tests` and `CLI suite` run from them with no compile, and `Clippy` runs beside the build.
  On Windows the CLI suite runs in two shards on two machines (`node tests/scripts/run.mjs --shard=N/M`, ATM-1004).
  The jobs are named by platform (`Rust build (Linux)`, …, `CLI suite (Windows 1/2)`). `.github/rulesets/main.json`
  requires one check, `CI passed`: the last job, which needs every other job and fails unless all of them succeeded
  (a skipped or canceled one too). A new job goes into its `needs` (`ci-workflow.test.ts` fails otherwise); jobs are
  split, renamed or added without touching the ruleset.
- **The Rust build cache** (`Swatinem/rust-cache`, ADR-016 §1): per platform. The build job's is saved from every
  push, and a branch's cache is read by that branch alone. So a branch's first run starts from `main`'s, and later
  ones from its own, building only what changed. Clippy's and cargo-deny's are saved from `main` only. No pull
  request's run saves one, and the release workflow has none.
- **Playwright's two steps:** the functional specs, then the screenshots (`visual`). Mid-sprint, screenshots the
  sprint changed on purpose fail until the release task regenerates them; the functional step's result is the one to
  read then.
- **Linux screenshot baselines:** made locally with `pnpm run test:e2e:visual:update` (Docker), normally. As a
  fallback, CI generates missing ones: it fails until the `-linux.png` baselines are committed, and attaches them as
  the `linux-screenshot-baselines` artifact. Find its ID with
  `gh api repos/solo-swe/agentic-task-manager/actions/runs/<run-id>/artifacts`; **check its `workflow_run` is your
  branch's run**: `head_branch` your branch, `head_repository_id` this repository's, and `head_sha` a commit on your
  branch (a fork's PR uploads an artifact of the same name). Download it with
  `gh api repos/solo-swe/agentic-task-manager/actions/artifacts/<id>/zip > <scratch>/baselines.zip` (`gh run download`
  fails on the zip's duplicate entries), extract only the missing `*-linux.png` files into
  `dashboard/tests/e2e/__screenshots__/` (`unzip -n`), look at one to check it shows what you expect, then commit them.
- **Pinned:** actions by commit SHA, container images by digest, runner images by version (`ubuntu-24.04`,
  `macos-15`, `windows-2025`, bumped by hand), pnpm by version (installed from the npm registry in
  each job, and in the Docker screenshot scripts), the token read-only (`permissions: contents: read`), checkouts
  without stored credentials. Dependabot proposes action and package updates, grouped: one PR a week for the actions,
  one for the packages' minor and patch updates, and one per major (T-275; its `npm` ecosystem reads
  `pnpm-lock.yaml`); bump an image digest by hand (`docker buildx imagetools inspect <image>`), the Playwright image
  together with `@playwright/test`, and pnpm's version in `ci.yml` and `package.json`'s Docker scripts together.
- **Performance budgets:** the e2e interaction budget is 200 ms locally and twice that in CI
  (`tests/e2e/performance.spec.ts`), and CI runners are about 3× slower than a developer Mac. A failure only in CI
  (e.g. 407 ms against 400) still needs a local measurement and a real fix: never raise the budget or just re-run.
  The large-file benchmark (`tests/scripts/bench.mjs --check`, `cargo make bench`) has generous limits and fails only
  far over them. Over them is a regression to find, not noise: `cargo make bench-profile` prints where a status
  change on 10,000 tasks spends its time (atm's `ATM_TIMINGS=1` phases, on a release build).

## Versions
atm's version is the Rust workspace's (`Cargo.toml`, `[workspace.package]`, with the description, author, license and
repository the dashboard's About dialog shows). Bump it when the dashboard or skills change, so running dashboard
servers restart on the new dashboard (`atm service --refresh`).

Every release gets **two** entries (`pnpm run check` fails without either):
- `CHANGELOG.md` — the detailed record, for developers: every change, with command names and flags.
- `WHATS-NEW.md` — what users see in the dashboard's What's new: 3–6 short
  bullets in plain language about what a user notices. No command flags, internals or file names; one idea per
  bullet; say what it does for them ("Agents can ask you a question instead of guessing"), not how it works. Write
  it from the changelog entry, not instead of it.

Before merging a release PR (every PR to `main` is one), the security checklist (`docs/security-architecture.md` §3):
- the PR changes a skill, `docs/agent/` or atm output agents act on → run the agent sandbox (Security, above);
- it adds an entry point, a field agents or the dashboard act on, or a CI permission → `docs/security-architecture.md`
  is updated in the same PR.
