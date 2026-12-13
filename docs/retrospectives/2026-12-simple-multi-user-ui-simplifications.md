# Retrospective: Simple Multi-user & UI Simplifications (0.49.0)

The sprint ran from the 0.48.0 release to 0.49.0, tagged on 2026-12-13. This is the retrospective's draft (ATM-975):
what the sprint set out to do, what it delivered, where the time went, and what to keep, change and try. The
**Proposals** section at the end is for us to decide together. Each one agreed becomes a task, or a note in
`AGENTS.md` or a skill.

## 1. Goal and outcome

**Goal:** a simple shared-branch way for several people to work on one sprint, and UI simplifications.

**Delivered:** 75 tasks done, 4 skipped, none carried over. 82 code reviews (CR-275 to CR-357). The release is
0.49.0.

| Area | What it delivered | Tasks |
|---|---|---|
| Multi-user | Several people on one shared branch: the person at start and done, overtaken claims (ADR-014) | ATM-900 |
| UI simplification | Flat tabs, Customization (tabs, chips, pills), the sidebar's Projects section, one layout, Settings as a page | ATM-901 to 907, 911, 961, 964 |
| Documents and CompMD | CompMD 0.16, 0.17 and 0.20; documents import any pack; images load as they are; print or save as PDF | ATM-896 to 898, 909, 917, 965, 966 |
| The app | Check for Updates always answers; git without a console window on Windows | ATM-908, 990 |
| Reviews | The Final view's flicker; a task's decision reaches its open review | ATM-910, 967 |
| The unit tests (ATM-918) | Every crate at 100% unit line coverage, with a gate (floors, the adapter allowlist); typed records and strings throughout; no real git, clock, process or state folder in a unit test | ATM-918 to 959 (about 40 tasks) |
| Found by the release | The status-change regression; real git in unit tests; Windows paths; CI on every branch | ATM-986, 987, 991, 993 to 998 |
| README | Getting started per platform, the app, a first project | ATM-992 (ATM-989 skipped for it) |

Skipped: ATM-930 (covered by ATM-929), ATM-962 (fixed instead by ATM-960), ATM-988 (folded into ATM-994) and
ATM-989 (redone as ATM-992 after CR-346).

**About half the sprint's tasks were the unit tests** (ATM-918's follow-ups), and about 15 the goal's own work
(multi-user, the UI). That was intentional: issues big enough are pulled into the sprint on purpose.

## 2. Where the time went

### The release took 22 hours and 26 CI runs

From the first dispatched run (2026-12-11 22:38) to the merged PR (2026-12-13 06:33), CI ran **26 times** on the
sprint branch: **13 failed, 10 were canceled by a newer push, 3 passed**. Each run took 20 to 45 minutes, and each
showed only some of the problems, so the release was a serial loop of fix, push, wait.

What each run found, and why it wasn't found earlier:

| # | Problem | Where | Why not earlier |
|---|---|---|---|
| 1 | The app's CompMD files embedded in the wrong order (ATM-966's `build.rs`) | all | ATM-966 ran the dashboard's tests and the app's unit tests, not the app's integration tests |
| 2 | Playwright's WebKit can't fulfill a 304: the e2e fixture broke a test after leaving Settings | Playwright | Tasks ran the e2e in Chromium only, not the `webkit` and `timed` projects |
| 3 | The build ID check failed in the lint job, which runs before the page is built | Lint | Locally the page is always built |
| 4 | Windows clippy: Unix-only imports, `unnecessary_wraps` | Windows | No Windows check locally |
| 5 | An app test compared "you" from two environments | Linux, macOS | Locally both are the same user |
| 6 | Two native-menu tests: macOS makes menus on the main thread only | macOS | No macOS run before the release |
| 7 | App tests calling a command from the wrong origin on Windows | Windows | Windows only |
| 8 to 12, 15 | Made-up Unix paths in unit tests (`/repo`, `/work/main`, `/abs`), a path joined with `/`, a SIGTERM expected on Windows | Windows | Windows only, and `cargo test` stopped at the first failing crate, so each round showed one crate |
| 9 | **A real regression**: a status change on 10,000 tasks 2.5× slower (ATM-986) | Linux bench | No task ran the benchmark, and nothing showed where a command's time goes |
| 10 | 26 Linux screenshots had changed (72 stale by the end) | Playwright | No Docker locally |
| 13 | A flaky service-start test: **unit tests were starting real git**, whose fork held a lock (ATM-987) | macOS, then Linux | Microsecond window, seen first on macOS's slower forks |
| 14 | Two unit-coverage gaps | local | Done before the gate (ATM-946, Dec 11) or without running `cargo make dev`, which holds it |
| 16 | After ATM-994's sweep, one Unix literal left in atm-review's counter test | Windows | The sweep searched for the patterns it knew, not every absolute literal |

