## crates/atm-lib/src/state/tests.rs:31 · round 1 · t1
>         agent.map(Actor::named).as_ref(),

- [x] **Hakan Serce** · 2026-12-10T17:18:38Z · c1
  looks weird? what is agent.map() doing?
  - **claude:04883633** · 2026-12-10T17:20:05Z · c2
    It converted the agent’s name, passed as text, into an `Actor` inside the helper: `Option<&str>` → `Option<Actor>` (`Actor::named`) → `Option<&Actor>`, since `change_status` takes an `Option<&Actor>`. That was a leftover from before ATM-923 typed who acts. Fixed in eeb7921: the helper takes an `Option<&Actor>` and the callers name the actor (`Some(&Actor::named("bob"))`; the review-mode table holds `Actor`s). Its sibling `run_in`, which had the same conversion and was only ever given `None`, no longer takes an actor at all.
