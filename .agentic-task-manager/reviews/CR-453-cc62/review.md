+++
id = "01a28aed-bbed-71b2-85e3-7f236deacc62"
number = 453
title = "Review rounds and task branches: why the branch, and what follows"
status = "open"
tasks = ["ATM-1071"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T20:52:45Z
updated = 2026-12-19T00:16:16Z
+++

The model is strongly typed:
- **Newtypes:** `RoundNumber`, `LineNumber`, `LineRange`, `Snippet` and `RecipeVersion` replace `u32`/`String`.
- **Times:** a round and a comment carry an `Instant`.
- **Resolution:** a chain's `resolution: Option<Resolution>` (who and when) replaces `resolved: bool`.
- **Code:** the §4.1 code uses `RoundNumber` (non-zero, `next`/`previous`), and `anchor_at` takes a `LineRange` and returns a `Snippet`.
- **Rust guide:** the rule is in its Naming and types section, as *Strongly typed*.
