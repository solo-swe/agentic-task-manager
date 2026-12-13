+++
id = "01a26d80-05c5-7549-be62-aa4f46aa1715"
number = 350
title = "README revision for CR-346: two quick starts, Linux without Homebrew, a first project"
status = "approved"
tasks = ["ATM-992"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T03:43:56Z
updated = 2026-12-13T03:54:35Z
+++

The README revision that answers CR-346's comments c1 to c7 (dd0ae3c). It continues ATM-989's README (6119a3d6, reviewed in CR-346). CR-346 was closed so that this revision gets a review whose rounds can be added, because atm lets only a review's author add rounds.

## What to check

- **c3, c7:** two quick starts linked under the title, one with the CLI and one with the desktop app. Each links the Prerequisites.
- **c1, c4:** on Linux, the release archive comes first: download, checksum, unpacking into `~/.local/bin`, and what to do if that isn't on the PATH. Homebrew is an aside. The Installation section follows the same order, with building from source for systems without glibc 2.35.
- **c5:** a paragraph on how atm works, then *Your first project*: an example repository, starting the harness (Claude Code, and the others `atm agents install --harness` writes for), a first `/atm-create-tasks` prompt, then doing or looping the tasks.
- **c6:** *Moving from the plugin* is removed, along with the note at the top that linked to it.
- **c2** (atm's own repository showing in the project list) is a code change, not part of the README. It's proposed as a separate task, which waits for your confirmation.

CR-346's comments and the replies (c8 to c14) say the same per comment.
