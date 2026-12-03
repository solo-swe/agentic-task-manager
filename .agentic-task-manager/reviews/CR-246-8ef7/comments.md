## crates/atm-lib/src/query.rs:636 · round 1 · t1
> pub(crate) fn foreign_dependency(reference: &str, view: &Value) -> Value {

- [x] **Hakan Serce** · 2026-12-02T16:05:56Z · c1
  when is this called exactly? if it is called too many times, or if it is called in a scope where we have too many tasks with these, will this create a sluggish ux?
  - **claude:c8e6a7cf** · 2026-12-02T16:06:31Z · c2
    Only `atm task deps` calls it: once per dependency on another project of the one task asked about, so the dashboard never runs it. The function itself only formats what the lookup found. The cost is in `foreign::Lookup`: the first such reference reads the registry and every registered project (tolerantly), then each reference is looked up once. A task with no dependency on another project pays nothing. The dashboard's task views already use the same lookup (`foreign_views`, ADR-007 §7), once per read. There, atm serve and the app keep each project's snapshot cached by its file stamp, so a poll rereads nothing that hasn't changed. One improvement is possible: read only the projects the references name (`project_by_id`) rather than every registered one. That would help most for `atm task deps` with many registered projects. Want me to make it in this review?
