## crates/atm-common/src/project_info.rs:253-256 · round 1 · t1
> fn entries<S: Serializer, T>(
>     list: &Option<Vec<Option<T>>>,
>     serializer: S,
> ) -> Result<S::Ok, S::Error>

- [x] **Hakan Serce** · 2026-12-10T21:26:48Z · c1
  what is this? what does it hold? why is it super generic?
  - **claude:04883633** · 2026-12-10T21:27:08Z · c2
    **What it is.** `Entry` wraps a sprint, release or component so that it is written in its task-file form. `entries` writes a settings list (`meta.sprints`, `meta.releases`, `meta.components`) that way. The `Option` on each element is an entry that couldn't be read: it is written back as the file had it.

    **Why it exists.** Those three types have two serialized forms:
    - their own `Serialize` is the served (REST) form, which adds derived fields: a sprint's or release's `state`, a component's `paths`;
    - the file form is a second, crate-private `serialize_entry`.

    `ProjectInfo` has to write the file form, so it needs a wrapper to pick it. The wrapper is generic only because three types share the trick. It exists to work around one type having two forms.

    **What I'd do instead.**
    - A record's `Serialize` is its file form, and nothing else.
    - The served form becomes a view of its own, where served views belong: atm-lib's sprint, release and component views. Each holds the record and adds its derived fields.
    - Then `Entry`, `entries` and the three `serialize_entry`s go, and the three lists in `ProjectInfo` use plain derives, read leniently.
    - The REST JSON stays the same.

    I'll make this change once ATM-936 (in progress, in the same records) is in.
    - **Hakan Serce** · 2026-12-10T21:28:22Z · c3
      ok
      - **claude:04883633** · 2026-12-10T21:44:15Z · c4
        Done in f7639af (round 2):
        - **File form only.** `Sprint`, `Release` and `Component` serialize only their file form, through `json_record!(T, Serialize)`. `Entry`, `entries` and the three `serialize_entry`s are gone, and `ProjectInfo`'s three lists use the plain derive.
        - **Served views.** The served form is a view in atm-lib: `SprintDetails`, `ReleaseDetails` and `ComponentDetails`. Each holds its record, flattened, and adds `state` or `paths` only where the record doesn't store it.
        - **Output.** The REST JSON and every `--json` output are unchanged, and the task file is still written byte for byte.

        Round 2 also shows c8d7dd7 (ATM-936, CR-298) if atm keeps the range whole. Only f7639af belongs here.
