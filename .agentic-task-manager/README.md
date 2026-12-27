# This folder is atm's

The files here (`tasks.json`, `inbox.json`, the code reviews, …) are kept by atm, the Agentic Task Manager. **Never read or edit them directly**, by hand or with a script: atm reads and writes them, keeping the project's rules, its locks and its history, and an edit made around it can lose someone else's change or break the file.

## Agents: use atm through its skills

`atm agents install` writes them where your harness reads skills.

- `atm-close-sprint`: Close a sprint together with the user: review what it got done, decide what happens to each unfinished task (carry it over, back to the backlog, or skip it), choose where carried tasks go, and close it.
- `atm-create-tasks`: Analyze project requirements and decompose them into granular tasks in tasks.json.
- `atm-do-task`: Execute a single task from tasks.json. Updates status to in_progress, does the work, runs verification, then marks done.
- `atm-loop-tasks`: Loop through available tasks in tasks.json, executing them one by one until all are done or no more can be started. Works through the active sprint by default, or a chosen sprint, tasks, the backlog or everything; supports flags for auto-commit, push strategies, a type filter, and pause-between-tasks mode.
- `atm-plan-sprint`: Plan a sprint together with the user: show where the project stands, agree on the sprint's name, goal, release and due date, choose its tasks from the backlog, and start it when the user says so.
- `atm-push`: Push the work: push the branch (direct) or open or update its pull request (pull-request), watch CI, fix failures until it is green, and record PRs and merges on the tasks.
- `atm-resume`: Pick up a project where the last session left it: show where it stands, take over the earlier session's tasks and their reviews, and start listening for review comments.
- `atm-serve`: Start, stop or check the local server for the task dashboard, one for all your projects.
- `atm-triage-inbox`: Triage the project's inbox together with the user: read the open items (what they noted for later) and their threads, propose for each the tasks it becomes, a merge into an existing task, a discard with a reason, or a question to its requester, and record what the user decides, with a note in its thread.

For everything else, run atm itself: `atm docs` lists its reference for agents (`atm docs commands`, `atm docs rules`, …), and `atm --help` its commands.

atm writes this file (`atm db init`, `atm db migrate`) and rewrites it when its text is out of date.
