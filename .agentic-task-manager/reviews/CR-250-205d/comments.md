## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-02T16:11:20Z · c1
  This request is not for font size increase/decrease. This is more like MS Words zoom in print layout, zoom in to the page, we could even consider things like fit to width, fit page in addition to zoom/pan.

  Font scaling for the zoom might work in a different layout where we don't show page rectangle. We don't have that yet, though.
  - **claude:c8e6a7cf** · 2026-12-02T16:11:31Z · c2
    Understood: the page rectangle scales as a whole, its text laid out as at 100% (no reflow), like Word's print layout. The plan for round 2: the page is scaled with a transform, so lines break where they do at 100%. When it is larger than the viewer, it scrolls both ways (pan, and drag to pan on the free space). Beside − / % / + come **Fit width** (the page fills the viewer's width) and **Fit page** (the whole page height fits, for a page of one part; a long document fits its width). ⌘0 goes back to 100%. The margin gutter and the comment markers scale with the page, so they stay beside their lines. Kept per viewer as now. Say if fit should be the default when a document opens.
