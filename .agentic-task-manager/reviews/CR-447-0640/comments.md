## docs/sidedb-0.2-spike.md:17 · round 1 · t1
> **The cost:** every call now costs about 3 ms in a database of 10,000 tasks, a read of one item included, against

- [ ] **Hakan Serce** · 2026-12-18T18:34:16Z · c1
  Do we know why?

## docs/sidedb-0.2-spike.md:27 · round 1 · t2
>   - **Windows:** not run this time (*What it didn't cover*). 0.1's worst number was Windows' first push: 57 s, for

- [ ] **Hakan Serce** · 2026-12-18T18:36:03Z · c2
  How come this is not measured. This is tpotentially the biggest fix. We should test it right away

## docs/sidedb-0.2-spike.md:109 · round 1 · t3
> | 1,000 links, one write each | 0.37 s | 4.5 to 4.6 s |

- [ ] **Hakan Serce** · 2026-12-18T18:38:54Z · c3
  Why is this jump? Are we using aggregations?

## docs/sidedb-0.2-spike.md:111 · round 1 · t4
> | Query `status = todo` (2,000) | 1.4 ms (IDs) | 56 to 60 ms (items) |

- [ ] **Hakan Serce** · 2026-12-18T18:39:33Z · c4
  A bigger one here. Need to understand why.

## docs/sidedb-0.2-spike.md:128 · round 1 · t5
> | A sprint's counts: queries; events | 1.6 ms; 4 ms | 59 to 61 ms; 3.1 ms by group |

- [ ] **Hakan Serce** · 2026-12-18T18:41:10Z · c5
  His one is a huge jump as well needs explanation
