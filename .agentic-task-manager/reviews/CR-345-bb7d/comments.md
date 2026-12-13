## (the review) · round 4 · t1
- [ ] **Hakan Serce** · 2026-12-13T01:59:09Z · c1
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
