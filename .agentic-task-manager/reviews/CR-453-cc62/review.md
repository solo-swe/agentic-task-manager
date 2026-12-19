+++
id = "01a28aed-bbed-71b2-85e3-7f236deacc62"
number = 453
title = "Review rounds and task branches: why the branch, and what follows"
status = "open"
tasks = ["ATM-1071"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T20:52:45Z
updated = 2026-12-19T00:32:03Z
+++

c19: renames. `RepoPath` is only a path. A file is a `FileVersion` (commit, path), a rename is a `FileChange` of kind `Renamed`, and `FileHistory` with `path_in` follows a file across renames (§4.5.1). The code sketches and the diagram use them.
