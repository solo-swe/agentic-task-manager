+++
id = "01a26dae-258c-7041-9769-4b16ae3e827a"
number = 355
title = "Fake paths in unit tests are absolute on every platform"
status = "approved"
tasks = ["ATM-994"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T04:34:19Z
updated = 2026-12-13T04:52:43Z
+++

CR-348, cause A: unit tests made up Unix paths (`/repo`, `/home/ana`, `/work/main`) and gave them to code that takes them as real paths. On Windows `/repo` isn't absolute, so atm made it absolute from the current folder (`D:\repo`), and the tests failed there.

**What to check**
- `atm_common::test_path` (new, behind the `test-dir` feature, beside `TestDir`): `absolute(rest)` and `absolute_text(rest)` give `/rest` on Unix and `C:/rest` on Windows, written as atm writes a path. A rest starting with `/` or naming a drive is refused. It has its own tests: absolute on this platform, the same as `shown()`, and a joined part stays inside.
- Moved to it, all the made-up paths that code takes as real ones:
  - atm-vcs: the scripted working copy `vcs()` (`/repo`), the submodule's root, `submodule_containing`
  - atm-common: the config file's absolute value and home folder; the home tests (data folder, `HOME`, `ATM_STATE_DIR`/`ATM_HOME`, the legacy folder)
  - atm-db: `main_worktree`
  - atm-lib: the agents' home, project and state folders; the hooks file; `check_named`'s folder
  - atm-cli: the no-project folder, now `nowhere_folder()` (a static, as `WorkingFolder` borrows it)
- Left alone on purpose: the literals given only to lexical helpers (`relative_to`, `normalize`, `rel`), and keys that are hashed or compared as text (the draft and watch store keys, `/wt/main`). These never resolve the path against the disk or the current folder.

**Checks**
- nextest on atm-common, atm-vcs, atm-db, atm-lib and atm-cli: 2208 passed
- clippy clean for the workspace, and for windows-gnu on atm-common, atm-vcs, atm-db and atm-lib
- CI's Windows job will show whether any made-up path is still left