### The causes

1. **CI never ran on the sprint branch** until the release. CI ran on `main`, `dev/**` and PRs, and this branch was
   none of them. Every problem built up unseen for the whole sprint. *Fixed in ATM-993: CI runs on every push.*
2. **A failed run sat unread.** The run of Dec 11 already failed on several of these, and no one looked.
3. **A task's checks are narrower than CI's**: unit tests and Chromium's e2e, not the app's integration tests,
   WebKit, the benchmark, coverage, or another platform.
4. **Windows and macOS can't be checked locally**, so each of their problems costs a CI round.
5. **CI stopped at the first failure**, one crate at a time. *Fixed in ATM-993: nextest with `--no-fail-fast`.*
6. **CI is slow**: 43 minutes on Windows (clippy and the tests each compile everything, and nextest is compiled
   from source), then the PR runs it all again, then the release takes 27 minutes. *Planned: the Fast Releases
   sprint (ATM-999 to 1012).*

### What the release found that wasn't CI

- **About 45 tasks had no changelog entry.** The release task wrote them all at the end, from the commit log. Not
  a real problem (P4).
- **72 stale screenshots**, regenerated at the end, as planned (P5).
- **macOS printing** (ATM-909) had never been tried on a Mac. It works (checked by Hakan).
- **The agent sandbox** wasn't run: it needs a model API key, which nobody handles per release. Hakan runs it by
  hand, about every week (P8).
- **22 commits with AI attribution trailers** (`Co-Authored-By`) from Dec 6, from another contributor's machine, were
  on the branch and went to `main`. Found by the pre-push check only at the release. Left as they are, on Hakan's
  word.

### Reviews

