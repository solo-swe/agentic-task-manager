## docs/windows-mermaid-freeze-prototype.md:164-165 · round 3 · t1
> To check after A, the same way: the page frozen, the frame not, the diagram drawn, and the frame's `invoke` still
> unanswered.

- [x] **Hakan Serce** · 2026-12-13T21:23:10Z · c1
  go with A
  - **claude:04883633** · 2026-12-13T21:23:24Z · c2
    Will do, going with option A: CompMD with `freezePrototype: false`, plus a plugin of ours that freezes the prototypes in the top frame only, so Mermaid's frame can draw. I'm finishing ATM-1026 (the Windows title bar) first; its Windows build in the VM will carry this change too. I'll then check MER-1's diagram in the installed app, add the "after" screenshot to the report and open the next round here.
