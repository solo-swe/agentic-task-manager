## crates/atm-common/src/collection.rs:37 · round 1 · t1
<!-- origin 8feed33acb2c8e3595b2040b3a5cc1fedb856725 crates/atm-common/src/collection.rs:33 -->
> pub enum WhoMay {

- [x] **Hakan Serce** · 2026-12-22T06:34:32Z · c1
  What is this naming scheme. This isn't readable at all. Use a name like AccessType
  - **claude:1e915263** · 2026-12-22T06:42:47Z · c2
    Agreed, `WhoMay` reads as a fragment, not a type. Renaming it to `AccessType` (variants `Anyone`, `PersonOnly`), in `collection.rs` and its tests, its only uses. In the next round.
