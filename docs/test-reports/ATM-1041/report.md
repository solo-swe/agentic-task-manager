# ATM-1041: views across projects with remote ones, a test report

The dashboard's build was tested through the e2e fixture, which plays the atm app's machine commands and atm on the
machine: the default workspace has the local _Standard Project_ and lists `ATM` of _Build box_'s (`box`) workspace
`work`, which holds one task, _T-001 The only task_. It was tested on Linux in Chromium at 1280×800, on 2026-12-14.
The screenshots were taken by a temporary spec, deleted since.

| #   | Step                                      | Expected                                                                                     | Result                                                                                                               |
| --- | ----------------------------------------- | -------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| 1   | Open `/projects` (All - Overview)         | _ATM @ Build box_ among the projects                                                         | its card shows, beside the local one ([01](01-overview-with-remote.png))                                             |
| 2   | Open the Omniboard, _All tasks_           | the remote project's tasks with the local ones, marked with the machine                      | _T-001_ under _ATM @ Build box_ ([02](02-omniboard-with-remote.png))                                                 |
| 3   | Search `only`                             | the machine's workspace asked its search; its match shown                                    | `box GET api/v2/workspaces/work/search?q=only` asked; _T-001_ matches ([03](03-search-finds-remote.png))             |
| 4   | Open the Timeline                         | a lane for the remote project, named with its machine, from the machine's workspace timeline | _ATM @ Build…_ lane ([04](04-timeline-with-remote.png))                                                              |
| 5   | Build box goes offline, on the Overview   | its project left out, with a line saying so                                                  | _Build box’s 1 project isn’t shown: offline_; only _Standard Project_'s card ([05](05-overview-machine-offline.png)) |
| 6   | The Omniboard, loaded while it is offline | no remote cards; the same line                                                               | as expected ([06](06-omniboard-machine-offline.png))                                                                 |
| 7   | Build box connects again                  | the line gone; its projects read again and their cards back, without a reload                | _T-001_ back ([07](07-omniboard-back.png))                                                                           |

## Found and fixed while testing

Step 7 failed at first: a page loaded while the machine was offline never showed its projects once it connected, as
nothing read its workspace again (the Omniboard's cards come from the projects' summaries in its list). Now a machine
connected again, on the views across projects, reloads the project list and their tasks, as a poll would (and never
beside a load still out). A unit test and the e2e test cover it.

## Also checked

- **The rule** (`absentMachines`): connecting, installing and awaiting approval are _connecting_; reconnecting and
  offline are _offline_; atm not running there, a changed host key and a failure are _not connected_. A machine the page
  hasn't been told about yet is shown. Local projects are never left out.
- **A machine that doesn't answer** the search or the timeline adds nothing; this server failing the search fails it,
  as before. With no remote project, no machine is asked and the timeline keeps its tag.
- **The machine's answers** are kept only for the projects this workspace lists, under their page IDs.

## Screenshots

![The Overview with a remote project](01-overview-with-remote.png)
![The Omniboard with a remote project](02-omniboard-with-remote.png)
![Search finds a remote task](03-search-finds-remote.png)
![The Timeline with a remote lane](04-timeline-with-remote.png)
![The Overview, its machine offline](05-overview-machine-offline.png)
![The Omniboard, its machine offline](06-omniboard-machine-offline.png)
![The Omniboard, its machine back](07-omniboard-back.png)
