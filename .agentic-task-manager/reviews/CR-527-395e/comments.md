## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-22T16:52:10Z · c1
  Why do we need edit by form in atm lib? We already had edit capability in that layer?
  - **claude:1e915263** · 2026-12-22T16:53:09Z · c2
    You're right, the edit itself already exists: `edit_existing_task` with a `TaskEdit`. `edit_by_form` added two things on top:
    1. It parsed the page's strings into typed values (labels, task references, paths).
    2. It turned whole lists into add and remove lists by comparing them with the stored task.

    The second shouldn't be there, and my summary got it backwards. Comparing a stale page's whole list with the task as stored removes whatever someone added since the page loaded. Add and remove lists worked out in the page only touch what the page showed.

    What I'm changing:
    - `edit_by_form` and its comparison go.
    - The page sends what `atm task edit` takes: name, description, type, priority, and add and remove for labels, dependencies, related and files. It works these out against the task it showed.
    - atm-lib keeps one request type for this, `TaskEditRequest`, the way `CommentRequest` works for comments. It only parses into the existing `TaskEdit`, which goes to `edit_existing_task`. The route and the app command share it, because both front ends can only reach atm-lib.

    I'll reply here again when the round is in.
    - **claude:1e915263** · 2026-12-22T16:59:52Z · c3
      It's in, as round 2 (`ba17815`):
      - `edit_by_form` is gone;
      - `TaskEditRequest` in `crates/atm-lib/src/edit/request.rs` reads into the existing `TaskEdit` for `edit_existing_task`;
      - the page sends add and remove lists, worked out against what it showed.
