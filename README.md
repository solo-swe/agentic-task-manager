<p align="center">
  <img src="branding/atm-logo.svg" alt="atm logo: a board with three columns of cards, the last one done" width="96" height="96">
</p>

<h1 align="center">Agentic Task Manager</h1>

**atm** gives any project file-based task management for AI agents, with a live HTML dashboard. Agents decompose requirements into granular tasks, execute them in a loop, and humans watch progress in real time.

**One program to install. Nothing else to set up. Works with any language.**

![License: Apache 2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)

**Get started:** [with the CLI](#quick-start-with-the-cli) (lightweight, or on a remote host) or
[with the desktop app](#quick-start-with-the-desktop-app) (on a macOS, Windows or Linux desktop).

---

## Tenets

- **The data lives with the project.** Tasks are a file in your repository (`.agentic-task-manager/`), versioned with
  your code by your own version control: branches, pull requests and history work for tasks as they do for code
  ([Project files](#project-files)).
- **One install.** The `atm` program is all it takes: no service, no account, no database, no runtime to install
  ([Installation](#installation)). It brings the dashboard and the agents' skills with it.
- **Actions through agents.** Every change to the tasks is made by an agent running a skill, or by `atm`, the command
  the skills use; never by editing the files by hand. That keeps the file valid, locked and merged task by task
  ([Running agents in parallel](#running-agents-in-parallel)).
- **Visibility through the dashboard.** The dashboard shows everything, across all your projects, and changes
  nothing: it is read-only, so what you see is always what the agents wrote ([Dashboard](#dashboard)).

---

## What It Does

1. **Decompose requirements into tasks** - Point the agent at your PRD, use cases, ADRs, or just describe what you need. It creates a `tasks.json` file with granular, dependency-aware tasks.

2. **Execute tasks one by one** - The agent picks up a task, marks it in-progress, implements it, verifies it, and marks it done (or asks for a review, or asks you a question when it can't go on without a decision). Every change goes through `atm`, which writes `tasks.json` immediately.

3. **Loop through all tasks** - "Ralph Wiggum mode" 🫠 - the agent continuously picks up the next available task and works through the entire backlog while you watch.

4. **Push and get CI green** - `/atm-push` pushes the work straight to your main branch or through a pull request, watches CI and fixes what fails.

5. **Follow an agile Software Development Process along the way** - Either start going right away and use Kanban with the dashboard, or use a more structured agile SDL with a backlog, sprint planning, tracking, etc

6. Keep track of task data - Rick [CompMD](https://compmd.dev) powered task descriptions and notes with code highlighting, mermaid diagram, task relations, commit/pr links, related files/documents.

7. Manage project data - releases, components, labels, types, statuses, priorities

8. **Watch progress live** - A self-contained HTML dashboard reads `tasks.json` over HTTP and shows progress, an interactive dependency graph, a Kanban board, task cards and a per-agent timeline, sprints, etc all searchable and filterable. It refreshes itself every few seconds, so you can watch tasks turn green as the agent works, and it tells you when a task needs you.

9. **Track Metrics** - Burndown, velocity, agent time, completion percentage, task per hour/day/week, task time, etc

10. **A multi-project dashboard** - Gives you a birds eye view of all ongoing projects.

11. **Omniboard** - A combined Kanban board allows you to visualize your projects in one board.

---

## Quick Start

**How atm works.** You work with an AI agent in its harness (Claude Code, say), and the agent works through atm.
Its skills (`/atm-create-tasks`, `/atm-loop-tasks`, …) tell it what to do. It breaks what you want into small
tasks, kept in `.agentic-task-manager/tasks.json` in your repository. Then it takes them one at a time: it claims a
task, does the work, checks it, commits it, and marks it done, asks for your review, or asks you a question. Every
change goes through the `atm` command, so the file stays valid while several agents work at once. You follow along
and decide in the dashboard, in your browser or in the app.

Two ways in:

- **[Quick Start with the CLI](#quick-start-with-the-cli):** best for a lightweight install, or when you work on a
  remote host over SSH. The dashboard opens in your browser.
- **[Quick Start with the desktop app](#quick-start-with-the-desktop-app):** best on a macOS, Windows or Linux
  desktop. The dashboard is a window of its own, with nothing to start.

Either way you need an agent harness and git: see [Prerequisites](#prerequisites).

### Quick Start with the CLI

**1. Install atm.** Check the [Prerequisites](#prerequisites) first. Then pick your platform:

- **macOS**, with [Homebrew](https://brew.sh):

  ```bash
  brew install solo-swe/tap/atm
  ```

- **Linux:** download your machine's archive from the
  [releases](https://github.com/solo-swe/agentic-task-manager/releases) (`x86_64-unknown-linux-gnu`, or
  `aarch64-unknown-linux-gnu` on arm64), check it, and unpack `atm` into a folder on your PATH:

  ```bash
  VERSION=0.49.0                    # the latest release's version
  TARGET=x86_64-unknown-linux-gnu
  curl -LO https://github.com/solo-swe/agentic-task-manager/releases/download/v$VERSION/atm-$VERSION-$TARGET.tar.gz
  curl -LO https://github.com/solo-swe/agentic-task-manager/releases/download/v$VERSION/SHA256SUMS
  sha256sum -c SHA256SUMS --ignore-missing
  mkdir -p ~/.local/bin             # on your PATH in most distributions
  tar -xzf atm-$VERSION-$TARGET.tar.gz -C ~/.local/bin
  ```

  Already use Homebrew on Linux? `brew install solo-swe/tap/atm` works too. More in [Linux](#linux).

- **Windows:** download `atm-<version>-x86_64-pc-windows-msvc.zip` from the
  [releases](https://github.com/solo-swe/agentic-task-manager/releases). Then, in PowerShell:

  ```powershell
  Expand-Archive atm-<version>-x86_64-pc-windows-msvc.zip -DestinationPath "$env:LOCALAPPDATA\Programs\atm"
  $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
  [Environment]::SetEnvironmentVariable('Path', "$userPath;$env:LOCALAPPDATA\Programs\atm", 'User')
  ```

  Open a new terminal, so it has the new PATH. More in [Windows](#windows).

Check it with `atm version`.

**2. Install the skills** where your agent harness reads them:

```bash
atm agents install
```

**3. Try it on [your first project](#your-first-project).** Its last step opens the dashboard in your browser.

### Quick Start with the desktop app

**1. Install the app.** Check the [Prerequisites](#prerequisites) first. Then pick your platform:

- **macOS** (signed and notarized, for Apple silicon and Intel), with [Homebrew](https://brew.sh):

  ```bash
  brew install --cask solo-swe/tap/atm-app
  ```

  Or download `atm-app-<version>-universal.dmg` from the
  [releases](https://github.com/solo-swe/agentic-task-manager/releases) and drag the app to Applications. The app
  brings its own `atm` command, puts it on your PATH, and updates itself.
- **Windows** (x86_64): download `atm-app-<version>-x86_64-setup.exe` from the
  [releases](https://github.com/solo-swe/agentic-task-manager/releases) and run it. It isn't code-signed yet, so
  SmartScreen warns first: **More info**, then **Run anyway**. The app brings its own `atm` command, puts it on your
  PATH, and updates itself.
- **Linux:** the app isn't released for it yet. Build it from source as
  [The Agentic Task Manager app](#the-agentic-task-manager-app) shows, and put the `atm` command it builds on your
  PATH.

**2. Install the skills** where your agent harness reads them:

```bash
atm agents install
```

**3. Try it on [your first project](#your-first-project).** Its last step opens the app, which shows the dashboard
for all your projects: each one appears in it as soon as atm runs there.

### Your first project

1. **Make a project** to try atm on. Any folder works, a git repository is best:

   ```bash
   mkdir todo-app && cd todo-app && git init
   ```

2. **Start your agent harness** in that folder. With [Claude Code](https://claude.com/code), run `claude` there (or
   open the folder in VS Code with the Claude Code extension). Start a new session after `atm agents install`, so it
   lists the skills: type `/atm-` to see them. Other harnesses work the same way: `atm agents install` also writes
   the skills to the shared folder (`~/.agents/skills`), and to those of the tools it finds. `--harness` names one:
   `codex`, `copilot`, `cursor`, `opencode`, `gemini` or `antigravity`.

3. **Ask for tasks.** Describe what to build, or point the agent at your requirements (a PRD, use cases, a roadmap):

   ```
   /atm-create-tasks A small command-line to-do app in Python: add, list and complete items, saved to a JSON file, with unit tests
   ```

   The agent shows you the tasks it drafted, with their priorities and dependencies, and asks you to confirm them. Then
   it writes them to `.agentic-task-manager/tasks.json`.

4. **Let the agents work.** `/atm-do-task` does one task, and `/atm-loop-tasks` works through all of them. The
   agent asks for you when it needs a review or a decision. You can also just ask in your own words: "plan a sprint",
   "loop the tasks", "push it".

5. **Open the dashboard** to watch the tasks move as the agents go, review their work and answer their questions:
   - **With the `atm` command only:** type `/atm-serve --open` in your agent harness, or run `atm service --open` in
     a terminal. It starts a small local server and opens the dashboard in your browser.
   - **With the desktop app:** open Agentic Task Manager. Your project is already listed there.

---

## Installation

### Prerequisites

- An agent harness: [Claude Code](https://claude.com/code) (CLI or VS Code extension), or another that reads skills
  (`atm agents install --harness` lists them: Codex, Copilot, Cursor, OpenCode, Gemini, Antigravity, and the shared
  `~/.agents/skills`)
- `git`, for the project's history (atm runs it for commits and merges)

The `atm` command is released for macOS (Apple silicon, Intel), Linux (x86_64, arm64; glibc 2.31 or later: Ubuntu
20.04, Debian 11 and newer) and Windows (x86_64). Every [release](https://github.com/solo-swe/agentic-task-manager/releases) has an
archive per platform (`atm-<version>-<target>.tar.gz`, `.zip` for Windows) and `SHA256SUMS`. The app is released for
macOS and Windows: on Linux you build it yourself
([The Agentic Task Manager app](#the-agentic-task-manager-app)).

| Platform | The `atm` command                                                      | The app                   |
| -------- | ---------------------------------------------------------------------- | ------------------------- |
| macOS    | Homebrew, or `aarch64-apple-darwin` / `x86_64-apple-darwin`            | Homebrew cask, or the DMG |
| Linux    | Homebrew, or `x86_64-unknown-linux-gnu` / `aarch64-unknown-linux-gnu` | From source               |
| Windows  | `x86_64-pc-windows-msvc`, or the app's installer                       | The installer             |

### macOS

```bash
brew install solo-swe/tap/atm
```

`brew upgrade` gets a new version. Or download your Mac's archive (signed and notarized), check it, and put `atm` on
your PATH:

```bash
shasum -a 256 -c SHA256SUMS --ignore-missing
mkdir -p ~/.local/bin                       # a folder on your PATH
tar -xzf atm-<version>-aarch64-apple-darwin.tar.gz -C ~/.local/bin
```

### Linux

Download your machine's archive and `SHA256SUMS` from the
[releases](https://github.com/solo-swe/agentic-task-manager/releases): `x86_64-unknown-linux-gnu`, or
`aarch64-unknown-linux-gnu` on arm64 (glibc 2.31 or later). Check it, and unpack `atm` into a folder on your PATH:

```bash
VERSION=0.49.0                    # the latest release's version
TARGET=x86_64-unknown-linux-gnu
curl -LO https://github.com/solo-swe/agentic-task-manager/releases/download/v$VERSION/atm-$VERSION-$TARGET.tar.gz
curl -LO https://github.com/solo-swe/agentic-task-manager/releases/download/v$VERSION/SHA256SUMS
sha256sum -c SHA256SUMS --ignore-missing
mkdir -p ~/.local/bin
tar -xzf atm-$VERSION-$TARGET.tar.gz -C ~/.local/bin
```

`~/.local/bin` is on the PATH in most distributions (Ubuntu, Debian, Fedora). If `atm version` isn't found, add
`export PATH="$HOME/.local/bin:$PATH"` to your shell's profile, or unpack it into `/usr/local/bin` with `sudo`
instead. A new version is a new download, unpacked over the old one.

With [Homebrew](https://brew.sh) on Linux, `brew install solo-swe/tap/atm` installs it too, and `brew upgrade`
updates it. For a machine without glibc 2.31 (an older distribution, or musl), build it
[from source](#from-source).

### Windows

Download `atm-<version>-x86_64-pc-windows-msvc.zip` and `SHA256SUMS` from the
[releases](https://github.com/solo-swe/agentic-task-manager/releases). In PowerShell, compare the archive's hash with
its line in `SHA256SUMS`, unpack `atm.exe` into a folder of its own and add that folder to your PATH:

```powershell
Get-FileHash atm-<version>-x86_64-pc-windows-msvc.zip -Algorithm SHA256
Expand-Archive atm-<version>-x86_64-pc-windows-msvc.zip -DestinationPath "$env:LOCALAPPDATA\Programs\atm"
$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
[Environment]::SetEnvironmentVariable('Path', "$userPath;$env:LOCALAPPDATA\Programs\atm", 'User')
```

Open a new terminal, so it has the new PATH, and check it with `atm version`. `atm.exe` isn't code-signed: if Windows
refuses to run it, `Unblock-File "$env:LOCALAPPDATA\Programs\atm\atm.exe"`. A new version is a new download, unpacked
over the old one (`Expand-Archive … -Force`). Git for Windows provides the `git` atm runs.

### The skills

```bash
atm agents install       # link this version's skills into ~/.claude/skills
atm agents status        # what is installed where, and whether it matches this atm
atm agents uninstall     # remove exactly what install wrote
```

`--copy` copies instead of linking, `--project` writes them into this project's `.claude/skills/` (for a team that
commits them). Nothing installs them but you: run `atm agents install` again after an upgrade.

After an upgrade, the next `/atm-serve` (`atm service start`) restarts a running dashboard server on the new version,
and the open dashboard offers a **Reload**; its version label opens what's new.

### The Agentic Task Manager app

The dashboard in a window of its own, for all your projects, without a browser or a server to start. It is called
Agentic Task Manager in the menu bar, the Dock and Finder (`Agentic Task Manager.app`); the command stays `atm`.

**macOS** (released, signed and notarized, for Apple silicon and Intel):

```bash
brew install --cask solo-swe/tap/atm-app
```

It brings its own `atm` and puts it on PATH, so it replaces the `atm` formula: uninstall that first
(`brew uninstall atm`). Or download `atm-app-<version>-universal.dmg` from a release and drag the app to
Applications. The app updates itself, its `atm` with it.

**Windows** (released for x86_64, not code-signed yet): download `atm-app-<version>-x86_64-setup.exe` from a
release and run it. Until the installer is signed, SmartScreen warns about an unknown publisher: **More info**, then
**Run anyway** (check its hash against `SHA256SUMS` first, `Get-FileHash` as for the CLI below). It installs for you
alone, without administrator rights, into `%LOCALAPPDATA%\Agentic Task Manager`, with a Start menu shortcut; it brings
its own `atm` and adds its folder to your PATH, so it replaces the `.zip`'s `atm.exe`: take that one's folder off your
PATH. Open a new terminal to get the new PATH. The app updates itself, its `atm` with it; uninstalling it (Settings,
Apps) takes its folder off your PATH again.

**Linux** (not released yet): build it from source, with the prerequisites in [Development](#development) (WebKitGTK's
development packages). On Windows, the same builds it, with the MSVC build tools and the WebView2 runtime Windows 10
and 11 already have:

```bash
git clone https://github.com/solo-swe/agentic-task-manager.git
cd agentic-task-manager
cargo make dashboard                         # the dashboard the app shows: build it first
cargo build --release -p atm-app -p atm-cli
```

The app is `target/release/atm-app` (`atm-app.exe` on Windows): copy it where you keep programs and start it from
there. Put `target/release/atm` (`atm.exe`) on your PATH too, and run `atm agents install`: the app built this way
doesn't bring the command with it. What a built app doesn't do yet on Linux and Windows: update itself (a new version
is a new build) and open `atm://` links.

### From source

The `atm` command alone, on any platform, with the prerequisites in [Development](#development) (Rust, Node.js,
pnpm and the C tools Rust links with; on Linux, not WebKitGTK):

```bash
git clone https://github.com/solo-swe/agentic-task-manager.git
cd agentic-task-manager
cargo make dashboard                         # atm embeds the dashboard: build it first
cargo install --locked --path crates/atm-cli
```

### Verify installation

`atm version` prints the version. In Claude Code, type `/atm-`: you should see eight skills in autocomplete:

- `/atm-create-tasks`
- `/atm-plan-sprint`
- `/atm-close-sprint`
- `/atm-do-task`
- `/atm-loop-tasks`
- `/atm-push`
- `/atm-serve`
- `/atm-triage-inbox`

---

## Skills Reference

### `/atm-create-tasks`

**Decompose requirements into tasks.**

```
/atm-create-tasks                          # Auto-detect requirements
/atm-create-tasks docs/PRD.md              # Use specific file
/atm-create-tasks Build a REST API with    # Describe requirements directly
  user auth, CRUD for posts, and pagination
```

**What it does:**

1. Searches for PRD, use cases, ADRs, roadmap, README, or existing tasks.json
2. If nothing found, asks you where to look
3. Decomposes requirements into granular tasks (~10 min each)
4. Assigns phases, types, dependencies
5. Writes `.agentic-task-manager/tasks.json` and sets up the folder (dashboard copy, `.gitignore`)
6. Outputs a summary with task counts and suggested starting tasks

**Supported requirement sources** (searched automatically):

- `**/PRD.md`, `**/requirements.md`
- `**/use-cases*`, `**/usecases*`
- `**/adrs/**`, `**/ADR-*`
- `**/ROADMAP.md`
- `**/TODO.md`, `**/BACKLOG.md`
- `README.md`

### `/atm-do-task`

**Execute a single task.**

```
/atm-do-task T-005     # Execute a specific task
/atm-do-task           # Auto-pick the next available task
```

**What it does:**

1. Starts and claims the task with `atm task state <id> in_progress` (or `atm loop next --claim` to auto-pick), which checks its dependencies
2. Reads the task and its notes (a reviewer's rejection, a previous agent's handoff) with `atm task details`
3. Implements the task according to its description, updating later tasks with `atm task edit` if it has to
4. Runs build/test/lint verification
5. Commits exactly the files it changed with `atm vcs commit`, while the task is still in progress
6. Only then ends it: `atm task state <id> done --note "<outcome>"`, or `atm task state <id> in_review` when a review is asked for, or
   `atm task state <id> blocked --on user --question "..."` when it can't go on without your decision. A task is never marked done with its work
   uncommitted; one marked done by mistake goes back with `atm task state <id> todo --reason "..."`
7. Reports what was done and what's now unblocked, and suggests `/atm-push` when there are unpushed commits

**Task selection** (when auto-picking): a task of the active sprint (any task, in a project without sprints): to-do,
all dependencies done, not claimed by another agent; the most urgent priority first, then the lowest task ID.

### `/atm-loop-tasks`

**Loop through all available tasks. Ralph Wiggum mode.** 🫠

```
/atm-loop-tasks                           # The active sprint's tasks (all tasks, without sprints)
/atm-loop-tasks --sprint "Ada Lovelace"   # Another sprint's tasks
/atm-loop-tasks --tasks T-4,T-7           # These tasks, in this order
/atm-loop-tasks --all                     # Active sprint, planned sprints, then the backlog
/atm-loop-tasks --backlog                 # Tasks in no sprint
/atm-loop-tasks --continue                # On to the next planned sprint when this one is finished
/atm-loop-tasks --type test               # Only test tasks
/atm-loop-tasks --max 5                   # Stop after 5 tasks
/atm-loop-tasks --pause                   # Ask before each task
/atm-loop-tasks --no-commit               # Skip auto-commit
/atm-loop-tasks --push                    # Git commit + push after each
/atm-loop-tasks --batch-push              # Commit each, push at the end
/atm-loop-tasks --push-every 3            # Commit each, push every 3
/atm-loop-tasks --dry-run                 # Preview execution order
```

**Flags:**

| Flag                | Description                                                                                                                     |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| `--sprint <S>`      | Sprint S's tasks (default: the active sprint)                                                                                   |
| `--tasks <T-1,T-5>` | These tasks, in this order                                                                                                      |
| `--all`             | Every task: the active sprint, the planned ones in order, then the backlog                                                      |
| `--backlog`         | Only tasks in no sprint                                                                                                         |
| `--continue`        | When the sprint is finished, go on to the next planned one; the loop never closes a sprint (`/atm-close-sprint` does, with you) |
| `--type <type>`     | Only tasks of a specific type (feature, test, etc.)                                                                             |
| `--max <N>`         | Stop after N completed tasks                                                                                                    |
| `--dry-run`         | Preview execution order without doing anything                                                                                  |
| `--pause`           | Ask for confirmation before each task                                                                                           |
| `--no-commit`       | Disable the default auto-commit after each task                                                                                 |
| `--push`            | `git commit` + `git push` after each task                                                                                       |
| `--batch-push`      | `git commit` after each, single `git push` at the end                                                                           |
| `--push-every <N>`  | `git commit` after each, `git push` every N tasks                                                                               |
| `--no-watch`        | With a push flag: don't watch CI after the last push either                                                                     |

Pushes go through [`/atm-push`](#atm-push): those in the middle of the loop don't wait for CI (`--no-watch`); the last
one watches CI and fixes failures.

**Commit message format:** `feat(T-001): Short task name`

**The loop re-reads tasks.json every iteration**, so you can change tasks while the agent runs: ask another agent
session, or run `atm` yourself (`atm task edit T-005 --priority P0`, `atm task state T-007 skipped --reason '…'`), and the loop picks
it up with its next task.

### `/atm-plan-sprint`

**Plan a sprint with you.** A sprint is a named set of tasks the agents work through next; tasks in no sprint are
the backlog.

1. Shows the active sprint and what's left in it, the planned sprints, the backlog by label and component, and what
   the last sprint carried over
2. Agrees with you on the sprint: a new or planned one, its name, goal, release and due date
3. Goes through the candidates with you: what to pull in from the backlog, what to push back, and tasks whose
   dependencies come later
4. Starts it when you say so; `/atm-loop-tasks` then works through it

It proposes and you decide: nothing is moved, started or dated without your yes, and new tasks go through
`/atm-create-tasks`.

### `/atm-close-sprint`

**Close a sprint with you.**

1. Reviews what the sprint got done with you: the done tasks and their outcomes (follow-ups go through
   `/atm-create-tasks`)
2. Decides with you what happens to each unfinished task: carried over (the default), back to the backlog, or skipped
3. Chooses with you where carried tasks go: the next planned sprint, another one, or a new one
4. Closes it, which keeps the sprint's report (done, carried, added mid-sprint), and offers `/atm-plan-sprint` for the
   next one

### `/atm-triage-inbox`

**Turn what you noted for later into tasks, with you.** The project's inbox holds what you noted for later (`atm inbox
add "…"`), each item named like `ATM-IN-3` and shown on the dashboard's Inbox page.

1. Reads the open items and their threads
2. Proposes for each, a few at a time: the tasks it becomes, a merge into an existing task, a discard with a reason,
   or a question to whoever wrote it
3. Records what you decide (new tasks go through `/atm-create-tasks`), with a note in the item's thread
4. Offers to commit the inbox and the tasks, and reports what became of each item

It proposes and you decide; it never runs unattended.

### `/atm-push`

**Push the work and get CI green.**

```
/atm-push                    # push (or open/update the PR), watch CI, fix failures
/atm-push --draft            # open the PR as a draft
/atm-push --no-watch         # push and open the PR, don't watch CI
/atm-push --no-verify        # skip the local verify before pushing
/atm-push --max-rounds 5     # allow up to 5 rounds of CI fixes (default 3)
```

It follows the project's **workflow**: `direct` (push straight to the base branch) or `pull-request` (push a feature
branch and open or update its PR). Your project's `CLAUDE.md` comes first if it says how to push; otherwise the
workflow saved in `tasks.json` (`atm project workflow` shows it, `atm project workflow set direct|pull-request` changes it); if there
is none yet, `/atm-push` asks once and saves your answer.

**What it does:**

1. Checks the branch fits the workflow and nothing uncommitted belongs to someone else, and runs your verify
2. Pushes, and in `pull-request` opens the PR (body: the task commits, grouped by phase) and records it on the tasks
   (`atm vcs pr`): the dashboard shows them as **In PR**
3. Watches CI with plain `gh` calls and fixes failures by kind: test, lint and build failures are fixed and pushed
   again; budget overruns are measured and fixed, never just retried; flaky jobs are re-run once; infrastructure
   problems stop it
4. Records merged PRs on their tasks (`atm vcs pushed`): the dashboard shows them as **Merged**
5. Reports in three lines when CI is green, in detail when it stopped

**Never, without asking you:** skip or weaken a test, raise a budget, edit the CI workflow to pass, force-push or
rewrite pushed history, or merge the PR. Without `gh` or a GitHub remote it only pushes.

### `/atm-serve`

**Run the dashboard server, one for all your projects.**

```
/atm-serve              # start it (or show the one already running), and give this project's address
/atm-serve --open       # start it and open the browser
/atm-serve --all        # the overview of all projects
/atm-serve status       # is it running, and where?
/atm-serve stop         # stop it
```

The server runs in the background on `localhost`, port 8765 or the next free port, and keeps running after the
session ends. It serves the dashboard built into atm, so upgrading atm updates it: the next `/atm-serve` restarts
the server on the new version. It shows every project atm has run in (see [All your projects](#all-your-projects)).

---

## All your projects

One dashboard shows every project you use atm in. A project is added the first time atm runs there (any skill), and
the dashboard's project selector, next to the title, switches between them. **All projects** is an overview with a
card per project: its progress, current phase, agents at work, what needs you, and recent activity. With two or more
projects the dashboard opens on it.

- **The list:** `workspaces/default.json` in atm's state folder: `~/Library/Application Support/com.solo-swe.atm/` on
  macOS, `~/.local/share/com.solo-swe.atm/` on Linux, `%APPDATA%\com.solo-swe.atm\` on Windows (set `ATM_STATE_DIR` to
  keep it elsewhere; atm moves an older `~/.agentic-task-manager/` there the first time). `atm workspace projects`
  lists the projects, `atm workspace add-project [<w>] [<folder>]` adds one, `atm workspace remove-project [<w>]
  <id|path>` removes one, and `atm workspace prune` drops those whose folder is gone.
- **Workspaces:** more lists than `default`, each `workspaces/<w>.json` (`atm workspace create|delete|rename`, `atm
  workspace list`). A project can be in several. The dashboard opens the one opened last, and switches between them.
- **Opting out:** a project with `"dashboard": { "listed": false }` in its `tasks.json` meta isn't listed.
- **What the server exposes:** it listens on `127.0.0.1` only and answers only requests addressed to `localhost`. For
  each listed project it serves just three files from `.agentic-task-manager/`: `tasks.json`, `claims.json` and
  `tasks-archive.json`. Nothing else in your projects is reachable through it. The routes are documented in
  [docs/multi-project-api.md](docs/multi-project-api.md).
- **Git worktrees:** the project's main worktree is listed, and its board shows all its worktrees at once: each task
  as it is on the branch where it got furthest, with a chip naming that branch, and the agents at work in each.

---

## Project files

atm keeps everything in one folder at the root of your project (the top of the git repository):

```
.agentic-task-manager/
├── tasks.json             # the task list - committed
├── .gitignore             # written by atm - committed
├── .gitattributes         # merges tasks.json task by task (see below) - committed
├── claims.json            # who works on what, for the dashboard - not committed
└── .lock/                 # the write lock - not committed
```

The dashboard isn't in your project at all: it is built into atm and served by `/atm-serve` for all your projects.

**Upgrading from an earlier version:** projects that keep `tasks.json` in `docs/` (or the project root) are moved
automatically the first time any atm skill runs. The move uses `git mv`, so history is kept; the old
`tasks-dashboard.html` is removed from git. The change is staged for you to commit - `/atm-loop-tasks` commits it on
its own (`chore: move atm files to .agentic-task-manager/`) before its first task. Projects set up by 0.10.0–0.14.0
had their own copy of the dashboard and their own server; atm deletes the copy and stops that server the next time
it runs there (both were never committed).

---

## Task Schema

### tasks.json format

`tasks.json` is plain, indented JSON you can read, and review in a diff like any file. Nobody edits it directly:
agents, and you, change it through `atm` (see [atm's commands](#atms-commands)), which locks it, checks it
against the project's vocabularies and keeps the timestamps and actors right.

```json
{
  "meta": {
    "project": "My Project",
    "id": "3f9c2a1b",
    "created": "2026-04-03",
    "description": "Project description",
    "phases": [{ "id": 0, "name": "Foundations" }],
    "labels": [{ "id": "ux", "label": "UX" }],
    "workflow": { "type": "pull-request", "base": "main" }
  },
  "tasks": [
    {
      "id": "T-001",
      "name": "Short descriptive name",
      "phase": 0,
      "type": "feature",
      "priority": "P1",
      "labels": ["ux"],
      "description": "Detailed description of what to implement.",
      "requirements": ["FR-1.1"],
      "use_cases": ["UC-001"],
      "status": "done",
      "dependencies": ["T-000"],
      "files": ["src/file.ts"],
      "created_at": "2026-04-05T12:00:00Z",
      "created_by": "Hakan Serce",
      "updated_at": "2026-04-05T14:30:00Z",
      "started_at": "2026-04-05T14:22:00Z",
      "started_by": "claude:e5ea9db0",
      "completed_at": "2026-04-05T14:30:00Z",
      "completed_by": "claude:e5ea9db0",
      "commit": "a1b2c3d…",
      "pr": { "number": 12, "url": "https://github.com/me/my-project/pull/12" },
      "notes": [
        {
          "at": "2026-04-05T14:30:00Z",
          "by": "claude:e5ea9db0",
          "kind": "outcome",
          "text": "Done."
        }
      ]
    }
  ]
}
```

### Field reference

| Field                                                    | Type                     | Required | Description                                                                                                              |
| -------------------------------------------------------- | ------------------------ | -------- | ------------------------------------------------------------------------------------------------------------------------ |
| `id`                                                     | string                   | ✅       | Unique task ID (e.g., `T-001`)                                                                                           |
| `name`                                                   | string                   | ✅       | Short name, ~60 chars max                                                                                                |
| `phase`                                                  | integer                  | ✅       | Execution phase (0, 1, 2, ...)                                                                                           |
| `type`                                                   | string                   | ✅       | Task type (see below)                                                                                                    |
| `description`                                            | string                   | ✅       | Detailed description for the agent                                                                                       |
| `status`                                                 | string                   | ✅       | Current status (see below)                                                                                               |
| `dependencies`                                           | string[]                 | ✅       | Task IDs that must be done first                                                                                         |
| `requirements`                                           | string[]                 | ❌       | Requirement IDs (FR-x.x, etc.)                                                                                           |
| `use_cases`                                              | string[]                 | ❌       | Use case IDs (UC-xxx, etc.)                                                                                              |
| `files`                                                  | string[]                 | ❌       | Expected file paths to create/modify                                                                                     |
| `created_at`                                             | string                   | ❌       | ISO 8601 UTC timestamp when task was created                                                                             |
| `updated_at`                                             | string                   | ❌       | ISO 8601 UTC timestamp of last status change                                                                             |
| `started_at`                                             | string                   | ❌       | ISO 8601 UTC timestamp when the task moved to `in_progress`                                                              |
| `completed_at`                                           | string                   | ❌       | ISO 8601 UTC timestamp when the task moved to `done`                                                                     |
| `priority`                                               | string                   | ❌       | `P0` (critical) … `P3` (low), or the project's own; none counts as the default, `P2`                                     |
| `labels`                                                 | string[]                 | ❌       | Tags that group tasks across phases and types, e.g. `spike-2`, `ux` (lowercase, digits, `-`, `_`)                        |
| `created_by`, `updated_by`, `started_by`, `completed_by` | string                   | ❌       | Who did it: an agent (`claude:e5ea9db0`) or a person (the git user name). `started_by` replaces the older `agent`        |
| `review_requested_at`                                    | string                   | ❌       | When the task asked for a review (`atm task state <id> in_review`); its work ended there                                                    |
| `waiting_on`, `questions`, `blocked_at`                  | string, string[], string | ❌       | A blocked task: who decides (`user` or `agent`), the open questions, since when                                          |
| `notes`                                                  | object[]                 | ❌       | `{at, by, kind, text}`: handoffs, outcomes, review requests, rejections, failures, answers (at most 20,000 characters each) |
| `comments`                                               | object[]                 | ❌       | The task's conversation (`atm task comment`, `atm task resolve`): threads of comments, each thread a discussion or an issue to resolve |
| `from`, `from_project`                                   | string[], string         | ❌       | What the task was made from (tasks, or inbox items of before), shown on both ends, and the project that left it           |
| `commit`                                                 | string                   | ❌       | The SHA of the task's commit (`atm vcs commit`)                                                                              |
| `pr`, `merged_at`                                        | object, string           | ❌       | The pull request that contains the task (`{number, url}`) and when it was merged                                         |

atm maintains the timestamps and actors: `started_at`/`started_by` when a task starts, `completed_at`/`completed_by`
when it is done, and both are removed if a task goes back to `todo`. The dashboard uses them for completion history
and estimates; files without them still work (`updated_at` is used instead). Older files' `agent` and
`last_failure` fields are still read.

**Vocabularies.** A project can name its own statuses, phases, task types, priorities and labels in `meta`
(`/atm-create-tasks` asks you). Each status has a **kind** - `todo`, `active`, `review`, `blocked`, `done` or
`skipped` - and atm and the dashboard work by kind, so `awaiting_user` and `awaiting_agent` can both be review
statuses, say. **About** in the dashboard shows the vocabularies a project uses.

### Task types

| Type       | Color     | Description            |
| ---------- | --------- | ---------------------- |
| `feature`  | 🟢 Green  | New functionality      |
| `bugfix`   | 🔴 Red    | Bug fix                |
| `test`     | 🟣 Purple | Test writing           |
| `infra`    | 🟠 Orange | Infrastructure/tooling |
| `docs`     | 🔵 Cyan   | Documentation          |
| `refactor` | 🟡 Yellow | Code restructuring     |
| `polish`   | 🩷 Pink   | UI/UX improvements     |

### Task statuses

| Status        | Kind      | Description                                                                                                                                   |
| ------------- | --------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| `todo`        | `todo`    | Not started                                                                                                                                   |
| `in_progress` | `active`  | Currently being worked on                                                                                                                     |
| `in_review`   | `review`  | Finished, waiting for approval by you or another agent (`atm task state <id> in_review`; you decide it with `atm task review approve` or `request-changes`)              |
| `blocked`     | `blocked` | Waiting on a decision: the agent asked (`atm task state <id> blocked --on user\|agent --question ...`), whoever decides answers with `atm task state <id> todo --answer ...` |
| `done`        | `done`    | Completed and verified; only done tasks let their dependents start                                                                            |
| `skipped`     | `skipped` | Intentionally skipped                                                                                                                         |

A done task can be further along, as **stages** derived from `pr` and `merged_at`: **In PR** and **Merged**. They
never hold dependent tasks up.

### The archive

Finished tasks pile up: at 10,000 tasks, `tasks.json` is several megabytes and slow for everyone to read. `atm db
archive` moves done and skipped tasks older than two weeks (and not in an open PR) to `tasks-archive.json` next to
it. atm suggests it when `tasks.json` passes 1 MB or 500 archivable tasks (`meta.archive` changes the thresholds,
`"auto": false` stops agents from doing it on their own), and the agents archive at a break between tasks, in a
commit of its own. Archived tasks still count as done for dependencies, `atm task details` and `atm task list --archived` read
them, and `atm db unarchive <id>` brings one back. The dashboard loads the archive only when a view needs history.

### Task keys

Each task is stored by a UUID and shown by its project's key and a number, `ATM-527`
([ADR-007](docs/adr/ADR-007-task-keys-uuids-and-dependencies-across-projects.md)). Keys let a task depend on another
project's (`atm task edit LFB-5 --add-dep ATM-978`, found among your registered projects). A task added on a branch
has a provisional key (`~ATM-538`, a draft mark on the dashboard) that may move to another number when the branch
merges; it is final once on the base branch and never changes after. A project from before keys keeps its IDs until
`atm project key set <KEY>` gives every task a key with the same number (`T-527` becomes `ATM-527`, and still finds
it); the same command changes the key later. atm 0.38.0 or later reads such a project: upgrade every clone first.

---

## Dashboard

The dashboard is a single self-contained HTML file, served by atm for all your projects. It reads each project's
`tasks.json` from the server and renders an interactive view. Task text, Help and What's new are rendered with
[CompMD](https://compmd.dev/) (Markdown with components), which is built into atm and served by the
same local server, loaded the first time a page shows Markdown; nothing is fetched from anywhere else.

### Features

- **All your projects** - A selector next to the title switches projects (a badge counts what needs you in the others); **All projects** shows a card per project with its progress, current phase, agents at work, what needs you (click it for that project's Kanban, filtered) and recent activity. **Active only** hides projects with nothing open and nothing done in two weeks
- **Top bar** - Stays in view while you scroll. A progress ring (click for completion overall, by phase and by type) and an activity sparkline (click for tasks completed by type, agents working, time per task and idle stretches, over a period you pick: hour, day, week, month, all time or custom, with ‹ › to step back); reload, auto-refresh, mode and theme menus on the right
- **Needs you** - The header counts the tasks waiting for you: in review, or blocked on a question for you. Click it for the Kanban board
- **Search and filters** - Keyword search over ID, name, description, type and labels, and filters by phase, type, status, priority, stage, label and who started the task (multi-select) in one line that shows what's selected and how many tasks match. Every filter button shows how many tasks it would show given the other filters, and empty choices are dimmed. **Include archived** adds the archived tasks
- **Rich task text** - Descriptions, notes and questions render as [CompMD](https://compmd.dev/): tables, task lists, alerts, layout components, ` ```mermaid ` diagrams (drawn in a sandboxed frame, in light or dark), and the task's own values (`{{md.data.task.status}}`)
- **Detail panel** - Click a task to see its full description, dependencies (an archived one shows as "archived, done"), files and timestamps, who created, started and completed it (and who tried before), its notes newest first, its commit, and a blocked task's questions with how to answer them
- **Priorities, labels and stages** - Each card shows its priority, its labels as small chips, and its stage once done: **PR #12** (linking to the pull request) or **Merged**
- **Views** - Tabs for the Dependency Graph, Kanban Board, Task List, Agents and Progress; the view fills the rest of the window and the selected tab is kept in the URL
- **Dependency graph** - Interactive SVG graph with topological layout. Tasks outside the search and filters are hidden or, if you choose, grayed out. Opens at a readable scale centered on the active task; drag to pan, Ctrl/⌘ + scroll (or pinch) to zoom, zoom/fit/1:1 buttons, keyboard shortcuts (`+` `-` `0` `F`, arrows) when focused, and a clickable minimap when the graph doesn't fit. Filtering and auto-refresh keep your zoom level
- **Kanban board** - To Do / In Progress / In Review / Blocked (when used) / Done columns, the same in every workflow; to-do cards show whether they're ready or what they wait on, and **Next up** marks the task `/atm-loop-tasks` will pick next. In Review cards say how long they have waited; Blocked cards say whether they wait on you or an agent, for how long, and how many questions. In a pull-request project, Done is split into In PR (per pull request), Done and Merged. Optional swimlanes per phase
- **Task List** - Task cards, color-coded by status and type, with dependency links
- **Agents** - A timeline with a lane per agent (🤖) or person (👤) and a bar per task (start to completion or to the review request, colored by type; work in progress runs to now). A green mark at the end of a bar means someone else completed it, usually a reviewer. Zoom with the buttons, Ctrl/⌘ + scroll or "last hour" presets, drag to move in time, or pick a range on the overview; **Live** keeps it at the current time. Tasks outside the search and filters are grayed out. Agents are recorded by `atm` since 0.12.0; older tasks show as "Unattributed"
- **Progress** - Burndown chart (remaining vs. scope, with a forecast) and per-phase completion estimates in agent working time; click a phase to focus the chart. Agent utilization compares agent work time with calendar time (24/7) and working time (8 h, Monday to Friday), overall and per agent. Estimates are most accurate with `started_at`/`completed_at`, which `/atm-do-task` and `/atm-loop-tasks` write since 0.7.0
- **Saved view per project** - Filters and search, the tab, each tab's options (Kanban, Progress focus, graph hide/gray out) and the zoom of the graph and the Agents timeline come back when you reopen the dashboard. Each project keeps its own (by `meta.id` in `tasks.json`); **Reset view** clears it. A `#view=` link still opens that tab
- **Light and dark mode** - Follows your system by default; switch between System, Light and Dark in the menu at the top right
- **Themes** - Default, Nord, Solarized, Catppuccin, Tokyo Night, Ayu, Night Owl, Gruvbox, Noctis, Sublime Material and High contrast, each in light and dark, checked for readable contrast (see [docs/theme-validation.md](docs/theme-validation.md)). Theme and mode are remembered per browser
- **Live claims** - In-progress tasks show which agent works on them, on which branch, and since when
- **Auto-refresh** - On by default every 5s; the toggle and interval (in the menu next to the reload button) are remembered per browser. A poll that finds `tasks.json` unchanged transfers and redraws nothing (`304 Not Modified`)
- **The archive** - The header counts the archived tasks, and the footer says when `tasks.json` has grown big enough to archive. The archive is loaded only for the Progress tab, the activity details and **Include archived**
- **What's new, Help and About** - The version next to the title opens the release notes (a "new" marker appears after an upgrade); the footer's **Help** explains the dashboard, and **About** shows atm's version and the project's vocabularies and workflow
- **Manual reload** - Click reload button for instant refresh

### Starting the dashboard

Run `/atm-serve --open` (see [Skills Reference](#atm-serve)). The dashboard needs atm's server: it loads the list of
projects and their files from it, so opening the HTML file another way doesn't work.

To have it start whenever you log in, run `atm service install` once (on macOS and Linux): it writes a login item, a
LaunchAgent on macOS or a systemd user unit on Linux, that runs `atm service start --all` from your next login on.
`atm service status` says whether it is installed, and `atm service uninstall` removes it. A Homebrew atm's login item
starts the atm Homebrew keeps up to date, so it lasts across upgrades.

### Opening the dashboard from another machine

atm's server listens on this machine only (`127.0.0.1`): nothing on the network can reach it. To open the dashboard
of a development server from your laptop, forward a port of the laptop to it over SSH. On the laptop:

```bash
ssh -N -L 8765:127.0.0.1:8765 build-box
```

then open `http://localhost:8765/` in the laptop's browser. `build-box` is the server's name as you reach it over
SSH, and `8765` the server's port: `atm service status`, run on the server, prints this command with its port. The
laptop's side may be any free port (`-L 9000:127.0.0.1:8765`, then `http://localhost:9000/`). Leave the command
running while you use the dashboard; Ctrl-C closes the tunnel.

This is for your own machines: anyone who can use the tunnel acts as you on the server, through the dashboard
(reviews, the inbox, your workspaces). atm's server must be running there first: `atm service start` on the server,
or `atm service install` once, so it starts whenever you log in there.

### Adding another machine's projects (the app)

In the atm app, a workspace's **Add project…** has **From another machine…**: it adds a machine you reach over SSH
(its host, as in `~/.ssh/config`), installs what atm needs to talk to atm there on the first connection, then lists
that machine's projects for you to choose, or all of one of its workspaces, now and later. A machine added before is
listed there too, straight to its projects.

Don't see your project? Run `atm db migrate` once in its folder on that machine: atm there lists only the projects it
has met, so a clone nobody ran atm in yet is missing (`atm db init` for a folder with no tasks yet). The app doesn't
create projects on another machine.

Another machine's projects then work as your own, named with their machine (`ATM @ build-box`), atm on that machine
answering for them. While the machine is away, a project's page keeps what it last showed, dimmed and read-only, says
what happened, and has **Retry now**; its right-click has **Copy path on build-box**. In the browser, the dashboard
only lists them.

### Watching live progress

1. Start the dashboard (auto-refresh is on by default, every 5s)
2. In another terminal, start Claude Code and run `/atm-loop-tasks`
3. Watch tasks move from todo → in_progress → done in real time

---

## Git Push Strategies

**Workflows.** A project pushes its work in one of two ways, saved in `tasks.json` (`atm project workflow set
direct|pull-request`; `/atm-create-tasks` and `/atm-push` ask once): **direct** pushes to the main branch,
**pull-request** pushes a branch and opens or updates its pull request. Your project's `CLAUDE.md` comes first if it
says how to push. Either way, `/atm-push` watches CI and fixes failures; see [`/atm-push`](#atm-push).

The `/atm-loop-tasks` skill supports flexible git strategies (its pushes go through `/atm-push`):

| Strategy              | Command                          | When to use                           |
| --------------------- | -------------------------------- | ------------------------------------- |
| Commit only (default) | `/atm-loop-tasks`                | Local history, push manually later    |
| No git                | `/atm-loop-tasks --no-commit`    | You want full manual control          |
| Commit + push         | `/atm-loop-tasks --push`         | Real-time backup, CI after every task |
| Batch push            | `/atm-loop-tasks --batch-push`   | Clean remote history, single CI run   |
| Periodic push         | `/atm-loop-tasks --push-every 5` | Balance: CI every 5 tasks             |
| Human-in-the-loop     | `/atm-loop-tasks --pause --push` | Review each task before pushing       |

---

## Tips & Best Practices

### Ask the agents

You can use natural language to trigger atm's skills: just say let's plan a sprint for instance, instead of /atm-plan-sprint. If they don't understand mention atm and ask them to read the skills once. Or ask for your agent to help fix, if you need to fix something with the tasks or project.

For instance, if you restructured your project and all file references are now stale, just ask the agent to go through each task and fix the references. With a project with hundreds of tasks, this takes only a minute or two.

### Task granularity

Each task should be completable by a single agent in under 10 minutes. If a task description is longer than a paragraph, it should probably be split.

### Dependencies

Use dependencies to enforce execution order. A task won't be picked up until all its dependencies are `done`. This prevents issues like "write tests for code that doesn't exist yet."

### Software Development Process

If you are familiar and comfortable with Scrum or agile software development processes, follow a clean Backlog, Sprint separation. Add tasks to a Backlog. Ask your agent to plan a sprint, they will recommend tasks that relate together to create a sprint with a recommended name, goal, etc.

If you rather don't bother with all this, just go straight into creating your tasks and starting them directly. Using sprints give you a lot more flexibility, focus and visibility, though. I'd recommend trying it out.

### Manual intervention

You can change tasks while the loop runs: ask an agent in another session, or run `atm` yourself, which locks the
file so your change and an agent's can't overwrite each other. Changes are picked up on the next iteration. Use this
to:

- Skip a task that's no longer needed (`atm task state <id> skipped --reason '…'`)
- Block a task so the agent doesn't pick it up (`atm task state <id> blocked --on user --question '…'`)
- Add new tasks mid-loop (`/atm-create-tasks`)
- Change a task's description or dependencies (`atm task edit <id> --description … --add-dep …`)

### Multiple agents

See [Running agents in parallel](#running-agents-in-parallel).

---

## Running agents in parallel

You can run several `/atm-loop-tasks` (or `/atm-do-task`) sessions on one project at the same time. atm makes sure
they don't take the same task or overwrite each other's changes to `tasks.json`.

**Recommended setup: one git worktree per agent.** Agents that edit code in the same folder step on each other's
files and builds, which atm can't prevent. Give each agent its own worktree and branch from the same clone:

```bash
git worktree add ../myproject-agent2 -b agent2
cd ../myproject-agent2 && claude      # then /atm-loop-tasks
```

Merge each branch back as usual (or open a PR per branch).

**What atm guarantees**

- **One writer at a time.** Every status change goes through `atm`, which takes a lock,
  re-reads `tasks.json`, changes one task and writes the file atomically. The dashboard and other agents never see a
  half-written file, and two changes never overwrite each other.
- **Claims.** `atm loop next --claim` picks the next task and claims it in one step. Claims record the agent (each Claude
  Code session has its own identity, and so does each worktree a session's subagents work in, e.g.
  `claude:e5ea9db0@agent-2`), branch and worktree. They are stored in the clone's `.git` directory, so agents
  in different worktrees of the clone see each other's claims straight away. A task finished, blocked or sent for
  review in one worktree isn't handed out again in another before the branches merge, and a block or a review can be
  answered from any worktree: the one where the task waits picks the answer up with its next atm command. The
  dashboard shows every worktree's tasks and claims on the project's board, before anything merges.
- **Leases.** A claim lasts two hours (`"lease_minutes"` in `tasks.json`'s `meta` changes the length). Every atm
  command the agent runs renews it. A long command (a full test suite, a build) runs after
  `atm claim hold <id>` in the same shell (`atm claim hold T-1 && npm test`): atm runs nothing, it keeps the claim
  alive while that shell runs. If an agent crashes, its task goes back to
  `todo` when the lease runs out, with a failure note saying whose lease expired.
- **Merging `tasks.json`.** A git merge driver (registered automatically) merges `tasks.json` task by task, field by
  field: a field changed on one branch comes from it, and one changed on both keeps the later change. Notes, commits
  and the other lists that only grow keep every entry from both branches. Tasks added on both branches are both kept,
  and the incoming ones are renumbered if their IDs collide.
- **Clean commits.** The skills commit only the files a task changed plus `tasks.json`, never `git add -A`, so a
  commit doesn't carry another agent's unfinished work.
- **Live view.** In-progress tasks on the dashboard show who works on them, on which branch, and since when.

**What it doesn't do**

- Two agents in the **same** working tree can still edit the same source files. Use worktrees.
- Agents on **different machines or clones** don't see each other's claims; they may start the same task, and the
  merge driver then reconciles the statuses.

### atm's commands

`atm` is the command the skills run, and you can too: run it from the project. Every command takes `--json`, and
`atm help` lists them all; `atm completion` turns on shell completion.

| Command                                                                                                   | What it does                                                                                                                                                                              |
| --------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `atm project status`                                                                                              | The overview: counts, what is in progress, in review or blocked, what's next                                                                                                              |
| `atm task details <id>...`, `atm task deps <id>`                                                                       | Tasks in full (with notes); what a task waits for and what waits for it                                                                                                                   |
| `atm task list [--status S] [--sprint S] [--backlog] [--label L] [--ready] [--blocked] [--in-pr] [--archived]` | One line per task                                                                                                                                                                         |
| `atm loop next [--sprint S \| --tasks T-1,T-5 \| --all \| --backlog] [--claim]`                                | The task the loop would take next (and claim it); the active sprint by default                                                                                                            |
| `atm sprint list \| add \| edit \| start \| close`, `atm sprint move <id>... --to <S>`, `atm sprint backlog`                 | Sprints, moving tasks between them and the backlog                                                                                                                                        |
| `atm task state <id> in_progress \| done \| todo \| skipped`                                                                     | Change a task's status (`--note` for an outcome or handoff; back to `todo` with `--reason` when it failed, or to reopen it)                                                                                                        |
| `atm task state <id> in_review --note T`, `atm task review approve \| request-changes \| reject <id>`                                                  | Ask for a review; decide it (yours: no skill does it on its own). A task leaves review only by its decision                                                                                                                                               |
| `atm task state <id> blocked --on user\|agent --question Q`, `atm task state <id> todo --answer A`                             | Ask for a decision; answer it                                                                                                                                                             |
| `atm task note <id> TEXT`                                                                                      | Add a note to a task                                                                                                                                                                      |
| `atm task add`, `atm task edit <id>`, `atm doctor`                                                                   | Add tasks (one, or many with `--json-file`), change a task's definition, check the file                                                                                                   |
| `atm vcs commit <id> --file F...`                                                                             | Commit exactly those files plus `tasks.json`, with the project's commit message                                                                                                           |
| `atm project workflow [set direct\|pull-request]`                                                                 | Show or set the project's workflow                                                                                                                                                        |
| `atm db archive`, `atm db unarchive <id>...`                                                                    | Move finished tasks to `tasks-archive.json`, or bring them back                                                                                                                           |
| `atm claim list`, `atm claim heartbeat <id>`                                                                        | Who works on what, with time left on each lease; extend your claim's lease                                                                                                                |
| `atm db init`                                                                                                | Register the `tasks.json` merge driver (the skills do this automatically)                                                                                                                 |
| `atm service [start\|stop\|status] [--open] [--all]`                                                        | The dashboard server, one for all your projects                                                                                                                                           |
| `atm service install`, `atm service uninstall`                                                               | Start the dashboard server whenever you log in (macOS and Linux), or stop doing so                                                                                                        |
| `atm workspace list \| create \| delete \| rename \| projects \| add-project \| remove-project \| prune`        | The workspaces, named lists of the projects the dashboard shows (`default` always there)                                                                                                  |
| `atm vcs repository [URL [--from OLD]]`                                                                   | The repository's web address, for commit and PR links (`atm db init` takes it from `origin`); after a move, setting the new one also moves the tasks' recorded PR links from the old address |

The full analysis (scenarios, failure modes, the alternatives considered) is in
[docs/parallel-agents-design.md](docs/parallel-agents-design.md).

**Fewer permission prompts.** The skills run plain `atm …`, and Claude Code's copies (`atm agents install`)
pre-approve the commands they use while they run (their `allowed-tools`, one command at a time), so you don't need to
do anything for them. That approval ends with your next message, though: if you also want atm's reads approved when
you ask Claude for something outside a skill ("what's the status?"), add rules for them to your project's
`.claude/settings.json` (or `~/.claude/settings.json`); they keep working across upgrades:

```json
{
  "permissions": {
    "allow": ["Bash(atm project status:*)", "Bash(atm task list:*)", "Bash(atm task details:*)", "Bash(atm task deps:*)"]
  }
}
```

Don't allow `Bash(atm *)` or a whole group: `atm task review` (approving, rejecting or asking for changes) is yours to
decide, and an agent should have to ask before it runs one.

---

## Project Structure

```
agentic-task-manager/
├── Cargo.toml                   # The Rust workspace; atm's version
├── crates/                      # atm, one crate per layer (atm-cli is the `atm` binary)
├── app/src-tauri/               # The Agentic Task Manager app (Tauri), on the same layers
├── skills/atm-*/SKILL.md        # The skills, embedded in atm (`atm agents install`)
├── docs/agent/                  # What `atm docs <topic>` prints for agents
├── dashboard/                   # The dashboard: Svelte 5 + TypeScript, built into dist/ and embedded in atm
├── tests/scripts/               # The CLI suite, run against the binary
├── packaging/                   # The release: signing, the Homebrew formula, the public skills repo
├── .agentic-task-manager/       # This repo's own atm task list (we dogfood atm)
├── docs/                        # Requirements, designs, plans, ADRs and the coding guides
├── .github/workflows/           # CI, the release, the Homebrew formula and the skills export
├── AGENTS.md                    # Development notes for agents
├── README.md                    # This file
└── LICENSE                      # Apache License 2.0
```

---

## Development

atm is Rust (`crates/`, one crate per layer, the [Rust guide](docs/guides/rust.md)); the dashboard is Svelte 5,
TypeScript and Vite (`dashboard/`, the [Svelte guide](docs/guides/svelte.md)), built into a **single self-contained
HTML file** (`dashboard/dist/tasks-dashboard.html`, never committed) that the binary embeds, so build it before
`cargo build`; the app is Tauri 2 (`app/src-tauri/`, the [Tauri guide](docs/guides/tauri.md)), a member of the same
workspace. [AGENTS.md](AGENTS.md) has the conventions, the tests' rules and CI.

### Prerequisites

On every platform:

- **git**
- **Rust** through [rustup](https://rustup.rs): the toolchain pinned in `rust-toolchain.toml` installs itself on the
  first `cargo` command
- **Node.js 24** and **pnpm 12.14.0**, pnpm from its [standalone installer](https://pnpm.io/installation) (not
  corepack, not npm). `dashboard/package.json` pins both (`devEngines`): pnpm switches to the pinned version and
  downloads the pinned Node.js when yours differs
- [cargo-make](https://github.com/sagiegurari/cargo-make) (`cargo install --locked cargo-make`), which builds the
  dashboard after the Rust types it imports
- Optional: [cargo-nextest](https://nexte.st) and [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) for its test and
  coverage tasks, and [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) 0.20.2; Docker for the screenshots and
  the agent sandbox

Per platform, for the app (`cargo build` builds the whole workspace, the app included):

| Platform | Install                                                                                                         |
| -------- | --------------------------------------------------------------------------------------------------------------- |
| macOS    | Xcode's command line tools (`xcode-select --install`)                                                           |
| Linux    | A C toolchain and WebKitGTK's development packages; on Debian and Ubuntu: `sudo apt-get install build-essential libwebkit2gtk-4.1-dev libxdo-dev` |
| Windows  | The [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with "Desktop development with C++"; WebView2 (Windows 10 and 11 have it); [Git for Windows](https://git-scm.com/download/win), whose Git Bash runs the scripts that need a POSIX shell |

Rust links with these C tools on macOS and Windows, so they are needed there even for the `atm` command alone. On
Linux, building only the command (`cargo build -p atm-cli`, or the `cargo install` in [From source](#from-source))
needs a C toolchain but not WebKitGTK.

### Build and run

```bash
cargo make build                 # atm-lib's types, the page atm and the app embed, then atm and the app
cargo make run-cli project status   # this checkout's atm, the page it embeds rebuilt first if its sources changed
cargo make run-app               # the app, the same way
cargo make dashboard-dev         # Vite dev server, on this checkout's atm and this repo's tasks
```

The dashboard imports the requests it sends atm as TypeScript written from atm-lib's types, so it is built, checked
and tested through cargo make, which writes them first (`cargo make types`), never with pnpm alone.
`cargo make dashboard-dev` runs this checkout's atm on a temporary state folder, so your own `atm service` is untouched; a
`cargo build` is enough for it to pick up an atm change. `cargo tauri dev` runs the app on the page's sources,
rebuilt as you edit; on Windows, run `pnpm run watch:page` in `dashboard/` yourself first (the
[Tauri guide](docs/guides/tauri.md)).

### Tests and checks

The dashboard's, from the repository root (each writes atm-lib's types first):

| Command                                                  | What it does                                                                                 |
| -------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| `cargo make dashboard`                                   | Builds `dist/tasks-dashboard.html` and CompMD's runtime; the version comes from `Cargo.toml` |
| `cargo make unit-dashboard` / `coverage-dashboard`       | The unit tests (`tests/unit/`, in Node), coverage held at the floor in `vitest.config.ts`     |
| `cargo make integration-dashboard`                       | The components rendered in jsdom, and CompMD's real processor                                |
| `cargo make checks`                                      | The repository checks (American English, tokens, security invariants, CI workflow, skills, …) |
| `cargo make dashboard-check`                             | Release notes, svelte-check, ESLint, Prettier and the repository checks                      |
| `cargo make integration-cli`                             | Builds atm, then the CLI suite against it (`tests/scripts/`)                                 |
| `cargo make e2e`                                         | Build, then the Playwright suite (`tests/e2e/`), without the screenshots                     |
| `cargo make e2e-visual`                                  | The screenshots, in Docker against Linux baselines                                           |

The rest, from the repository root:

| Command                                          | What it does                                                                    |
| ------------------------------------------------ | ------------------------------------------------------------------------------- |
| `cargo test`                                     | atm's and the app's Rust tests                                                  |
| `cargo clippy --all-targets -- -D warnings`      | The lints CI holds to                                                           |
| `cargo fmt --all`                                | Formatting                                                                      |
| `cargo deny check`                               | Licenses, advisories and sources of every dependency                            |
| `cargo make dev`                                 | While developing: clippy, then the unit tests with their coverage               |
| `cargo make unit`, `integration`, `e2e`          | The unit tests alone; the integration tests; the e2e suite                      |
| `cargo make coverage-rust`                       | Rust's unit coverage, failing under a crate's floor (`tests/coverage/floors.json`) |
| `cargo make ci`                                  | Every check CI runs                                                             |

The coverage tasks run shell scripts: on Windows, from Git Bash. CI runs the Rust build and the CLI suite on Linux,
macOS and Windows, and the dashboard's checks and Playwright on Linux.

**Tests.** e2e specs play atm serve's API with fixtures from `tests/fixtures/` as each project's `tasks.json`, and
fail on any external request. They run against the build. Screenshots have Linux baselines only, made in the pinned
Playwright container (on macOS the tests skip); CI generates missing ones for you to commit.

**Releasing.** Bump `version` in `Cargo.toml`, with entries in `CHANGELOG.md` and `WHATS-NEW.md`
(`pnpm run check` enforces them); [packaging/README.md](packaging/README.md) has the rest, the app's bundle included.

---

## Future Vision

### Multi-tool support

`tasks.json` is plain JSON - any tool that can read/write files can participate. Future adapters planned for:

- **OpenAI Codex CLI**
- **Cursor** (via `.cursorrules`)
- Open Code
- Pi
- ...

### Multi-machine coordination

Claims shared between clones on different machines, through refs on the shared remote (see the design doc).

### External tool sync

MCP servers to sync `tasks.json` bidirectionally with GitHub Issues, Linear, or Jira.

### AI task estimation

Optional `estimated_minutes` and `actual_minutes` fields with burndown chart in the dashboard.

---

## Contributing

Contributions welcome! Please open an issue or PR on [GitHub](https://github.com/solo-swe/agentic-task-manager).

## License

Apache License 2.0 - see [LICENSE](LICENSE). Releases before 0.46.0 were under the MIT License.

## Author

**Hakan Serce** - [blog.hakanserce.com](https://blog.hakanserce.com) · [GitHub](https://github.com/hakanserce)