82 reviews for 75 tasks. Where a task needed more than one review, it was a
design reviewed before its code (ATM-901, ATM-964's mock), a revision (ATM-932's CR-295 and CR-296, ATM-896's two),
or a rewrite (ATM-989's README, closed and redone as ATM-992). Reviews were fast and rarely the bottleneck.

What did cost time was **getting an approved task to done**: approvals redone 3 to 5 times in a few days when a
session ended, a claim got in the way, or the task had been moved back (ATM-974, ATM-IN-45, 46 and 49).

## 3. Keep

- **Design first, then code**, each reviewed (ATM-901 before ATM-902, ATM-964's mock). The UI work landed with few
  revisions.
- **The unit-test overhaul.** Every crate at 100% with a gate, and seams for git, the clock, processes and the state
  folder. It also found the flaky lock (#13): real git in unit tests was a bug waiting.
- **Measuring instead of guessing.** ATM-986's `ATM_TIMINGS`, `cargo make bench` and `bench-profile` found the
  regression in minutes, once they existed.
- **Analyzing failures together before fixing them** (CR-348's analysis of the Windows and macOS failures), which
  turned a pile of failures into six causes and six tasks (ATM-993 to 998).
- **Approved means done, at once**, with no wait on CI.
- **One shared sprint branch, pushed after each task.**

## 4. Change

- **10 to 20 hours were lost to slow, repeated CI runs.** This is the biggest problem of the sprint. The release
  took 26 CI runs over 22 hours, each 20 to 45 minutes, one after the other: each run showed only some failures, so
  every fix cost another full round, and the release PR then ran everything again. At this speed we can't ship as
  fast as we build. The goal is CI under 10 minutes on every platform, and a tag to a drafted release under 10
  minutes. Done already:
  - ATM-993: CI on every push to any branch, with every failure shown in one run (`--no-fail-fast`).

  The Fast Releases sprint, planned:
  - ATM-999: CI and release times measured, per job and step, against the 10-minute targets
  - ATM-1000: CI installs cargo-nextest pre-built (about 7 minutes per job)
  - ATM-1001: CI compiles the workspace once per platform (clippy and the tests each compile it today)
  - ATM-1002: ADR-016, fast CI and releases: the branch cache, one run per commit, the runners
  - ATM-1003: branch runs reuse a build cache
  - ATM-1004: the tests and the CLI suite split across machines
  - ATM-1005: the release PR doesn't run CI again on a tested commit
  - ATM-1006: the release builds every platform in parallel from tested work
  - ATM-1007: `cargo make dev` catches Windows and macOS build failures locally
  - ATM-1008: CI measured against the target, with a budget warning
  - ATM-1009: faster runners, only if a platform is still over 10 minutes
- **I explained away two real failures.** I called the benchmark regression "runner noise" (#9) and the flaky test
  "passed on the rerun" (#13). Hakan stopped both. A failure is a cause to find, never noise; this is in AGENTS.md
  for the benchmark, and should hold for every check.
- **I pushed the v0.49.0 tag before reading the pre-push check's output**, which then found the attribution trailers.
  The check runs before every push, a tag's too, and its result is read before the push.
- **ATM-994's sweep missed a literal** because it searched for the patterns it knew. A sweep searches for the whole
  class of thing (every absolute path literal in a test), not for the examples.
- **Nobody watched CI.** With CI now on every push, a failed run must be seen within the next task, not at the
  release.

## 5. Proposals to decide together

| # | Proposal | Becomes |
|---|---|---|
| P1 | **A red CI run becomes a P0 task, and work goes on.** Before starting a task, the agent reads the branch's latest run. A failed one becomes a P0 task in the current sprint (naming the run and its failing jobs, unless one already does), and the agent carries on: the P0 task is taken next by priority, so nothing waits on it. | A task (atm and the skills) |
| P2 | ~~A task's done checks include what CI would catch~~ **Decided: done never waits on slow checks.** Done keeps today's quick local checks (`cargo make dev`); CI, now on every push (ATM-993), runs the rest in the background, and a red run becomes a P0 task (P1). Already set up this way. | Nothing new |
| P3 | ~~The Rust coverage gate in CI~~ **Dropped:** the gate already stops the local build. `cargo make dev` runs it, and it has since ATM-946 (Dec 11). The two gaps of row 14 came from work done before the gate existed or without running `cargo make dev`, so the fix is that every task runs it before done, as AGENTS.md already says. | Nothing new |
| P4 | ~~A changelog line in each task's commit~~ **Dropped:** not a real problem. The release task wrote the missing entries from the commit log and the tasks' names, which made nothing fail and cost little; the release keeps doing it that way. | Nothing new |
| P5 | ~~Screenshots updated in the task that changes them~~ **Dropped:** they stay regenerated once, in the release task, as AGENTS.md says. Doing it per task costs more than it saves. | Nothing new |
| P6 | ~~Manual checks listed when a task is created~~ **Dropped:** already done; the skills mark such checks as work done with the user (`with: user`). | Nothing new |
| P7 | ~~A big cleanup gets its own sprint~~ **Dropped:** this sprint's mix was intentional, and big enough issues are pulled into the sprint on purpose. | Nothing new |
| P8 | **Decided: the agent sandbox runs by hand**, about every week, by Hakan; it doesn't gate releases. | Nothing new (ATM-1002 no longer decides it) |
| P9 | **No AI attribution in any commit, enforced rather than advised.** AGENTS.md and CLAUDE.md say it already, but an agent can skip them. Proposed: a `commit-msg` git hook, kept in the repository, that refuses a commit message with an AI attribution trailer or session link, set up for every clone by `atm db init` (as it already registers atm's merge driver), with a CI check on every push as the backstop for a commit made with the hook skipped. | A task (a git hook and a CI check, your call) |
| P10 | **Reviews and approvals that survive sessions** (ATM-974), then the skills found and enforced (ATM-976, 977). Already planned. | Existing tasks |

Already acted on during the sprint: CI on every branch with every failure shown (ATM-993), the timing and bench
targets (ATM-986), unit tests on the runtime's seams (ATM-987), and the Fast Releases sprint (ATM-999 to 1012)
for CI and releases under 10 minutes and the Windows installer.
