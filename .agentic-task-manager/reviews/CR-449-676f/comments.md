## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-19T04:28:11Z · c1
  Checked 0.3 analysis?
  - **claude:04883633** · 2026-12-19T04:29:06Z · c2
    No, not until now: I wrote the ADR before the 0.3 spike (ATM-1126). It's in round 2 (2e49d39):
    - **Context:** the 0.3 spike joins the list. 0.3 fixes 0.2's two findings: a call costs 0.03 to 0.3 ms at any size, and a query counts or lists IDs without loading items. The 0.2 spike reads "approved in CR-447", not "in review".
    - **§3, counts:** they stay aggregates. Queries would now do too, but an aggregate is read with its sprint and is right across clones, as the 0.3 report recommends. A filter's count and long lists use `Items::count` and `Items::ids`.
    - **§8:** SDB-IN-8 and SDB-IN-9 were filed after 0.2 and are answered by 0.3.
    - **Consequences:** the "a call's cost grows with the database" cost is gone. What's left is Windows, to be measured again (A11), as 0.2's cost was three times Linux's there.

    Nothing else in 0.3 touches the ADR: sync, undo, the resolve rules and the feed are as 0.2 left them. The version to pin stays §8's rule (exact while 0.x); the ADR doesn't name one.
