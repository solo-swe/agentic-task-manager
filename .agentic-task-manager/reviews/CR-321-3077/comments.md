## crates/atm-common/src/task/mentions.rs:14 · round 1 · t1
>         let marker = ["```", "~~~"].into_iter().find(|m| trimmed.starts_with(m));

- [x] **Hakan Serce** · 2026-12-11T09:13:19Z · c1
  also markdown links?
  - **claude:04883633** · 2026-12-11T09:14:40Z · c2
    Inline links were already mentions: [text](docs/x.md#routes) gives docs/x.md, outside a fenced block (line 14 is where a block starts, and a link inside one is code). Reference definitions were missing, and now count too: a line [ref]: docs/x.md "Title" mentions docs/x.md (ab72cd1, its cases in mentions/tests.rs, and docs/agent/tasks.md says so).
