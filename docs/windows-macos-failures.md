# Windows and macOS failures: what is wrong, and how to fix it once

An analysis to talk over, written on 2026-12-12 after a day of fixing CI one crate at a time (ATM-988) and a manual
test on Windows (ATM-IN-53). Nothing here is decided: section 7 lists the options, section 8 the questions.

## 1. Summary

- **CI has been red on Windows since 2026-12-11, and each run showed only one crate's failures.** We fixed them as they
  showed up, one crate per run: nine steps over two days, each one revealing the next. That has stopped: the patches
  are taken back (section 6) until we decide how to fix the whole problem.
- **One cause behind nearly all the test failures.** The unit-test isolation work of 2026-12-09 to 12-12 (ATM-918,
  ATM-949, ATM-956, ATM-987) replaced real folders and real git with fakes. A fake needs made-up paths, and those
  were written the Unix way (`/repo`, `/home/ana`, `/work/main`), with no shared helper for a fake path that holds on
  every platform. Linux and macOS accept them; Windows doesn't.
- **Two blind spots let it pile up.** CI doesn't run on pushes to a sprint branch (only `main` and `dev/**`), so
  Windows didn't run at all for five days. When it did run, `cargo test` stopped at the first crate that failed.
- **Some failures are real product bugs, not test bugs.** atm's output mixes `/` and `\` in some paths on Windows,
  against its own rule (T-480). The dashboard and the app open console windows on Windows (ATM-IN-53, fixed in
  ATM-990). Three of the app's tests are switched off on Windows, with a failure nobody has explained.

## 2. Timeline

| When | What |
|---|---|
| 2026-12-04 | Last fully green CI (`main`, 0.48.0). |
| 2026-12-05, 12-06 | `dev/0.49.0` pushes: Windows, macOS and Linux Rust jobs green; only Playwright red. |
| 2026-12-09 to 12-12 | This sprint's branch, `simple-multi-user-ui-simplifications`: the unit-test isolation work (ATM-918, 949, 955, 956, 987). CI doesn't run on push to this branch. |
| 2026-12-11 22:38 | First run on the branch, dispatched by hand: red on Windows (clippy), macOS (clippy), Linux (an app test), lint, Playwright. |
| 2026-12-12 | 12 more dispatched runs. Each fixed the crate that failed and showed the next one. |
| 2026-12-12 evening | The step-by-step patches taken back (section 6); this analysis. |

## 3. Every failure, by run

Windows runs its crates in name order (`atm-api`, `atm-app`, `atm` (the CLI), `atm-common`, `atm-db`, `atm-docs`,
`atm-fs`, `atm-lib`, `atm-review`, `atm-vcs`) and stopped at the first one that failed. The mechanism column refers to
section 4.

