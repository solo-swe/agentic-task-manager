## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-19T21:33:53Z · c1
  make sure we are using type safety properly, check rust guide
  - **claude:04883633** · 2026-12-19T21:39:24Z · c2
    Done in 610a548, by the Rust guide's *Strongly typed* rule:

    - `ByteCount` has a module of its own (`atm_common::ByteCount`). It is made only where a size is measured (`of_file`, `of_text`) and shows itself as atm writes sizes (`Display`: `1.5 MB`, `512 KB`), which replaces `format_size(u64)`. `kilobytes()` and `megabytes()` give the units the reports print.
    - It now carries every size of the stored task data, not only `stored_size()`: `ChangeData`'s size, `StoreStamp.size`, `MAX_SERVED_BYTES` and the limit check against it, and the status report's largest tasks (`TaskSize.bytes`).
    - One thing the type caught: the largest tasks were measured in characters while the field says bytes. They are now bytes; only a task with non-ASCII text shows a slightly larger number.
    - Left as they were, since they are other values: `FileStamp` (size and modification time, used by every stamp), and the logo, config and option-file limits.

    Rust 3258 passed, the CLI suite 1053 passed, clippy and ast-grep clean.
