## (the review) · round 4 · t1
- [x] **Hakan Serce** · 2026-12-13T01:59:09Z · c1
  real_runtime:

  what is this? I don't want any static global functions for this. These should be accessed via the runtime directly. Tests use MemoryRuntime so get the test/fake folders, real code will get real folders via the runtime, the call sites shouldn't have to deal with this.
  - **claude:04883633** · 2026-12-13T02:00:04Z · c2
    Agreed. `real_runtime::folder` is a free function, and three places call it to load a runtime of their own:

    1. **`main.rs`** builds the command's `WorkingFolder` with it. The folder keeps a `load: fn()` pointer and calls it the first time a command asks for the runtime, so a command that never needs one never reads atm's configuration.
    2. **`output/process.rs`**: line labeling (task UUIDs printed as keys) keeps the folder in a global `PROJECT_DIR` and loads another real runtime there to open the project, outside the command's runtime.
    3. **`completion/shell.rs`**: clap calls the completers with no context, so they load a runtime themselves.

    The fix I propose:

    - **`main` loads the real runtime once and owns it.** `WorkingFolder` is given its runtime: the real one from `main`, a `MemoryRuntime` in tests. The `load` pointer and `real_runtime.rs` go away, and call sites never choose a runtime.
    - **The labeler belongs to the command's folder.** Printed lines are labeled through the `WorkingFolder`'s runtime and project, so `PROJECT_DIR`, the thread-local `LABELER` and the second runtime go away. This touches how output reaches the labeler, so it changes more files than the rest.
    - **Completion gets the runtime from `main`.** `main` builds the command with completers that hold the runtime it loaded, so completion loads nothing of its own.

    One behavior changes. Today a command that doesn't need the runtime (`atm version`, `atm docs`, help) runs even when atm's configuration can't be read. Loading the runtime up front would make every command fail on a broken configuration, `atm doctor` included, and doctor should report a broken configuration rather than fail on it. Two ways to handle it:

    - **(a)** The runtime loads up front, and a configuration it can't read gives the runtime of the defaults plus a problem that `atm doctor` reports.
    - **(b)** `main` keeps a failed load as an error that only commands needing the runtime return.

    I'd do (a). Which do you want, and should all three parts go in this round?
    - **Hakan Serce** · 2026-12-13T02:03:32Z · c3
      Runtime can load  as a Result, idiomatic Rust.
      - **claude:04883633** · 2026-12-13T02:08:13Z · c4
        Done in round 5, commit ddf8ae6. That round also shows other tasks' commits, because its range takes in what was committed since round 4.

        - `real_runtime.rs` and the folder's loader are gone. `main` loads the runtime once, as an `atm_common::Result<AtmRuntime>`, and `WorkingFolder::new(path, runtime)` holds that `Result`. `runtime()` returns it, so a configuration that can't be read is the error of the commands that need the runtime, and help, `atm version` and `atm docs` run without it. Tests hand it `Ok(MemoryRuntime…)`.
        - Task labels in printed lines open the project in the command's runtime, which `main` hands to `output::label_in`, instead of loading a second one.
        - Shell completion uses the runtime `main` loaded: `cli::completing_command(&runtime)` puts completers that hold it on the tree. The tree clap parses (`cli_command()`) has no completers, so parsing needs no runtime.
        - `test-runtime.test.ts` now pins where a `WorkingFolder` is made with a runtime: `main`, labels, completion and the folder's own tests.

        One thing is still process-wide: the labeling state. Every print macro labels its line, so it can't reach the folder without passing the folder to every print. It now holds the command's runtime rather than loading its own. Removing it completely would mean every print goes through the `WorkingFolder`; I can do that as a separate task if you want it.

        Checks: atm-cli's unit tests (333) and clippy pass, the repository checks pass (889), and so do the CLI suite's completion and task-label tests (`cli.test.mjs`, `keys.test.mjs`).
