# A timeline view (ATM-797)

**Status:** draft, round 2, for review with Hakan (inbox IN-15). §7 records his answers (CR-203); §8 the tasks it
would become.

## 1. In short

- **A timeline of what happened, and what's planned:** sprints, releases, tasks started and done, reviews opened and
  decided, inbox items added and decided, on one time axis, newest at the right, with a clear line for now and the
  future dimmed.
- **For a project and for All projects:** a project's lanes by kind; All's, one lane per project with its sprints and
  releases, in its colour (ATM-795), under a burndown of the projects shown.
- **It lives in Analysis**, as a third sub-tab beside Progress and Agents: `/projects/<id>/timeline` and `/timeline`.
- **It zooms and pans** as the burndown does (`time-window.ts`): the wheel or a pinch around the pointer, a drag, and
  presets. The further out, the more it sums up: single events become counts per day or week.
- **One request answers it:** atm gathers the events for a window (§4), so the page never reads every task, review and
  inbox item itself.

## 2. What goes on it

| Lane | Events | Drawn as |
|---|---|---|
| **Sprints** | started, closed; the planned ones ahead, when they have dates | a bar from start to close (or to now); planned ones dashed, ahead of now, only when their dates are set |
| **Releases** | a release made (atm's version, a tag), with the sprint it closed | a diamond, its version over it |
| **Tasks** | started and done (not the other status changes) | a dot per event; zoomed out, a count per day or week |
| **Reviews** | opened, each round, approved, changes asked, closed | a bar from open to decided, a tick per round |
| **Inbox** | an item added, injected, discarded | a dot; an injected one linked to its tasks' dots on hover |

- **Tasks are the most numerous:** a hundred in a busy week. Zoomed in to a day, each is a dot with its key on hover;
  at a week, dots; past a month, a bar per day sized by the count, done and started stacked in their colours.
- **Who did it** shows on hover and in a filter (§3), not on the axis.
- **Archived tasks count:** the timeline reads the archive, so last quarter's sprints are as full as this one's.

## 3. The page

```wireframe {alt="A project's timeline: lanes for sprints, releases, tasks, reviews and the inbox over a month, with a line for now"}
window "ATM - Analysis" device=desktop:
  tabs:
    tab "Progress"
    tab "Agents"
    tab "Timeline" active
  row justify=between:
    row:
      button "Week"
      button "Month" primary
      button "Quarter"
      button "Year"
      button "All"
    combo "Everyone" options="Everyone, Hakan Serce, agents" id=who
  grid cols=1 rows=5:
    cell "Sprints   ▬▬▬ Sidebar overhaul ▬▬▬|▬▬▬ Fixes, packs and the next designs ▬▬ ┆ now" row=1 col=1
    cell "Releases  ◆ 0.43.0                ◆ 0.44.0                              ┆" row=2 col=1
    cell "Tasks     ▂▃▅▂▁ ▃▆▇▅▂ ▁▂▃▂ ▃▅▆▃▂ ▂▄▅                                    ┆" row=3 col=1
    cell "Reviews   ━ CR-187 ━  ━ CR-193 ━━━━━━━━━  ━ CR-196 ━                    ┆" row=4 col=1
    cell "Inbox     •  • •    ••   •                                              ┆" row=5 col=1
annotation "The window: presets, or the wheel to zoom and a drag to pan; kept in the address" target=who position=right
```

- **The header line:** the presets (Week, Month, Quarter, Year, All), the window's dates, and filters: who (everyone,
  one person, the agents) and which lanes.
- **Lanes** from top to bottom as in §2, each labelled at its left, the axis's dates at the bottom. *Now* is a clear
  vertical line across every lane, labelled, and everything right of it is dimmed: only planned sprints with dates
  are there.
- **Hover** names the event: what, when, who, with the task's or review's name. **A click opens it**, in place, as a
  link in a tab does: a task's details, a review's page, an inbox item, a sprint on the Board, a release's notes.
- **The keyboard:** ← → pan, + − zoom, Home goes to now, Tab walks the events in order with their hover text read
  out.
- **The window is in the address** (`?from=2026-11-01&to=2026-11-30`, or `?range=month`), so a link opens the same
  view.

**All projects** (`/timeline`): one lane per project, in its colour, showing only its sprints and releases (no tasks,
reviews or inbox there). On top, a burndown of the projects shown: their open tasks over the window, summed, as the
Progress tab draws one project's. A project's name at its lane opens its own timeline. The Omniboard's project filter
(ATM-796) applies here too.

## 4. Where the events come from

- **atm gathers them**, in atm-lib, one place for the CLI, the routes and the app:
  - tasks: `started_at`, `completed_at`, the status changes in their history, the archive included;
  - sprints: their `started_at`, `closed_at`, `due`, from the project's sprints;
  - releases: the sprints' releases and the project's tags;
  - reviews: each review's record (opened, rounds, decision);
  - inbox: the items and the archive.
- **The route:** `GET …/projects/<id>/timeline?from=&to=&bucket=` and `GET …/timeline?from=&to=&bucket=` (All), with
  `ETag`s. With `bucket=day` or `week`, the task events come back as counts per bucket, so a year's window is a few
  hundred numbers, not thousands of events. The page asks for the bucket its zoom needs.
- **The app's command** mirrors the route (`project_timeline`, `timeline`). **The CLI:**
  `atm project timeline [--from --to] [--json]`, a plain list, newest last, for an agent's or a person's look back.
- **Cost:** reading the archive and every review's record per request. It's cached by the files' versions, as the
  stats are (`atm stats`), so a pan within the cached window costs nothing.

## 5. Where else it shows

- **The project's Overview** gets the last two weeks as a strip under its sprint, with no lanes, only the sprint bar,
  the releases and the task counts. A click opens the Timeline at that window.
- **Nothing in the sidebar**, no new item: it's an Analysis view.

## 6. Security notes

- **Read only.** No new field agents act on, and no write route. The route and the command read what the existing
  routes already serve (tasks, sprints, reviews, inbox), under the same guards. `docs/security-architecture.md` lists
  them with the other read routes.
- **Names in hover text** render as text, never as Markdown: a task's name could hold anything.

## 7. Settled with Hakan (CR-203)

1. **Where:** a sub-tab of Analysis.
2. **Tasks:** started and done only.
3. **All projects:** one lane per project, with its sprints and releases only, and a burndown on top (§3).
4. **The Overview's strip** (§5): wanted, in this work.
5. **Future:** planned sprints, when their dates are set. A clear vertical line for now, and the future dimmed.

## 8. Tasks it would become

1. **atm-lib: the events** of a window, from tasks, the archive, sprints, releases, reviews and the inbox, bucketed on
   request; tables of cases (each kind, the archive, the window's edges, the buckets).
2. **The routes, the app's commands and `atm project timeline`**, with the API doc's entries.
3. **The page:** the lanes, the axis, zoom and pan (`time-window.ts`), hover and click, the address, the keyboard;
   component and e2e tests, and a timed test of a year's window.
4. **All projects' timeline:** a lane per project (sprints and releases), the summed burndown on top, the project
   filter.
5. **The Overview's strip** (§5).

Each review async.
