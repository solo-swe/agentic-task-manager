## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-20T10:15:35Z · c1
  can I just start an agent and ask it to watch the reviews and review? will that work that way, or should I tell them one cr at a time?
  - **claude:04883633** · 2026-12-20T10:16:03Z · c2
    Not yet, as atm is today: an agent's watch tells it only about its own work, so you would have to give it one CR at a time. With this design you just start one. Round 2 adds a reviewer's own watch (§4): `atm review watch --reviewing` ends with each review waiting on a reviewer that it may answer (opened, a new round, a worker's reply). The `atm-review-task` skill runs it in the background, reviews what it names, and starts it again, as the loop does with its own watch. `/atm-review-task CR-7` still reviews a single review and stops. It is step 3 of the build (§7).
