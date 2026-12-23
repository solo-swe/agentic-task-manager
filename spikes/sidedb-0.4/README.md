# sidedb 0.4's spike (ATM-1206)

Puts sidedb 0.4.0, from crates.io, through what atm needs from it: [0.3's spike](../sidedb-0.3/) on 0.4's paged API,
with a section for what 0.4 adds (paged reads, a list by time from an index, an item's history at 1,000 revisions) and
one opening a store 0.3 wrote: [the report](../../docs/sidedb-0.4-spike.md). A workspace of its own, outside atm's,
never built by CI.

    cargo run --release --manifest-path spikes/sidedb-0.4/Cargo.toml -- <an empty work folder>

It needs git on the PATH, and makes bare remotes and clones of them in the folder given. One section alone:
`-- <section> <folder>`, where the section is `stats`, `feeds`, `agents`, `incremental`, `links`, `events`,
`aggregates`, `revisions`, `writes`, `probe` (where a call's cost comes from) or `pages` (0.4's paged reads);
`-- push <folder> <items>` for the pushes and pulls; `-- reads` for one item's read, in memory; `-- old <repository>`
to open a store an older sidedb wrote (0.3's spike's `-- stats <folder>` writes one, in `<folder>/stats`).
