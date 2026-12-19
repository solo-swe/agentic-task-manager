## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-19T08:23:13Z · c1
  Do not overinvest into this, two things will make this obsolete: 1- the new ADR, 2- sidedb
  - **claude:04883633** · 2026-12-19T08:23:56Z · c2
    Understood. ATM-1134 stays as it is: one cache of each round's tree for one page load, about 60 lines. I'm dropping the two follow-ups I listed: keeping trees across loads, and a bench case for the review route. ADR-018 removes rebuilt trees altogether (a round is one commit), and sidedb will hold what the page reads.