| Run | Platform | Where | Failure | Mechanism |
|---|---|---|---|---|
| 48890828594 | Windows, macOS | clippy | Lints on code compiled only on that platform | L |
| 48890828594 | Linux | app integration test | The main window's capability (fixed in the release task) | other |
| 48954242402 | macOS | app: `each_platforms_menus_build`, `a_change_makes_the_menus_again…` | muda panics: a native menu only on the main thread | G |
| 48954242402 | Linux, macOS | app: `each_command_answers_what_its_rest_route_does` | "who you are" differed between the app and REST (fixed in the release task) | other |
| 48958458077 | Windows | app: `only_the_apps_page_reaches_a_command`, two `tests::ipc` | `ping not allowed. Plugin not found` | G |
| 48960850585 | Windows | CLI: `without_a_project_the_hook_and_the_skills_are_the_users` | atm printed `C:/…/atm-test-8456-8\home\.claude\settings.json` | S |
| 48963668054 | Windows | atm-common: config `abs = /abs`, state folder `/s/atm`, `/h` | not absolute on Windows | A |
| 48965887588 | Windows | atm-db: `the_main_worktree_is_the_folder_of_the_clones_git_folder` | expected `/work/main`, got `D:\work\main` | A |
| 48965887588 | macOS | CLI: `start_runs_the_server_and_waits_for_it_to_answer` | git started by a test thread held the server's lock (fixed for real by ATM-987's test runtime) | other |
| 49016708689 | Windows | atm-fs: `a_detached_process_logs_and_is_stopped_by_its_signal` | Windows has no SIGTERM: `signal(pid, false)` is false | P |
| 49025152673 | Windows | atm-common: config, `home = /home/ana` | not absolute on Windows (came in with ATM-987) | A |
| 49027842212 | Windows | atm-lib: `agent_hooks` install | atm wrote `C:/…/atm-test-6524-6\.claude\settings.json` | S |
| 49027842212 | Windows | atm-lib: two `agents::install` tests | expected text built with `\` and `/` mixed; atm gave all `/` | S |
| 49027842212 | Windows | atm-lib: `agents::tests` project `/work/p` | became `D:\work\p\.agents/skills` | A, S |
| 49030586629 | Windows | atm-vcs: three `commit::tests` | the scripted working copy `/repo`: "staged.txt is outside the repository" | A |
| 49032937533 | Windows, macOS | atm-vcs: the same three | my patch: the temp folder unresolved (macOS `/var` is a link, Windows `RUNNER~1`) | R |
| 49035933854 | | (running on the last patched code when this was written) | | |

Nothing after `atm-vcs` has run on Windows yet: its integration tests, `cargo build`, and the CLI suite
(`tests/scripts/`).

## 4. The mechanisms

**A. A Unix absolute path made up by a test.** `Path::new("/repo").is_absolute()` is false on Windows, which needs a
drive (`C:\`) or a share. atm makes a relative path absolute from the current folder, so `/work/main` becomes
`D:\work\main`, and a file in `/repo` lands outside it. The literal came in with the fakes: about 115
`Path::new("/…")` and `PathBuf::from("/…")` in some 40 unit-test files, plus string literals passed to a
`FakeEnvironment` or a scripted git. Only the ones the code treats as real paths fail; the ones that are only text
(an id, a URL path) are fine.

**S. Separators: atm's output breaks its own rule.** T-480 says atm writes paths with `/` on every platform
(`pathtext::shown`). Some code formats a path with `display()` instead, and on Windows a path built by `join` has
`\` between the parts it added, after a folder already in `/` form: `C:/Users/…/atm-test-6524-6\.claude\settings.json`.
That is what a user on Windows sees. Some tests then built their expected text the same mixed way, and some the
other way, so the test and atm disagreed in both directions. **This is a product bug first**: the fix is atm writing
every path through `shown()`, and the tests comparing with `shown()`.

**R. A path compared with its resolved form.** atm resolves a path before comparing it with the working copy's root
(`atm-vcs` `real_path`: links followed, and on Windows the long form). In the real program both sides are resolved: the
root comes from `git rev-parse --show-toplevel` and `pathtext::real`. In tests, `TestDir` resolves its folder too
(`test_dir.rs`). The failure was only in my patched helper, which used the temp folder as given: on macOS
`/var/folders/…` is a link to `/private/var/folders/…`, and on GitHub's Windows runners the temp folder is under the
short name `RUNNER~1`. Reproduced locally by pointing `TMPDIR` at a link.

Related: the T-480 policy says that on Unix atm keeps folders as given (`pathtext::real` doesn't resolve links), but
`atm-vcs`'s `real_path` resolves them on every platform. It works because git resolves the root, but the two rules
disagree and should be one (question 4).

**P. Platform behavior a test assumed.** Windows has no SIGTERM; `atm service stop` ends the server there instead
(`maintenance.rs`). The process test assumed the Unix signal. The test should say what each platform does.

**G. The GUI's platform rules, switched off rather than understood.**
- macOS makes a native menu only on the main thread; a test runs on another. Two menu tests are `ignore`d on macOS.
- On Windows, the app's IPC guard refused the mock app's calls ("Plugin not found"). The guess in the code is that
  Windows' page origin differs (`http://tauri.localhost`). Three tests are `ignore`d on Windows (T-482). Nobody has
  checked whether the real app on Windows is affected. It seems to work in the manual test, so probably only the
  mock is, but that is unverified.

