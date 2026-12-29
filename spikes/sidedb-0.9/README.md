# sidedb 0.9's spike (ATM-1405)

Puts sidedb 0.9.0, from crates.io, through what atm needs from it: [0.8's spike](../sidedb-0.8/) on 0.9, unchanged
but for a section for what 0.9 adds (a `Repository::status` that never syncs, OR in queries) and section 22's heading:
[the report](../../docs/sidedb-0.9-spike.md). A workspace of its own, outside atm's, never built by CI.

    cargo run --release --manifest-path spikes/sidedb-0.9/Cargo.toml -- <an empty work folder>

It needs git on the PATH, and makes bare remotes and clones of them in the folder given. One section alone:
`-- <section> <folder>`, where the section is `stats`, `feeds`, `agents`, `incremental`, `links`, `events`,
`aggregates`, `revisions`, `writes`, `probe` (where a call's cost comes from), `pages` (0.4's paged reads), `new05`
(what 0.5 added), `new06`, `new07`, `new08` (what 0.6, 0.7 and 0.8 added) or `new` (what 0.9 adds); `-- push <folder>
<items>` for the pushes and pulls; `-- reads` for one item's read, in memory; `-- old <repository>` to open a store an
older sidedb wrote (0.8's spike's `-- push <folder> 10000` writes one, in `<folder>/p`).
