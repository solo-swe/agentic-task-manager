# atm in levels: what a user sees grows with what they use (ATM-888)

atm shows everything it can do from the first minute: sprints, reviews, the inbox, Analysis, workspaces, two app
layouts. A new user meets all of it before they have run one task. This design lets atm open up in levels: a user
starts with tasks and the board, and each further part of atm appears when they reach for it, with a light sense of
progress. The Help ([help-overhaul-design.md](help-overhaul-design.md)), the first run
([oobe-design.md](oobe-design.md)) and the hints (ATM-793) follow it.

## 1. The levels

| Level | What it opens | Shown from then on |
|---|---|---|
| 1. Tasks | creating and running tasks with the skills; the basic dashboard | a project's **Tasks** (Board, List, Dependencies), a task's details, What needs you, themes and appearance, Help |
| 2. Sprints | larger projects | the **Overview**'s sprints and forecast, the Sprint filter, the backlog, the board grouped by sprint |
| 3. Code reviews | reviewing agents' work | **Code Reviews**, review links on cards, the review badge, Submit and Poke |
| 4. Several projects | moving between projects | the project chooser's list, **All projects** (cards, the Omniboard), search across projects |
| 5. Inbox | notes for later, agents of other projects | **Inbox**, its count, items from other projects, *Asked of you* |
| 6. Layouts (app) | the app's two layouts | **Settings ▸ Layout**, the tab-focused sidebar and its tour |
| 7. Workspaces | sets of projects | the **Workspaces** menu, the switcher, the Workspaces screen, *Add to workspace ▸* |
| 8. Analysis | progress over time | **Analysis** (Progress, Agents), the Activity details, the Timeline |

Documents and the document viewer belong to level 1: a task's links open them from the start.

**A level hides parts of the dashboard, never what atm does.** The command line and the agents' skills are the same at
every level, and nothing a project holds is hidden from the user who has it (§2). Levels are about the dashboard's
surface, not permissions.

## 2. Moving up

**By use, first.** Each level after the first opens by itself as soon as the user's projects need it, so atm never
hides something they already have:

| Opens level | When |
|---|---|
| 2 | a project has a sprint |
| 3 | a review exists in a project shown (one waiting on the user, or any they took part in) |
| 4 | more than one project is registered |
| 5 | an inbox has an item, or another project left one |
| 6 | the app is used (offered, not forced: the layouts are a choice) |
| 7 | there is more than one workspace |
| 8 | a project has a sprint closed, or a week of finished work |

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
┌ Your atm ─────────────────────────────────────── × ┐
│ ✓ 1  Tasks            the board, a task’s details  │
│ ✓ 2  Sprints          opened when ATM had one      │
│ ● 3  Code reviews     next: ask an agent for a     │
│                       review (atm-do-task does)    │
│                       [ Show it now ]  [ How? ]    │
│ ○ 4  Several projects                              │
│ ○ 5  Inbox                                         │
│ ○ 6  Layouts                                       │
│ ○ 7  Workspaces                                    │
│ ○ 8  Analysis                                      │
│                       [ Show everything ]          │
└────────────────────────────────────────────────────┘
```

- **Opening a level** shows once, small, where the new part appears (a dot on the new tab, a line in the status bar:
  *Code Reviews is open: CR-12 waits on you*), and offers its tour steps (ATM-882) and its Help topic. Nothing modal.
- **The next step** is one thing to try, in the user's words, with the command or skill that does it.
- The levels after 1 open in any order by use; the path lists them in the order that suits a new user, and *next* is
  the first one not open.

## 4. How it meets the rest

- **The Help:** a topic per level (the Help design's topics regrouped under them), the open levels first, the others
  still readable (*not open yet*).
- **The first run:** the welcome (ATM-882 §1) is level 1's; the tour has a path per level, a level's steps offered
  when it opens, rather than one long tour of everything.
- **The hints** (ATM-793): within the open levels, about what a user may have missed; at a level's edge, the next
  one.
- **The menus and settings** follow the same rule: an entry for a part not open doesn't show (the Workspaces menu
  before level 7).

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
2. **The dashboard follows it:** each part (tabs, filters, menus, settings, badges) asks `visible`; levels 1 to 8 in
   the browser and both layouts. Tests: component tests per part; e2e of a fresh user's level 1, a project gaining a
   sprint and a review, and *Show everything*.
3. **The path:** the *Your atm* panel, opening a level's note, the next step. Tests: component and e2e.
4. **The Help, the tour and the hints by level:** with ATM-881, ATM-882 and ATM-793's build tasks.
