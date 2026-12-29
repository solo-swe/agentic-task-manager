# sidedb 0.8's spike (ATM-1377)

Puts sidedb 0.8.0, from crates.io, through what atm needs from it: [0.7's spike](../sidedb-0.7/) on 0.8's API, with a
section for what 0.8 adds (updates that name the item version they were made from, health checks) and one opening a
store an older sidedb wrote: [the report](../../docs/sidedb-0.8-spike.md). A workspace of its own, outside atm's,
never built by CI.

    cargo run --release --manifest-path spikes/sidedb-0.8/Cargo.toml -- <an empty work folder>

It needs git on the PATH, and makes bare remotes and clones of them in the folder given. One section alone:
`-- <section> <folder>`, where the section is `stats`, `feeds`, `agents`, `incremental`, `links`, `events`,
`aggregates`, `revisions`, `writes`, `probe` (where a call's cost comes from), `pages` (0.4's paged reads), `new05`
(what 0.5 added), `new06` (what 0.6 added), `new07` (what 0.7 added) or `new` (what 0.8 adds); `-- push <folder>
<items>` for the pushes and pulls; `-- reads` for one item's read, in memory; `-- old <repository>` to open a store an
older sidedb wrote (0.7's spike's `-- stats <folder>` writes one, in `<folder>/stats`).
