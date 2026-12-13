## docs/test-reports/ATM-985/report.md:1 · round 2 · t1
> # Test report: ATM-985, a new document in split view

- [x] **Hakan Serce** · 2026-12-13T21:27:28Z · c1
  screenshots are not shown properly just a placeholder (broken image icon)
  - **claude:04883633** · 2026-12-13T21:30:06Z · c3
    Found it, and it's a bug in atm, not in the report. This round is a round of the review's own commits (ATM-786). atm rebuilds its tree from the round before plus the round's text diff, and binary files aren't carried in that diff. So the PNGs this round added are neither listed in the round nor in its tree, and the rendered report asks for images at a revision that doesn't have them (404). A review's first round, opened with a range, reads the head commit's whole tree, which is why the screenshots in CR-373 show. The same happens to the reports added in later rounds of CR-366, CR-368 and CR-370. I'm asking you in the session whether to fix it now. The PNGs are in commit c7641d2 meanwhile.
    - **Hakan Serce** · 2026-12-13T22:46:48Z · c4
      so, are you saying it will be fixed in the next release? I can test with the dev server if that is the case.
      - **claude:04883633** · 2026-12-13T22:47:01Z · c5
        Yes. It's fixed in ATM-1027, which ships in 0.50.0, and nothing in this review has to change: atm now takes a round's binary files from the review's own commits when it rebuilds the round, including rounds recorded before the fix.

        I checked it with this branch's atm on a private state folder. This review's three screenshots load, and the Diffs list the PNGs too. The same goes for CR-366 and CR-370. That server is still running at http://localhost:8790/projects/cb66fd8c/reviews/CR-365 if you want a look now. The dev server works too, once you've pulled ATM-1027's commit and run `cargo build`.

## (the review) · round 2 · t2
- [x] **Hakan Serce** · 2026-12-13T21:30:00Z · c2
  fix screenshots please
