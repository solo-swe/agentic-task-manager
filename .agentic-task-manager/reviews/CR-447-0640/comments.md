## docs/sidedb-0.2-spike.md:17 · round 1 · t1
> **The cost:** every call now costs about 3 ms in a database of 10,000 tasks, a read of one item included, against

- [x] **Hakan Serce** · 2026-12-18T18:34:16Z · c1
  Do we know why?
  - **claude:04883633** · 2026-12-18T18:58:46Z · c6
    Yes, now. It is traced from sidedb's source at `v0.2.0` on GitHub, and measured with a new probe (section 18b):

    - **Every call checks whether a sync is due,** a read too (0.2's changelog: "every method syncs first when one is due"). 0.1's reads and writes didn't.
    - **That check first reconciles deletions,** before it looks at the sync mode. With no deletion in force, `deletion::due` still reads and decodes every item's version (`db::versions`, `SELECT id, version FROM items`). That is the part that grows: after a push, with sync manual, a read costs 0.43 ms at 1,000 tasks, 2.7 ms at 10,000 and 9.1 ms at 30,000, about 0.3 µs an item.
    - **Then it scans the change log since the last push** (`db::schedule`, no index on `source`). That part goes once the database has pushed: 3.1 → 2.7 ms at 10,000, 15.8 → 9.1 ms at 30,000.

    The report says this now, and *For sidedb* 1 proposes the fix: decide deletions from the deletion record alone, check the sync mode first, and index the log. Not filed yet: it goes to sidedb's inbox on your word.
    - **Hakan Serce** · 2026-12-18T19:04:35Z · c13
      File it
      - **claude:04883633** · 2026-12-18T19:05:12Z · c14
        Filed as **SDB-IN-9** in sidedb's inbox: the per-call cost with the Linux and Windows numbers (0.43 / 2.7 / 9.1 ms on Linux, 0.74 / 8.7 / 27 ms on Windows, at 1,000 / 10,000 / 30,000 items), the traced cause, and the three proposed fixes. The report's *For sidedb* 1 says it is filed.

## docs/sidedb-0.2-spike.md:27 · round 1 · t2
>   - **Windows:** not run this time (*What it didn't cover*). 0.1's worst number was Windows' first push: 57 s, for

- [x] **Hakan Serce** · 2026-12-18T18:36:03Z · c2
  How come this is not measured. This is tpotentially the biggest fix. We should test it right away
  - **claude:04883633** · 2026-12-18T19:00:57Z · c10
    Measured now, in the Windows VM 0.1 ran in, scanned by Defender and with the folder excluded. At 10,000 tasks:

    - **First push: 1.2 s, from 57 s** (27.5 s excluded in 0.1). Defender makes no difference to it any more: one `fast-import` leaves it no loose objects to scan. SDB-IN-1 did its job.
    - **Small pushes:** 0.7 s for one change or for 100 (0.1: 0.84 s and 2.0 s). What is left is git's start-up on Windows, about 0.3 s a process; the rest of SDB-IN-2 (fewer processes per sync) is where Windows gains next.
    - **First pull: 7.2 to 7.9 s, unchanged** (0.1: 7.5 s). It happens once per clone.
    - **The per-call cost is about three times Linux's:** 8.7 ms at 10,000, 27 ms at 30,000. So c1's fix matters more on Windows.

    The report has a Windows table beside 0.1's now (section 18, *On Windows*), and the summary and the SDB-IN table say it too.

## docs/sidedb-0.2-spike.md:109 · round 1 · t3
> | 1,000 links, one write each | 0.37 s | 4.5 to 4.6 s |

- [x] **Hakan Serce** · 2026-12-18T18:38:54Z · c3
  Why is this jump? Are we using aggregations?
  - **claude:04883633** · 2026-12-18T18:58:47Z · c7
    No aggregates there: section 6's tasks derive only `ready`. Each of the 1,000 writes is one call into a database of 10,000 tasks, so it pays c1's per-call cost (about 2.7 to 3.1 ms: every item's version read by the deletion check), plus deriving `ready` on the task linked to (about 1 ms more than a plain status change). 1,000 × 4.5 ms is the 4.5 s. With c1 fixed, it should come back near 0.1's.

    The report now explains this under the table (*The largest jumps*).

## docs/sidedb-0.2-spike.md:111 · round 1 · t4
> | Query `status = todo` (2,000) | 1.4 ms (IDs) | 56 to 60 ms (items) |

- [x] **Hakan Serce** · 2026-12-18T18:39:33Z · c4
  A bigger one here. Need to understand why.
  - **claude:04883633** · 2026-12-18T18:58:48Z · c8
    Two causes:
    - **Mostly what a query returns.** 0.1's query returned the 2,000 IDs (1.4 ms). 0.2's returns the 2,000 items, loaded, with no IDs-only form. Loading the same 2,000 took 42 to 46 ms in 0.1 too, so most of the 56 to 60 ms is that load, which a query now always does.
    - **Plus one call's cost** (c1: about 3 ms at 10,000).

    For atm that means: no counting by queries. Aggregates and events give the counts without loading anything, and a query that counts or returns IDs is proposed to sidedb (*For sidedb* 2). The report explains this under the table now.
    - **Hakan Serce** · 2026-12-18T19:02:25Z · c11
      We need to fix this. Add a request tosidedb to allow id only queries for higher speed operations.
      - **claude:04883633** · 2026-12-18T19:03:28Z · c12
        Filed as **SDB-IN-8** in sidedb's inbox: a query that returns only IDs, or a count, answered from the index without loading the items (`Items::ids(&Query)` and `Items::count(&Query)`). It gives the numbers (56 to 60 ms for 2,000 matches against 0.1's 1.4 ms; 200 ms to count 10,000) and what atm needs it for (a filter's count, and operations that need the set before reading a few). The report's *For sidedb* 2 says it is filed now. The other proposals stay unfiled until you say so.

## docs/sidedb-0.2-spike.md:128 · round 1 · t5
> | A sprint's counts: queries; events | 1.6 ms; 4 ms | 59 to 61 ms; 3.1 ms by group |

- [x] **Hakan Serce** · 2026-12-18T18:41:10Z · c5
  His one is a huge jump as well needs explanation
  - **claude:04883633** · 2026-12-18T18:58:48Z · c9
    The same cause as c4: a sprint's four counts by queries are four queries, each loading every matching task of the sprint (up to 2,000), where 0.1 returned IDs. So 1.6 → 59 to 61 ms.

    The same counts without loading anything:
    - **aggregates:** kept on the sprint as tasks change, read with it, 0.3 ms more per write;
    - **events by group:** 3.1 ms for a sprint.

    That is why *What it changes* 1 has atm count with aggregates and events, never queries. The report explains the jump under the table now.
