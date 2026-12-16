---
md:
  import:
    - from: "@comp-markdown/timeline@1"
      names: [timeline, event]
    - from: "@comp-markdown/graphviz@1"
      names: [graphviz]
---

# Packs from npm

atm bundles neither `@comp-markdown/timeline` nor `@comp-markdown/graphviz`: this document imports them, and the
viewer fetches them from registry.npmjs.org through atm's registry proxy (CR-430).

## A definition pack: timeline

::: timeline
::: event {date=1897 title="The harbour wall"}
Built in a single summer, of granite from the quarry.
::: /event

::: event {date=2024 title="The lamps come back" tone=accent}
All forty of them, restored.
::: /event
::: /timeline

## A code pack: Graphviz

```dot {alt="Draft, then review, then published"}
digraph {
  rankdir=LR
  Draft -> Review -> Published
}
```
