## docs/retrospectives/2026-12-simple-multi-user-ui-simplifications.md:122 · round 1 · t1
> | P1 | **Read the last CI run before starting a task.** `atm loop next` (or the skills) shows the branch's latest run, and a red one is fixed first. | A task (atm and the skills) |

- [x] **Hakan Serce** · 2026-12-13T08:06:19Z · c1
  This would block everything, and slow us down. I think we should change it to create a P0 task in the current sprint to fix and then continue.
  - **claude:04883633** · 2026-12-13T08:06:40Z · c2
    Changed P1: a failed run becomes a P0 task in the current sprint, naming the run and its failing jobs (unless one already does), and the agent carries on. The P0 task is taken next by priority, so nothing is blocked.

## docs/retrospectives/2026-12-simple-multi-user-ui-simplifications.md:123 · round 2 · t2
> | P2 | **A task's done checks include what CI would catch for what it touched**: the app's integration tests when the app changes, WebKit when layout changes, the benchmark when the task store changes, `cargo make coverage-rust` always. One `cargo make` target per kind, named in AGENTS.md. | A task (`Makefile.toml`, AGENTS.md) |

- [x] **Hakan Serce** · 2026-12-13T08:07:14Z · c3
  I don't want to wait 30 mins before marking a task done. This doesn't help at all, we will get 10x slower if we do this. Any other alternatives?
  - **claude:04883633** · 2026-12-13T08:07:34Z · c4
    Agreed, done shouldn't wait on slow checks. Alternatives that cost no waiting:

    1. **Let CI do it, with P1.** CI now runs on every push (ATM-993). Done keeps today's quick checks, the push runs everything in the background, and a red run becomes a P0 task. Once Fast Releases lands, that feedback comes within about 10 minutes.
    2. **The slow checks in the background, locally.** After done and the push, the agent starts the affected slow checks (the app's integration tests, WebKit, the benchmark) as a background command and starts the next task. A failure becomes a P0 task, as in P1, often before CI reports.
    3. **Only fast, targeted checks before done**: seconds, not minutes. Windows clippy cross-compiled (ATM-1007, incremental) and the unit tests of the crates changed only.

    My recommendation is 1 and 3 together, with 2 for the checks CI can't run quickly yet. P2 would then become "done never waits; slow checks run after it, and a failure becomes a P0 task". Which do you want?
    - **Hakan Serce** · 2026-12-13T08:08:45Z · c7
      Just 1 and it is already configuredthat way now. So nothing to do here.
      - **claude:04883633** · 2026-12-13T08:09:09Z · c8
        Done: P2 now records the decision, done never waits on slow checks, CI on every push runs them and a red run becomes a P0 task (P1). Marked as already set up, nothing new to build.

## docs/retrospectives/2026-12-simple-multi-user-ui-simplifications.md:124 · round 2 · t3
> | P3 | **The Rust coverage gate in CI**, so a gap fails the push and not the release. | A task (a CI change, your call) |

- [x] **Hakan Serce** · 2026-12-13T08:08:04Z · c5
  Coverage stops the local build, wouldn't even get into github CI.
  - **claude:04883633** · 2026-12-13T08:08:40Z · c6
    Right: `cargo make dev` already runs the coverage gate (since ATM-946), so a gap stops the local build. P3 is dropped, and row 14 now says the two gaps came from work done before the gate or without running `cargo make dev`.
