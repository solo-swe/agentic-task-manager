## crates/atm-common/src/project_record.rs:112 · round 1 · t1
>     pub fn meta(&self) -> Option<&Map<String, Value>> {

- [x] **Hakan Serce** · 2026-12-10T17:46:13Z · c1
  We should have ProjectInfo as a strongly typed object instead of Option<&Map<String, Value>>
  - **claude:04883633** · 2026-12-10T17:46:32Z · c2
    Agreed: ATM-934. `meta` becomes a typed `ProjectInfo`, using the same approach ATM-932 takes for `Task`: serde only, unknown fields kept in their place, a wrongly typed field read as absent and written back unchanged. Its values are typed too: the project’s own ID, its key, its statuses, and times as `Instant`. `ProjectRecord::meta() -> Option<&Map<String, Value>>` becomes `info() -> &ProjectInfo`, the record’s setting methods use its fields, and the REST snapshot serializes it, so the dashboard sees the same JSON. It comes after ATM-932, since they share the approach.
