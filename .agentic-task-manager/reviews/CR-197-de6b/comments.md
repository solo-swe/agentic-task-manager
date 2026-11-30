## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-11-30T22:41:05Z · c1
  The color chooser popup shows after the board vertically, instead of on top of it
  - **claude:c8e6a7cf** · 2026-11-30T22:48:38Z · c2
    Fixed in a60138f: the legend item had no positioned box, so the menu took `top: 100%` from an ancestor far below. It now opens just under its swatch, over the board. The e2e test checks where it opens. The checks, the board specs and the full e2e (664) pass.