*Fixed in ATM-997.* On Windows Tauri counts a call as the page's own only from its platform's page,
`http://tauri.localhost`. The tests called from `tauri://localhost`, a remote page there, which Tauri refused before
the app's guard saw it. The real app's page is `http://tauri.localhost` there, local, and the guard lets it through,
so the real app was never affected. The tests now call from the platform's page (`navigation::PLATFORM_PAGE`), and
every one of them runs on Windows (24 were `ignore`d there, not three). The native menu, which macOS makes only on the
main thread, is made in adapters (`menu/bar.rs`, `native.rs`, `system_items.rs`), not unit-tested: the two tests that
made one are gone, on Hakan's word.

**L. Lints on code compiled only for one platform.** `#[cfg(windows)]` code isn't compiled, or linted, on a Linux
machine. The release task fixed these (badge, stop signal, lock, process start, imports); they are kept.

## 5. Why it took nine steps

- **CI didn't run.** `.github/workflows/ci.yml` runs on pushes to `main` and `dev/**`, on pull requests, and when
  dispatched. A sprint branch matches none of these, so from 2026-12-06 to 12-11 nothing ran on Windows or macOS
  while the fakes went in.
- **`cargo test` stops at the first test binary that fails.** It is documented: without `--no-fail-fast`, cargo exits
  after the first executable fails. Each run showed one crate. The project's own runner, cargo-nextest
  (`Makefile.toml`), is what AGENTS.md says the Rust tests run under, but CI runs plain `cargo test`.
- **No way to run the Windows tests here.** The tests can be cross-compiled for Windows, but not run, so CI was the
  only reproduction, at about 25 minutes a round.
- **We patched each failure instead of finding the kind.** Each fix was right for its test and blind to the next.
  One was a guess I didn't reproduce, and it broke macOS, which had been green.

## 6. What was taken back

The step-by-step test patches, from the code only (the task list and reviews are kept):

| Commit | Task | What it patched |
|---|---|---|
| 15bad51b | ATM-988 | atm-db worktree test, atm-review places test |
| 1c93e2db | ATM-988 | atm-fs process test (Windows has no SIGTERM) |
| 773640cd | ATM-987 round 4 | atm-common config test's home |
| 6949186b | ATM-988 | three atm-lib tests |
| c770cb6b, f04dfdb3 | ATM-988 | the atm-vcs test helper, twice |
| fc568eab (its tests) | ATM-970 | atm-common config and home tests |
| 95dd55eb (its test) | ATM-970 | the CLI's agents test |

Kept:
- **The Windows lint fixes** (mechanism L): code that has to compile right.
- **The tests switched off** (mechanism G): question 3.
- **ATM-987's test runtime:** a design change, with its own reason (no unit test starts git).
- **ATM-990:** hides git's window, a product fix (section 9).

After the revert, the Linux tests pass; Windows fails as it did before the patches.

## 7. Options

**7.1 See every failure in one run** (CI workflow changes are yours):
- `cargo test --locked --no-fail-fast` in the Rust jobs, or the project's own `cargo nextest run --no-fail-fast`,
  which `cargo make` already uses.
- Run CI on pushes to sprint branches too: add their pattern to `on.push.branches`, or name sprint branches
  `dev/<name>` so the existing pattern covers them.

**7.2 Fix the whole kind, not each test.**
- **One test helper for paths** in atm-common's test support:
  - an absolute folder that holds on every platform and isn't on the disk (rooted at the resolved temp folder, the
    way `TestDir` resolves its own);
  - the text atm shows for a path (`shown()`), for expected output.
- **A sweep** of the ~115 literals and the string ones: each used as a real path moves to the helper, each that is
  only text stays.
- **A repository check** that refuses a Unix absolute path literal in a unit test outside an allowlist, the way
  `test-runtime.test.ts` keeps `Git::system` out of them.

