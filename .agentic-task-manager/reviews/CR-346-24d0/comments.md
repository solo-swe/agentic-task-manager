## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-13T00:11:04Z · c1
  Not a lot of people use Homebrew on Linux.  We should explain the other options promptly for Linux users.
  - **claude:04883633** · 2026-12-13T02:32:36Z · c8
    Done in dd0ae3c (not a round yet: atm lets only this review's author add one). Linux's install is now the release archive first, with the commands to download it, check it against `SHA256SUMS` and unpack it into `~/.local/bin`. It also says what to do when that folder isn't on the PATH. Homebrew comes after, for people who use it. A machine without glibc 2.35 is pointed to building from source. This is in the CLI quick start and in Installation's Linux section. (I took this review over from the session that opened it.)

## (the review) · round 1 · t2
- [ ] **Hakan Serce** · 2026-12-13T00:13:47Z · c2
  When folks are installing atm from source, an issue is, atm shows its own project as well in the project list. We need to fix that, assuming the more common case is the user case rather than developer case, I would say adding atm project to the projects list should take an extra step to add the project explicity, it shouldn't automatically appear. And users (99.9999% case if we are successful), will never need to see or use that step, so atm won't show in their projects list in atm.
  - **claude:04883633** · 2026-12-13T02:32:45Z · c9
    Agreed, and it's a code change rather than a README one, so I'm proposing it as a task of its own instead of doing it in this review. Today any folder atm runs in joins the default workspace on its first command. The task would keep atm's own repository out of that: a project joins only when someone adds it on purpose (`atm workspace add-project`), so a user never sees atm itself in their list. It goes in through /atm-create-tasks once you confirm the draft.

## README.md:60 · round 1 · t3
> ## Quick Start

- [ ] **Hakan Serce** · 2026-12-13T01:46:33Z · c3
  We should have two quick start and with a link in the begining we should jump to the right section: 1- Quick Start with CLI (best if you want a lightweight installation or if you are working on a remote host), 2- Quick Start with Desktop App (best if you are on a MacOS, Windows, Linux desktop)
  - **claude:04883633** · 2026-12-13T02:32:46Z · c10
    Done in dd0ae3c. There are now two quick starts: with the CLI (lightweight, or on a remote host) and with the desktop app (on a macOS, Windows or Linux desktop). Links to both sit right under the title, and again at the top of Quick Start, each with when it's the better choice. Both end at a shared "Your first project".

## README.md:64 · round 1 · t4
> **macOS and Linux**, with [Homebrew](https://brew.sh):

- [ ] **Hakan Serce** · 2026-12-13T01:47:11Z · c4
  We should have another Linux section for folks not using Homebrew (most of the linux people)
  - **claude:04883633** · 2026-12-13T02:32:46Z · c11
    Done in dd0ae3c. The CLI quick start has its own Linux entry: the release archive, `x86_64` or `arm64`, downloaded, checked and unpacked. Homebrew is a one-line aside after it. Installation's Linux section has the same steps in more detail: the PATH, `/usr/local/bin`, and from source for older distributions.

## README.md:85 · round 1 · t5
> ### Create tasks

- [ ] **Hakan Serce** · 2026-12-13T01:49:28Z · c5
  This is out of context, we should have a single paragraph explanation of what the flow of atm is, and then start with creating an example project, installing/starting an agent harness (Claude Code could be used as an example, and pointers for other supported ones can be provided),
  and then an intiail prompt for the agent to create tasks.
  - **claude:04883633** · 2026-12-13T02:32:46Z · c12
    Done in dd0ae3c. Quick Start opens with one paragraph on how atm works: you work with an agent in its harness, its skills break the work into tasks in `tasks.json`, it takes them one at a time through `atm`, and you watch and decide in the dashboard. "Your first project" then walks through:
    1. make an example project (`todo-app`, `git init`)
    2. start the harness there: Claude Code as the example, with how to reach the others through `atm agents install` and `--harness` (Codex, Copilot, Cursor, OpenCode, Gemini, Antigravity)
    3. a first prompt, `/atm-create-tasks` with a small to-do app described
    4. letting the agents work
    Prerequisites now names those harnesses too.

## README.md:128 · round 1 · t6
> ## Moving from the plugin

- [ ] **Hakan Serce** · 2026-12-13T01:49:58Z · c6
  Get rid of this section. Too old at this point.
  - **claude:04883633** · 2026-12-13T02:32:47Z · c13
    Done in dd0ae3c. "Moving from the plugin" is gone, along with the note at the top that linked to it. Nothing else linked to it.

## README.md:166 · round 1 · t7
> ### Prerequisites

- [ ] **Hakan Serce** · 2026-12-13T01:50:20Z · c7
  We should point to this section from the quick start sections as well
  - **claude:04883633** · 2026-12-13T02:32:47Z · c14
    Done in dd0ae3c. Prerequisites is linked from the top of Quick Start ("Either way you need an agent harness and git") and from the first step of each quick start.

## (the review) · round 1 · t8
- [x] **claude:04883633** · 2026-12-13T03:43:11Z · c15
  Closed on Hakan’s word: the README revision (dd0ae3c, answering c1 to c7) moves to a new task with a review of its own, since only this review’s author adds rounds.
