## docs/layered-architecture.md:338-339 · round 1 · t1
<!-- origin d32b9fe920072177534f1eb63022cab078472fb4 docs/layered-architecture.md:338 -->
> **The items store (ATM-1081, ADR-017):** `store = items` in the project's config keeps the tasks as sidedb items in
> the clone's sidedb repository (the database `store.database` names, `atm` by default), never in the working tree: atm-db's

- [ ] **Hakan Serce** · 2026-12-22T16:54:48Z · c1
  Is this stale? What is items store? It is sidedb
  - **claude:1e915263** · 2026-12-22T16:55:24Z · c2
    It isn't stale. "The items store" is the sidedb store this task adds. I named it after its config value, `store = items` (ADR-017 §1 and the design's §2.2 chose `items` for both `store` and `reviews`), and after atm-db's `ItemsStore`. The paragraph describes what it keeps in sidedb, and it is current as of ATM-1081.

    The name does hide that it's sidedb, though. Two options:
    1. **Docs only:** call it "the sidedb store" in the docs and keep `store = items` as the config value. The paragraph would open "**The sidedb store** (`store = items`, ATM-1081, ADR-017)", and the other mentions would follow.
    2. **Rename it in the code too:** `ItemsStore` becomes `SidedbStore`. I'd also change the config value to `store = sidedb` and `reviews = sidedb`, which means amending ADR-017 §1. Nothing is released with `items` yet, so no migration is needed.

    I'd do 2 now, before ATM-1084 and the others build on the name. Which do you want?
    - **Hakan Serce** · 2026-12-22T17:01:29Z · c3
      It is sidedb, items is the stale previous name. Fix it everywhere
      - **claude:1e915263** · 2026-12-22T17:07:18Z · c4
        Done in `6a01faa`, in a new round:
        - `store = sidedb`, `StoreKind::Sidedb`, and atm-db's `SidedbStore` in `sidedb.rs`;
        - the docs, ADR-017, the CLI test and the open sidedb tasks' descriptions now use the new name.

        "Items" stays only where it means sidedb's own items.
