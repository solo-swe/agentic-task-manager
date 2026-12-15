# Spike: Loro carries sidedb, the item store (ATM-1065)

The program behind [the spike's report](../../docs/item-store-spike.md), kept as it ran. It isn't part of atm's
workspace: it has a workspace of its own, CI never builds it, and atm depends on nothing in it.

Run it from the repository's root, with the number of items to measure (10,000 by default):

```sh
cargo run --release --manifest-path spikes/loro-item-store/Cargo.toml -- 10000
```

It prints `PASS` or `FAIL` for each of the five checks, then the measurements, and exits non-zero when a check fails.
Its SQLite file is a temporary one, deleted when it ends.
