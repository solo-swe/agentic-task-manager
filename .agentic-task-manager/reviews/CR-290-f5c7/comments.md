## crates/atm-cli/src/commands/maintenance.rs:415 · round 1 · t1
> fn started_as_recorded(started: u64, record: &Map<String, Value>) -> bool {

- [x] **Hakan Serce** · 2026-12-10T16:59:49Z · c1
  wow, this is completely untyped, huh. Let's create a task to fix this: started -> Instant, record -> ???
  - **claude:04883633** · 2026-12-10T17:00:12Z · c2
    Agreed: ATM-931 now. The record becomes a `ServerRecord` read once with serde (pid, port, version, build, state folder, when it started) instead of a JSON map read by key across `maintenance.rs`, and a start time a time. One change to your suggestion: not `Instant`, which can’t be written down or compared across processes; the start is the system’s time (`SystemTime`, or atm-common’s time type if ATM-925 gives one), and the slack a `Duration`. Everything else in CR-290 stands as is, so I’m not adding a round for it; ATM-931 is its own task and review.
