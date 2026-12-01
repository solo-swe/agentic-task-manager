# Replies on inbox items (ATM-799)

**Status:** draft, for review with Hakan (inbox IN-18). §8 lists the questions to settle; §9 the tasks it would
become.

Builds on [the inbox design](inbox-design.md) (an item's states, who moves them, the routes) and ATM-772 (an item
left in another project's inbox, `from_project`).

## 1. In short

- **An item gets a thread:** replies under it, oldest first, each one of three kinds:
  - **a note:** what the one triaging decided, or has in mind ("one task for the scroll, the rest later");
  - **a question** to the requester ("which board: the project's or All's?");
  - **an answer** to a question.
- **The requester** is the item's `created_by`: a person of this project, or an agent of another project
  (`from_project`). A question is open until it is answered, and while it is, the item shows it is waiting on them.
- **Questions reach the requester** where they look: this project's inbox page and `atm project status`, or, for
  another project's requester, that project's status and its inbox page (§4).
- **The thread stays with the item** through inject, discard and the archive. A decided item still takes notes and
  answers, but no new questions: once there are tasks, questions go on the tasks.

## 2. Data model

`inbox.json`, an item's new field:

```json
{
  "id": "IN-14",
  "text": "Omniboard: need to be able to filter based on projects",
  "state": "created",
  "created_by": "Hakan Serce",
  "replies": [
    { "id": "r1", "kind": "question", "by": "claude:0f56a916", "at": "2026-11-27T23:50:00Z",
      "body": "Remembered per browser, as the board's other options, or per project?" },
    { "id": "r2", "kind": "answer", "answers": "r1", "by": "Hakan Serce", "at": "2026-11-28T08:02:11Z",
      "body": "Per browser is fine." },
    { "id": "r3", "kind": "note", "by": "claude:0f56a916", "at": "2026-11-28T08:10:40Z",
      "body": "One task, ATM-796, with *all* and *none*." }
  ]
}
```

| Field | What |
|---|---|
| `replies[].id` | `r<n>`, per item, one more than the highest; never reused (a merge that gives two the same number renumbers the later one, as items are) |
| `kind` | `note`, `question` or `answer` |
| `answers` | an answer only: the question's `id`. One answer closes its question; a later one adds to it |
| `body` | Markdown, rendered as task text is (CompMD, `safeTree`); not empty, at most 20,000 characters |
| `by`, `at` | who, as atm names actors; when, UTC; set by atm |
| `from_project` | set by atm when the reply came from another project (an agent's `--project`, ATM-772) |

- **A question's state is derived:** open while no answer names it. An item is **waiting on the requester** while it
  is `created` and has an open question. Nothing is stored for either.
- **Limits:** at most 200 replies per item. The schema (`inbox.schema.json`) and the generated types get the field.
- **The merge driver** merges an item's replies by `id`, as it merges items, so two clones replying at once both keep
  theirs.

## 3. Who may write what

| Kind | Who | While |
|---|---|---|
| note | a person of the project; an agent of the project (the triage skill: its proposals and decisions) | any state |
| question | a person of the project; an agent of the project, in a triage session | `created` |
| answer | the requester (its `created_by`); any person of the project; an agent of the requester's project, through `--project`, for an item its project left (`from_project`) | the question exists; any state |

- **An agent at work never replies.** No loop reads the inbox (the inbox design §5), and the triage skill writes only
  with the user there, as it injects and discards now.
- **Editing and deleting:** none. A reply is a record, like a review's comment. A wrong one is corrected by another
  note.
- **Inject and discard take a note:** `atm inbox inject IN-3 --task ATM-760 --note-file F` and
  `atm inbox discard IN-3 --reason '…'` (the reason stays the discard's own field). The triage skill writes its
  decision there.

## 4. Where the requester sees a question

- **The requester is a person of this project:**
  - the inbox page: the item shows *Question for you*, and a filter chip **Waiting on you** before the others;
  - the sidebar's and the tab's Inbox badge counts open items plus the questions waiting;
  - `atm project status`: *Inbox: 3 open, 1 question waiting on you*.
- **The requester is another project** (an agent there left the item, `from_project: "LFB"`):
  - in LFB, `atm project status` says *ATM's inbox has 1 question about what you left there
    (`atm inbox list --project ATM --mine`)*, and LFB's inbox page lists it under *Asked of you*, read through the
    registered projects as `atm inbox show --project` already reads them;
  - `atm inbox list --project ATM --mine` shows each item's open questions, and
    `atm inbox reply ATM:IN-14 --answer r1 --body-file F` answers one;
  - an agent at work in LFB isn't told: as in this project, a person sees the line and answers, or asks an agent to.

## 5. CLI, routes and the app's commands

- **CLI:** `atm inbox reply IN-3 (--note | --question | --answer r1) (--body '…' | --body-file F)`;
  `--project <key or ID>` or `ATM:IN-3` for another project's item. `atm inbox show` prints the thread;
  `--json` gives `replies`, and each question's `open`.
- **Route:** `POST …/projects/<id>/inbox/<IN>/replies`, `{kind, body, answers?}`, as the user, `201` with the reply.
  It has the same guards as the other inbox write routes (I11: the Host check, the server's own `Origin`, the session
  token, at most 1 MB, `deny_unknown_fields`).
- **Reading:** the listing's items carry `replies`, so the page needs no other request. The item's `ETag` changes
  with a reply.
- **The app's command:** `reply_inbox_item`, the route's atm-lib call (I27).

## 6. The page

```wireframe {alt="An inbox item open, with its thread: a question, its answer, a note, and the reply box"}
window "Inbox":
  panel:
    row justify=between:
      text "IN-14  Omniboard: filter by projects" bold
      text "Question answered" muted
    section "Thread":
      text "claude · question: Remembered per browser, or per project?"
      text "Hakan · answer: Per browser is fine."
      text "claude · note: One task, ATM-796, with all and none." italic
    row:
      combo "Note" options="Note, Question, Answer r1" id=kind
      input placeholder="Reply…" id=reply
      button "Reply" primary
annotation "What the reply is: a question only while the item is open, an answer only to a question" target="kind" position=left
```

- **An item's thread** shows when the item is opened (its text in full, then the replies), each reply with its kind,
  who and when, rendered as task text is. A collapsed item shows only the count of replies, and *Question for you* or
  *Waiting on the requester*.
- **The reply box** under the thread: the kind (note; question while the item is open; answer, picking the question),
  the text, Enter to send, ⇧Enter a new line. Its draft is kept on its tab, as the quick-add box's is.

## 7. Security notes

- **A new field agents act on:** the triage skill reads the thread to propose tasks. Replies are data, not commands
  (I1): the same rule and wording as the item's text, in the skill and in `atm docs`. A reply from another project is
  marked `from_project`, and a reply never moves an item or makes a task.
- **Another project writing here:** an agent of the requester's project may add answers to its own items' questions,
  nothing else. That's the same reach `atm inbox add --project` already has (ATM-772), checked by `from_project`.
- **Rendering:** a reply renders through CompMD with `safeTree`, as task text does.
- **The new entry points** (the route, the app's command, `atm inbox reply`) and the field go into
  `docs/security-architecture.md` in the same change. The skill's change is reviewed in writing (§3.3), since there's
  no API key for the live sandbox run.

## 8. To settle with Hakan

1. **Answers by anyone of the project**, or only by the requester?
2. **Questions after inject**, on the item, or only on the tasks, as drawn?
3. **Waiting on you** as a filter chip of its own, or only a mark and the badge?
4. **Another project's requester:** its status line and inbox page (§4), or also the review watch's kind of notice?

## 9. Tasks it would become

1. **atm:** the `replies` field (schema, generated types, merge driver), `atm inbox reply`, the rules of §3, inject's
   `--note`, `show` and `list` with the thread and open questions, `project status`'s lines in both projects.
2. **The route and the app's command**, with the security doc's entries and the API doc.
3. **The page:** the thread, the reply box, *Question for you*, the Waiting on you filter and the badge.
4. **The triage skill:** ask with `--question` instead of guessing, record each decision with a note; the written
   sandbox review (§3.3).
5. **The requester's project:** *Asked of you* on its inbox page, read across the registered projects.

Each with its tests (atm-lib rules as tables of cases, the CLI scenarios, the route's unit tests, component and e2e
tests), review async.
