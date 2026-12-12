## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-12T04:59:17Z · c1
  text vs color selection needs to be replaced with a modern UI, needs polishing, and we can also choose the specific color for each
  - **claude:04883633** · 2026-12-12T05:05:45Z · c2
    Agreed. I'll do it right after ATM-964, which moves this list to Settings ▸ View ▸ Cards:

    - The Text / Color dropdown becomes a two-way segmented switch on each chip's row, each half showing what the card would draw (the word, or the swatch), and the sample card beside it follows.
    - A chosen color for each: a row of swatches (the theme's palette) under the chip once it is set to Color, plus "Automatic" for today's color.

    One question on "each": the chip as a whole (all labels in one color you pick, all components in another), or each label and component on its own (ux green, api blue)? The second is per project, as the labels are the project's; I'd keep it per person, like the rest of Customization. Unless you say otherwise I'll do the second, per person, with Automatic for any you haven't picked.
