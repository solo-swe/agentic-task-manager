# atm in levels: what a user sees grows with what they use (ATM-888)

atm shows everything it can do from the first minute: sprints, reviews, the inbox, Analysis, workspaces, two app
layouts. A new user meets all of it before they have run one task. This design lets atm open up in levels: a user
starts with tasks and the board, and each further part of atm appears when they reach for it, with a light sense of
progress. The Help ([help-overhaul-design.md](help-overhaul-design.md)), the first run
([oobe-design.md](oobe-design.md)) and the hints (ATM-793) follow it.

## 1. The levels

| Level | What it opens | Shown from then on |
|---|---|---|
| **Level-1: Tasks** | creating and running tasks with the skills; the basic dashboard | a project's **Tasks** (Board, List, Dependencies), a task's details, What needs you, themes and appearance, Help |
| **Level-2: Sprints** | larger projects | the **Overview**'s sprints and forecast, the Sprint filter, the backlog, the board grouped by sprint |
| **Level-3: Code reviews** | reviewing agents' work | **Code Reviews**, review links on cards, the review badge, Submit and Poke |
| **Level-4: Several projects** | moving between projects | the project chooser's list, **All projects** (cards, the Omniboard), search across projects |
| **Level-5: Inbox** | notes for later, agents of other projects | **Inbox**, its count, items from other projects, *Asked of you* |
| **Level-6: Layouts** (app) | the app's two layouts | **Settings ▸ Layout**, the tab-focused sidebar and its tour |
| **Level-7: Workspaces** | sets of projects | the **Workspaces** menu, the switcher, the Workspaces screen, *Add to workspace ▸* |
| **Level-8: Analysis** | progress over time | **Analysis** (Progress, Agents), the Activity details, the Timeline |
| **Level-9: Remote projects** (app) | projects on other machines, through corridor (the Remote Projects sprint) | **Add machine…**, *From another machine* in Add project, a remote project's marks and states, the machines on the Workspaces screen |
| **Level-10: Mobile app** | atm on a phone (the Mobile Apps sprint) | pairing a phone, what it shows and does, from the app's settings and Help |
| **Level-11: Multi-user workflows** | working with other people on a project (the Multi-user Workflows sprint, its design ATM-838) | others' claims and reviews, assigning and handing work to a person, who is on a project |

Documents and the document viewer belong to Level-1: a task's links open them from the start. Level-9 to Level-11
are parts atm is still building; each opens here as its sprint lands, its rows (what opens it, what it shows)
settled with that sprint.

**A level hides parts of the dashboard, never what atm does.** The command line and the agents' skills are the same at
every level, and nothing a project holds is hidden from the user who has it (§2). Levels are about the dashboard's
surface, not permissions.

## 2. Moving up

**By use, first.** Each level after Level-1 opens by itself as soon as the user's projects need it, so atm never
hides something they already have:

| Opens | When |
|---|---|
| Level-2 | a project has a sprint |
| Level-3 | a review exists in a project shown (one waiting on the user, or any they took part in) |
| Level-4 | more than one project is registered |
| Level-5 | an inbox has an item, or another project left one |
| Level-6 | the app is used (offered, not forced: the layouts are a choice) |
| Level-7 | there is more than one workspace |
| Level-8 | a project has a sprint closed, or a week of finished work |
| Level-9 | a machine is added, or a workspace lists a remote project |
| Level-10 | a phone is paired |
| Level-11 | a project has work by more than one person (claims, reviews or tasks of another person's) |

**By choice, too.** The path (§3) offers the next level any time: *Show Code Reviews now*. And **Settings ▸ Show
everything** turns levels off for those who want the whole of atm at once.

**Down:** a level opened by use stays open while what opened it is there (reviews waiting can't be hidden). One opened
by choice can be closed again from the path.

**A link always works:** a review's link, a deep link from an agent, the app's menus. Following one into a part not
open yet shows it, and opens its level.

## 3. The path: progress without nagging

Gamified lightly: a sense of where one is and what comes next, no points, streaks or scores. One panel, **Your atm**,
from Help and from the footer's or status bar's version line:

```
┌ Your atm ──────────────────────────────────────────────── × ┐
│ ✓ Level-1   Tasks                the board, a task’s details │
│ ✓ Level-2   Sprints              opened when ATM had one     │
│ ● Level-3   Code reviews         next: ask an agent for a    │
│                                  review (atm-do-task does)   │
│                                  [ Show it now ]  [ How? ]   │
│ ○ Level-4   Several projects                                 │
│ ○ Level-5   Inbox                                            │
│ ○ Level-6   Layouts                                          │
│ ○ Level-7   Workspaces                                       │
│ ○ Level-8   Analysis                                         │
│ ○ Level-9   Remote projects                                  │
│ ○ Level-10  Mobile app                                       │
│ ○ Level-11  Multi-user workflows                             │
│                                  [ Show everything ]         │
└──────────────────────────────────────────────────────────────┘
```

- **Opening a level** shows once, small, where the new part appears (a dot on the new tab, a line in the status bar:
  *Level-3, Code reviews, is open: CR-12 waits on you*), and offers its tour steps (ATM-882) and its Help topic.
  Nothing modal.
- **The next step** is one thing to try, in the user's words, with the command or skill that does it.
- The levels after Level-1 open in any order by use; the path lists them in the order that suits a new user, and
  *next* is the first one not open. A level for a part atm doesn't have yet isn't listed until it does.

## 4. How it meets the rest

- **The Help:** a topic per level (the Help design's topics regrouped under them), the open levels first, the others
  still readable (*not open yet*).
- **The first run:** the welcome (ATM-882 §1) is Level-1's; the tour has a path per level, a level's steps offered
  when it opens, rather than one long tour of everything.
- **The hints** (ATM-793): within the open levels, about what a user may have missed; at a level's edge, the next
  one.
- **The menus and settings** follow the same rule: an entry for a part not open doesn't show (the Workspaces menu
  before Level-7).

## 5. Where it is kept

With the prefs atm keeps per app and per browser (`lib/prefs.ts`, as the tour's progress, ATM-882 §3):
`levels: { opened: [2, 3], chosen: [3], everything: false, seen: [2] }`, opened by use worked out again from the
projects at each load, so nothing on the server or in a project.

## 6. Users from before

A user whose prefs come from an earlier version starts with **Show everything** on, so nothing they use moves, and
What's new offers the path: *Try atm in levels*. Turning it off then opens every level their projects already reach.

## 7. Tasks

1. **The levels' model:** the levels, what opens each by use, by choice and by link, *Show everything*, the prefs, and
   one `visible(part)` the pages ask. Tests: each level's rule over projects' data; choices; links; users from
   before.
2. **The dashboard follows it:** each part (tabs, filters, menus, settings, badges) asks `visible`; Level-1 to Level-8
   in the browser and both layouts. Tests: component tests per part; e2e of a fresh user's Level-1, a project gaining
   a sprint and a review, and *Show everything*.
3. **The path:** the *Your atm* panel, opening a level's note, the next step. Tests: component and e2e.
4. **The Help, the tour and the hints by level:** with ATM-881, ATM-882 and ATM-793's build tasks.
5. **Level-9 to Level-11:** each a task in its own sprint (Remote Projects, Mobile Apps, Multi-user Workflows), adding
   its level's rows and parts as that sprint's features land.
