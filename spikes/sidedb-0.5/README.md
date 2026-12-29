# sidedb 0.5's spike (ATM-1226)

Puts sidedb 0.5.0, from crates.io, through what atm needs from it: [0.4's spike](../sidedb-0.4/) on 0.5's API, with a
section for what 0.5 adds (unsettled clashes listed and settled, a feed that tells of recovery, search by kind and in
lists) and one opening a store 0.4 wrote: [the report](../../docs/sidedb-0.5-spike.md). A workspace of its own,
outside atm's, never built by CI.

    cargo run --release --manifest-path spikes/sidedb-0.5/Cargo.toml -- <an empty work folder>

It needs git on the PATH, and makes bare remotes and clones of them in the folder given. One section alone:
`-- <section> <folder>`, where the section is `stats`, `feeds`, `agents`, `incremental`, `links`, `events`,
`aggregates`, `revisions`, `writes`, `probe` (where a call's cost comes from), `pages` (0.4's paged reads) or `new`
(what 0.5 adds); `-- push <folder> <items>` for the pushes and pulls; `-- reads` for one item's read, in memory;
`-- old <repository>` to open a store an older sidedb wrote (0.4's spike's `-- stats <folder>` writes one, in
`<folder>/stats`).
