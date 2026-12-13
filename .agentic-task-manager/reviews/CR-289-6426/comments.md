## app/src-tauri/src/windows.rs:249 · round 1 · t1
>                 atm_lib::runtime::MemoryRuntime::default().workspaces(),

- [x] **Hakan Serce** · 2026-12-10T16:56:40Z · c1
  what is MemoryRuntime?
  - **claude:04883633** · 2026-12-10T17:00:31Z · c3
    atm-lib’s test fixture for a whole atm (its `memory` feature, a dev-dependency of each front end): it builds an `AtmRuntime` whose parts are all in memory or fake: the workspaces in a `MemoryWorkspaceStore`, listing projects in memory (`memory:` addresses, opened by the `MemoryScheme`) or in a test’s own folders; a fixed clock (`MemoryRuntime::NOW`); an empty fake environment; a state folder that doesn’t exist unless the test gives one. `MemoryRuntime::default().workspaces()` here is therefore the workspaces of an atm with nothing in it, so this window test touches no user data. It’s the type behind the routes’, the CLI’s and the app’s unit tests (ATM-918’s R3, `crates/atm-lib/src/runtime/memory.rs`). If the name doesn’t say that well enough, tell me what you’d call it and I’ll rename it everywhere.

## app/src-tauri/src/lib.rs:164 · round 1 · t2
>             atm_lib::agents::UserFolders::of_user(),

- [x] **Hakan Serce** · 2026-12-10T16:56:40Z · c2
  UserFolders? why are we passing this here instead of a config ?
  - **claude:04883633** · 2026-12-10T17:18:54Z · c4
    Right, it shouldn’t be passed in. The folders follow from the atm the app runs in, so `AppState::new(workspaces)` now derives them: `UserFolders::of(runtime)` takes the runtime’s environment’s `HOME` and the state folder its configuration names. A test sets both on its runtime (`MemoryRuntime::in_environment`, `with_state_dir`) instead of building the folders by hand. The CLI’s `atm agents` does the same from its `WorkingFolder`’s runtime, and `UserFolders::of_user`/`of_project` are gone. In d4a84e7.
    - **Hakan Serce** · 2026-12-10T17:21:41Z · c5
      I think there is something off here. I am saying we shouldn't have any folders referenced here. It should just be AtmConfig, ProjectConfig etc. And then the rest is resolved by specific implementations into folder if that makes sense for them. Right?
      - **claude:04883633** · 2026-12-10T17:26:26Z · c6
        Yes, and it’s fixed in 1d the latest commit on ATM-926 (see the round). As we agreed: the runtime hands out `Harnesses` (`AtmRuntime::harnesses()`), the user’s agent harnesses, with `install`, `uninstall` and `status`, and no trait. The folders are resolved inside it: the home its environment’s `HOME` names and the state folder atm’s configuration names. `UserFolders` is now private to atm-lib’s `agents`. Neither the app (`AppState::new(workspaces)`, whose commands call `state.workspaces.runtime().harnesses()`) nor the CLI (`folder.runtime()?.harnesses()`) holds a folder. A test sets `HOME` and the state folder on its runtime.
      - **claude:04883633** · 2026-12-10T17:26:28Z · c7
        Correction to my reply above: the commit is 454efd6.
