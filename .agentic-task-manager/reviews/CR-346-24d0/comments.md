## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-13T00:11:04Z · c1
  Not a lot of people use Homebrew on Linux.  We should explain the other options promptly for Linux users.

## (the review) · round 1 · t2
- [ ] **Hakan Serce** · 2026-12-13T00:13:47Z · c2
  When folks are installing atm from source, an issue is, atm shows its own project as well in the project list. We need to fix that, assuming the more common case is the user case rather than developer case, I would say adding atm project to the projects list should take an extra step to add the project explicity, it shouldn't automatically appear. And users (99.9999% case if we are successful), will never need to see or use that step, so atm won't show in their projects list in atm.

## README.md:60 · round 1 · t3
> ## Quick Start

- [ ] **Hakan Serce** · 2026-12-13T01:46:33Z · c3
  We should have two quick start and with a link in the begining we should jump to the right section: 1- Quick Start with CLI (best if you want a lightweight installation or if you are working on a remote host), 2- Quick Start with Desktop App (best if you are on a MacOS, Windows, Linux desktop)

## README.md:64 · round 1 · t4
> **macOS and Linux**, with [Homebrew](https://brew.sh):

- [ ] **Hakan Serce** · 2026-12-13T01:47:11Z · c4
  We should have another Linux section for folks not using Homebrew (most of the linux people)

## README.md:85 · round 1 · t5
> ### Create tasks

- [ ] **Hakan Serce** · 2026-12-13T01:49:28Z · c5
  This is out of context, we should have a single paragraph explanation of what the flow of atm is, and then start with creating an example project, installing/starting an agent harness (Claude Code could be used as an example, and pointers for other supported ones can be provided),
  and then an intiail prompt for the agent to create tasks.

## README.md:128 · round 1 · t6
> ## Moving from the plugin

- [ ] **Hakan Serce** · 2026-12-13T01:49:58Z · c6
  Get rid of this section. Too old at this point.

## README.md:166 · round 1 · t7
> ### Prerequisites

- [ ] **Hakan Serce** · 2026-12-13T01:50:20Z · c7
  We should point to this section from the quick start sections as well
