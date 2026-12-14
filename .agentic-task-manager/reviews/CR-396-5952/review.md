+++
id = "01a27557-0b06-73b5-b6bb-57c1e52a5952"
number = 396
title = "Security: machines and remote projects (I40)"
status = "approved"
tasks = ["ATM-1045"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T16:16:08Z
updated = 2026-12-14T16:26:32Z
+++

The security entry for machines and remote projects: **I40** in `docs/security-architecture.md` (I37 and I38 are taken by the remote access design).

## What it says
- **`machines.json`** holds each machine's ID, name, host, user, port, route and when it was added: never a credential or a host key.
- **A workspace's remote entries** hold the machine's ID, its workspace there and either `all` or a project's ID, name and folder there. These are what the machine answered when the user chose the project.
- **Both files are written only on the user's action.**
- **Host and user** are checked from the user's entry and from the file alike. Neither may start with `-` or hold a space, a quote, `@` or a shell character. `ssh` gets one destination, `user@host`, with no port and no option.
- **Nothing else a machine answers is written to disk.** The page's last answers stay in memory.
- **The user's own choices are kept as for a local project**: a view's filters, files ticked as viewed, the tabs' addresses. These can name a remote project's sprints, labels or file paths. Please check that this is acceptable.
- **A remote document's links stay in its project.** A link with a scheme or a host goes only where `open_url` allows (I25). The project menu offers only *Copy path on <machine>*.

## Tests added
- `api-remote.test.ts` "a link in a remote document stays in its project, on its machine": a relative link becomes that project's documents route on its machine. A link that leaves the project, or that names a scheme, a host or a Windows path, is no document.
- `state.test.ts` "come after its own…": the list kept for the next start is called once, with the workspace's own entries, and holds nothing of the machine's answer.

The other tests named already existed: atm-common's machine tests, atm-lib's `ssh_is_given_the_host_with_its_user_and_never_a_port`, the app's and the CLI's machine commands, `documents.test.ts` and `project-menu.test.ts`.

## Checks run
Both unit test files pass, and so do the repository checks (928).

## Differences from the design
The design's sketch (§9) didn't say that the workspace entries keep the name and folder the machine answered. The entry says so.
