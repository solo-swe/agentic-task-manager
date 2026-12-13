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

## docs/retrospectives/2026-12-simple-multi-user-ui-simplifications.md:125 · round 4 · t4
> | P4 | **A changelog line in each task's commit**, checked when the task is marked done (or by `pnpm run check` against the sprint's done tasks). | A task |

- [x] **Hakan Serce** · 2026-12-13T08:09:31Z · c9
  We can collect this from commit logs easily. Was this a real problem?
  - **claude:04883633** · 2026-12-13T08:09:56Z · c11
    Not a real problem: nothing failed because of it, and the release task wrote the entries from the commit log and the task names. P4 is dropped, and the finding in section 2 now says so.

## docs/retrospectives/2026-12-simple-multi-user-ui-simplifications.md:126 · round 4 · t5
> | P5 | **Screenshots updated in the task that changes them**, from CI's `update-snapshots` artifact, not all at the release. | A note in AGENTS.md |

- [x] **Hakan Serce** · 2026-12-13T08:09:55Z · c10
  Let's keep doing this once in the end. Too time consuming otherwise.
  - **claude:04883633** · 2026-12-13T08:10:13Z · c12
    Agreed: P5 is dropped. Screenshots stay regenerated once, in the release task, and the finding in section 2 now says that was the plan.

## docs/retrospectives/2026-12-simple-multi-user-ui-simplifications.md:128 · round 5 · t6
> | P6 | **Manual checks listed when a task is created** (printing on macOS, the installers on Windows and Linux), as a `with: user` check task, not found at the release. | A note in the atm-create-tasks skill |

- [x] **Hakan Serce** · 2026-12-13T08:10:15Z · c13
  Are we not doing this already?
  - **claude:04883633** · 2026-12-13T08:15:49Z · c19
    Yes, we are. P6 is dropped as already in place.

## docs/retrospectives/2026-12-simple-multi-user-ui-simplifications.md:129 · round 6 · t7
> | P7 | **A big cleanup gets its own sprint**, not grown inside another's. | A note in the atm-plan-sprint skill |

- [x] **Hakan Serce** · 2026-12-13T08:11:14Z · c14
  This is a good learning, but this sprint was intentional, and when I catch big enough issues, I'll pull them into the sprint again.
  - **claude:04883633** · 2026-12-13T08:15:49Z · c20
    Understood. P7 is dropped, the Change bullet about it is gone, and section 1 now says the mix was intentional.

## docs/retrospectives/2026-12-simple-multi-user-ui-simplifications.md:130 · round 6 · t8
> | P8 | **The agent sandbox**: in CI with a GitHub secret, scheduled, or retired. | Part of ATM-1002 |

- [x] **Hakan Serce** · 2026-12-13T08:11:37Z · c15
  Will do manually, every week or so.
  - **claude:04883633** · 2026-12-13T08:15:50Z · c21
    Recorded: P8 says you run the sandbox by hand about every week, and it does not gate releases. Section 2 says the same.

## docs/retrospectives/2026-12-simple-multi-user-ui-simplifications.md:131 · round 6 · t9
> | P9 | **No AI attribution in any commit reaching the shared branch**, whoever's machine made it: a check in CI that fails on such a trailer, or a note to contributors. | A task (a CI change, your call) or a note |

- [x] **Hakan Serce** · 2026-12-13T08:12:35Z · c16
  can this turn into a git hook or something that is shared with the registry? We already have Agents.md/claude.md with this inforamtion, but agents can skip it.
  - **claude:04883633** · 2026-12-13T08:15:57Z · c23
    Yes. P9 now proposes enforcing it instead of advising it:
    - a `commit-msg` git hook kept in the repository, refusing a message with an AI attribution trailer or a session link;
    - `atm db init` sets it up for every clone, as it already registers atm's merge driver, so each machine gets it without anyone remembering;
    - a CI check on every push as the backstop, since a hook can be skipped (`--no-verify`) or missing on a clone that never ran `atm db init`.

    Git hooks and CI are your call, so it becomes a task once you agree.
    - **Hakan Serce** · 2026-12-13T08:16:53Z · c25
      good create the task in the next sprint and share the task link
      - **claude:04883633** · 2026-12-13T08:17:25Z · c26
        Created: ATM-1018, in the Fast Releases sprint (P1, blocker review). P9 in the doc names it in the next round.

## docs/retrospectives/2026-12-simple-multi-user-ui-simplifications.md:132 · round 6 · t10
> | P10 | **Reviews and approvals that survive sessions** (ATM-974), then the skills found and enforced (ATM-976, 977). Already planned in Code Reviews That Work: confirm it is next. | Planning |

- [x] **Hakan Serce** · 2026-12-13T08:12:53Z · c17
  good, we already have tasks for this.
  - **claude:04883633** · 2026-12-13T08:15:50Z · c22
    Noted: P10 points to the existing tasks (ATM-974, 976, 977).

## docs/retrospectives/2026-12-simple-multi-user-ui-simplifications.md:105 · round 6 · t11
> ## 4. Change

- [x] **Hakan Serce** · 2026-12-13T08:14:04Z · c18
  Why are we not talking about the elephant in the room: 10-20 hours lost into slow and repeated CI runs? We should mention that as the first item and provide the links to the tasks we already created.
  - **claude:04883633** · 2026-12-13T08:15:58Z · c24
    Agreed, it is now the first item under Change: 10 to 20 hours lost to slow, repeated CI runs, with ATM-993 (done) and the Fast Releases tasks ATM-999 to ATM-1009 listed by name.
