# ADR-015: CI runs on every branch's pushes, except those that change only the task folder

- **Status:** accepted, 2026-12-13 (ATM-993, decided with Hakan in CR-348); replaces
  [ADR-014](ADR-014-simple-multi-user.md) §1.1's "named outside CI's `dev/**`, so a push runs no CI". The rest of
  ADR-014 stands. Its consequence that a push to a branch with an open pull request runs twice is replaced by
  [ADR-016](ADR-016-fast-ci-and-releases.md) §2, which also changes the build cache (§1)
- **Context:** CI ran on pushes to `main` and `dev/**` only, and ADR-014 named the shared sprint branch outside
  `dev/**` so the many pushes of a shared sprint (each task's start, `tasks.json` alone) wouldn't each start a run. As
  a result nothing ran on Windows or macOS on this sprint's branch for five days while its test fakes went in, and the
  failures piled up ([windows-macos-failures.md](../windows-macos-failures.md) §5). Runs are free for open source
  (ATM-487); a run takes about 35 minutes on three platforms, and a newer push to the branch cancels the one still
  going

## Decision

1. **Every branch's push runs CI** (`on.push.branches: ["**"]` in `.github/workflows/ci.yml`), a sprint branch's
   included, whatever its name.
2. **Except a push that changes only `.agentic-task-manager/`** (`paths-ignore`): a task's start, its done status,
   review files and the inbox run nothing. A push with any other file runs everything.
3. **The Rust tests run under cargo-nextest with `--no-fail-fast`**, so one run reports every failing test on every
   platform rather than the first failing crate's.

## Consequences

- A sprint branch, shared or not, is tested on every platform as its code changes; a branch's name no longer decides
  it, so ADR-014's advice to name it outside `dev/**` is dropped.
- The bookkeeping pushes of a shared sprint still run nothing, as ADR-014 wanted.
- A push to a branch with an open pull request still runs twice (the push's and the pull request's).
- A doctest would not run under nextest: the workspace has none, and one added later needs `cargo test --doc` in CI.
