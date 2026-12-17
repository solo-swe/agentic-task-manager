# ADR-016: Branches keep their own build cache, a pull request reuses its branch's run, and CI stays on GitHub's standard runners

- **Status:** accepted, 2026-12-15 (ATM-1002, decided with Hakan); replaces
  [ADR-015](ADR-015-ci-on-every-branch.md)'s consequence "a push to a branch with an open pull request still runs
  twice", and changes I19's rule for the Rust build cache ([security-architecture.md](../security-architecture.md)).
  The rest of ADR-015 stands
- **Context:** the release-speed target is every CI job under 10 minutes ([ci-timings.md](../ci-timings.md), ATM-999).
  With the workspace compiled once per platform (ATM-1001) and the Windows CLI suite in two shards (ATM-1004), what is
  left over it is cold compiles and a second run:
  - **Cold branches.** Only `main` saves the Rust build cache (I19, against cache poisoning). A branch's run is cold
    whenever `main` has no cache that matches, after `Cargo.lock` changes or a CI job is renamed. The last green run on
    `fast-releases` (49444117424) was cold, since ATM-1001 renamed the build jobs: `Rust build` took 22m 45s on
    Windows, 12m 43s on macOS and 11m 15s on Linux. Warm runs on the branch before had compiled for 3 to 4 minutes.
  - **The release PR's second run.** A push to the release branch with its pull request open runs CI twice: the push's
    run and the pull request's, on the same commit.
  - **The runners.** All jobs run on GitHub's standard hosted runners, free for a public repository.

## Decision

1. **A branch keeps its own build cache.** The Rust build cache is saved from `main`, as before, and also from a push to
   this repository's own branches. GitHub restores a branch's cache only for runs on that branch, and for pull requests
   whose base is that branch. It is never restored for `main`, for another branch, or for a pull request to `main`. A
   branch can therefore only poison its own cache, which only people who can push to it write.
   - **A pull request's run never saves one,** a fork's or ours. Its cache would be its merge ref's alone in any case.
   - **The release workflow still uses none,** and builds from nothing.
   - **Only the build jobs save,** not clippy's, to stay inside the repository's cache limit (10 GB). Over it, GitHub
     evicts the least recently used caches, which could be `main`'s. A cache unused for 7 days is deleted.
   - Rejected:
     - **sccache with a backend only CI writes:** finer-grained after a `Cargo.lock` change, but it needs a storage
       bucket and a new write secret in CI.
     - **Keeping I19 as it was:** a branch stays cold, 23 minutes on Windows, until `main`'s cache matches.
2. **A pull request from this repository's own branches doesn't run CI again.** Its required checks are matched on its
   head commit, and the branch's push run of that commit has the same check names. `main`'s merge commit still runs on
   its push, which is the run that saves `main`'s cache.
   - **A fork's pull request** (decided with Hakan in ATM-1005): it runs CI through a workflow of its own, under
     prefixed check names that never satisfy the required check, so contributors see results. It merges once its
     commits are pushed to a branch here, after a maintainer has read them, and that branch's push run counts. Within
     `ci.yml` the only way to skip our own pull requests would be job conditions, whose skipped jobs post Success under
     the required names.
   - **One required check** (ATM-1005): the ruleset requires a gate job that needs every other job and fails unless
     all succeeded, so CI's jobs can change without the ruleset changing.
   - **No skipped stand-ins.** A job skipped by an `if:` reports *Success* to a required check. A pull request's run
     must never have a same-named job that skips, or a required check would pass with nothing tested.
   - **Tried on a test repository first.** GitHub's docs don't say how two same-named checks on one commit are
     settled. The implementation (ATM-1005) is tried there before the ruleset changes.
   - Rejected:
     - **A merge queue:** it runs CI again on the merged result, adding a run rather than saving one. It pays off with
       many pull requests landing together; we have one release PR.
3. **CI stays on GitHub's standard hosted runners.** Once the cache (ATM-1003), the single run (ATM-1005) and the
   release's reuse of built artifacts (ATM-1006) are in, ATM-1008 measures every job against the target. Only a
   platform still over it goes on to the next step (ATM-1009): a larger hosted runner (billed by the minute, even on a
   public repository), or a self-hosted runner for this repository's own pushes only, in a throwaway VM per job, with
   no release secrets.
   - The release's Mac (ATM-1059) is decided on its own, as it holds the signing secrets.

The agent sandbox is not part of this ADR. It was decided in the retrospective: Hakan runs it by hand about every week,
and it doesn't gate releases.

## Consequences

- A branch is cold once, on its first run (or after `Cargo.lock` changes), and warm after that.
- I19 changes with ATM-1003: the cache is saved from `main` and from pushes to this repository's branches, never from a
  pull request, never in the release workflow. Its check in `ci-workflow.test.ts` follows in the same commit.
- More caches compete for 10 GB. If `main`'s keeps being evicted, the build jobs' caches are made smaller (fewer
  targets kept), or branch caches are deleted when the branch is.
- The release PR merges on the branch run's checks (ATM-1005). A release PR opened on a commit with no branch run
  (none ran, or it was canceled) has nothing to satisfy its checks: push again or dispatch CI on the branch.
- AGENTS.md's CI section says how a branch's cache and the release PR's checks work, once ATM-1003 and ATM-1005 are in.
