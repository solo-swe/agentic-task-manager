# sidedb 0.1's spike (ATM-1108)

Puts sidedb 0.1.0, from crates.io, through what atm needs from it: [the report](../../docs/sidedb-0.1-spike.md). A
workspace of its own, outside atm's, never built by CI.

```sh
cargo run --release --manifest-path spikes/sidedb-0.1/Cargo.toml -- <an empty work folder>
```

It needs git on the PATH, and makes a bare remote and clones of it in the folder given.
