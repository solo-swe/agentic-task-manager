## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-19T04:28:11Z · c1
  Checked 0.3 analysis?
  - **claude:04883633** · 2026-12-19T04:29:06Z · c2
    No, not until now: I wrote the ADR before the 0.3 spike (ATM-1126). It's in round 2 (2e49d39):
    - **Context:** the 0.3 spike joins the list. 0.3 fixes 0.2's two findings: a call costs 0.03 to 0.3 ms at any size, and a query counts or lists IDs without loading items. The 0.2 spike reads "approved in CR-447", not "in review".
    - **§3, counts:** they stay aggregates. Queries would now do too, but an aggregate is read with its sprint and is right across clones, as the 0.3 report recommends. A filter's count and long lists use `Items::count` and `Items::ids`.
    - **§8:** SDB-IN-8 and SDB-IN-9 were filed after 0.2 and are answered by 0.3.
    - **Consequences:** the "a call's cost grows with the database" cost is gone. What's left is Windows, to be measured again (A11), as 0.2's cost was three times Linux's there.

    Nothing else in 0.3 touches the ADR: sync, undo, the resolve rules and the feed are as 0.2 left them. The version to pin stays §8's rule (exact while 0.x); the ADR doesn't name one.

## docs/adr/ADR-017-atm-on-sidedb.md:1 · round 2 · t2
> # ADR-017: atm keeps a project's tasks and reviews in sidedb, as a choice beside today's stores

- [x] **Hakan Serce** · 2026-12-19T04:35:52Z · c3
  Inbox items as well, right?
  - **claude:04883633** · 2026-12-19T04:36:20Z · c4
    Yes. ADR-013 §1.1 keeps the inbox on the task store, and the kind was in §3, but the ADR never said so. Round 3 (b33509d) says it in the title, the problem and §1: on a project whose store is items, inbox items and their threads are inbox_item items in the same database, linked to the tasks they became, and inbox.json and inbox-archive.json go. The InboxStore trait stays, and atm db convert moves the inbox with the tasks.

## docs/adr/ADR-017-atm-on-sidedb.md:185 · round 3 · t3
>   - **Git is slower on Windows:** 0.1's first push of 10,000 tasks took 57 s there (1.1 s on Linux). 0.2 writes a push

- [x] **Hakan Serce** · 2026-12-19T04:38:08Z · c5
  This is old. Check the 0.3 analysis report and update
  - **claude:04883633** · 2026-12-19T04:38:42Z · c6
    Right, it was 0.1 and 0.2. Round 4 has the 0.3 report’s numbers. Linux: first push of 10,000 tasks 0.43 s, a push of one change 0.048 s, a pull of one 0.041 s, a new clone’s first pull 1.85 s, which 0.3 left as 0.2 had it. Windows: only 0.1’s 57 s exists, from before pushes were one pack, so 0.2 and 0.3 are still to measure there (A11), with the probe ready for the VM. I went through the rest for 0.3 as well: §6’s sync schedule says 0.3 keeps it and the never-syncing handle is still unfiled, §7 reads since 0.2, §8 adds 0.3’s one breaking change, and the call-cost bullet adds the server’s 28 ms.
