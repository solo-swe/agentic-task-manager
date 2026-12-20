# sidedb 0.3's spike (ATM-1126)

Puts sidedb 0.3.0, from crates.io, through what atm needs from it: [0.2's spike](../sidedb-0.2/) on 0.3, counting
and listing IDs with 0.3's `Items::count` and `Items::ids` where 0.2 loaded every match, and measuring again what a
call costs: [the report](../../docs/sidedb-0.3-spike.md). A workspace of its own, outside atm's, never built by CI.

    cargo run --release --manifest-path spikes/sidedb-0.3/Cargo.toml -- <an empty work folder>

It needs git on the PATH, and makes bare remotes and clones of them in the folder given. One section alone:
`-- <section> <folder>`, where the section is `stats`, `feeds`, `agents`, `incremental`, `links`, `events`,
`aggregates`, `revisions`, `writes` or `probe` (where a call's cost comes from: reads before and after a push, at
1,000, 10,000 and 30,000 tasks); `-- push <folder> <items>` for the pushes and pulls; `-- reads` for one
item's read, in memory.
