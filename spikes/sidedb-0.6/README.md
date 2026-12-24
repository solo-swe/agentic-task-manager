# sidedb 0.6's spike (ATM-1248)

Puts sidedb 0.6.0, from crates.io, through what atm needs from it: [0.5's spike](../sidedb-0.5/) on 0.6's API, with a
section for what 0.6 adds (atm's list and board columns ordered by a task's own fields from indexes the schema
declares, labels and components found by their elements, counts by value, the indexes added by a lens) and one opening
a store an older sidedb wrote: [the report](../../docs/sidedb-0.6-spike.md). A workspace of its own, outside atm's,
never built by CI.

    cargo run --release --manifest-path spikes/sidedb-0.6/Cargo.toml -- <an empty work folder>

It needs git on the PATH, and makes bare remotes and clones of them in the folder given. One section alone:
`-- <section> <folder>`, where the section is `stats`, `feeds`, `agents`, `incremental`, `links`, `events`,
`aggregates`, `revisions`, `writes`, `probe` (where a call's cost comes from), `pages` (0.4's paged reads), `new05`
(what 0.5 added) or `new` (what 0.6 adds); `-- push <folder> <items>` for the pushes and pulls; `-- reads` for one
item's read, in memory; `-- old <repository>` to open a store an older sidedb wrote (0.5's spike's
`-- stats <folder>` writes one, in `<folder>/stats`).