**7.3 Fix the product's separators** (mechanism S): every path atm prints or stores goes through `shown()`. Find the
`display()` calls on paths in output. A repository check could flag `display()` in output code. The tests then compare
with `shown()`.

**7.4 Reproduce before fixing:**
- **macOS:** point `TMPDIR` at a link (done once already, it reproduces exactly).
- **Windows:** a Windows run on CI with `--no-fail-fast` is the reproduction. Locally the tests build for Windows but
  don't run; Wine could run them, which hasn't been tried.

**7.5 The tests switched off:**
- **macOS menus:** run them on the main thread (a test harness that does) or keep them `ignore`d with the reason.
- **Windows IPC:** find out what the mock's origin is on Windows, and whether the real app is affected.

## 8. Questions for you

1. **CI:** `--no-fail-fast` (cargo) or nextest in CI? And should CI run on push to sprint branches, by pattern or by
   naming them `dev/…`?
2. **Order:** CI first (one run lists everything), then the helper and the sweep in one task, then the product's
   separators in another? Or the separators first, since users see them?
3. **The switched-off tests:** investigate the Windows IPC failure now (it might hide a real app problem), or keep it
   for T-482?
4. **One path rule:** should `atm-vcs`'s `real_path` follow T-480 (resolve on Windows only), or should T-480 change to
   resolve links everywhere, as git does?
5. **Tasks:** ATM-988 is named after its first test. Replace it with tasks for 7.2 and 7.3, or rename it?

## 9. Not a test failure: console windows on Windows (ATM-IN-53)

The dashboard's server runs detached (`DETACHED_PROCESS`, no console) and the app is a GUI program. Each git they
started was a console program with no console to share, so Windows opened a window for it, several per refresh.
ATM-990 starts git with `CREATE_NO_WINDOW` and adds a repository check that every process atm starts says how
Windows should show it. It is in review (CR-347) and waiting for a check on Windows. The CI failures are unrelated:
CI's tests run in a console, which git shares, so no window opens there.

## 10. What others found

- **Unix absolute paths aren't absolute on Windows:** `is_absolute` needs a drive or a share there; projects with
  cross-platform tests use a helper or per-platform expectations
  ([fallow's path_util](https://docs.rs/fallow-types/2.83.0/src/fallow_types/path_util.rs.html),
  [rust-lang/rust#49342](https://github.com/rust-lang/rust/issues/49342)).
- **`cargo test` stops at the first failing binary** unless given `--no-fail-fast`
  ([cargo test](https://doc.rust-lang.org/cargo/commands/cargo-test.html)).
- **macOS's temp folder is a link** to `/private/var`, a known source of failed path comparisons in Go, Node, Gradle
  and Drupal tests; the fix is to resolve the temp folder before building expected paths
  ([golang/go#56259](https://golang.org/issue/56259),
  [macOS's weird temporary directory](https://jahed.dev/2021/08/31/macos-weird-temp-directory/),
  [rust-lang/rust#99608](https://github-redirect.dependabot.com/rust-lang/rust/issues/99608)).
- **Windows runners' temp folder uses the 8.3 short name** `RUNNER~1`, which a resolved path spells out
  ([pypa/build#413](https://github.com/pypa/build/issues/413),
  [Why does the system convert TEMP to a short file name?](https://devblogs.microsoft.com/oldnewthing/20041224-00/?p=36893)).
- **`canonicalize` on Windows adds `\\?\`**; the `dunce` crate is the usual fix, as `pathtext::canonical` already
  does by hand ([dunce](https://docs.rs/dunce)).
- **A GUI program's console children open windows** unless started with `CREATE_NO_WINDOW`; `DETACHED_PROCESS` can
  still show one when the child starts children of its own
  ([git2-rs#1075](https://redirect.github.com/rust-lang/git2-rs/pull/1075),
  [phase-rs#6597](https://github.com/phase-rs/phase/pull/6597),
  [Command without windows?](https://users.rust-lang.org/t/command-without-windows/74567)).
