+++
id = "01a288e8-d0c4-71e7-a96c-5e4854b76975"
number = 448
title = "Find a review by its folder, not by reading every review"
status = "approved"
tasks = ["ATM-1113"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T11:28:08Z
updated = 2026-12-19T04:14:17Z
+++

The folder store found a review by reading every review's folder (447 here), on every read and on every write (a resolve did it at least twice). Now `find` reads only the folders its key names:

- `CR-n` and `CR-n.k`: the folders named `CR-n-…`. A reference counts only the reviews of its number, so `CR-8.1` and `CR-8.2` come out as a full read gives them.
- An ID: the folders ending in its last four hex digits, then every folder of those numbers, for the same reason.
- Nothing found there: every folder, as before (a folder renamed by hand still works). A clash (`CR-8` naming two) or an unreadable folder of that number is answered from the keyed read: a full read would say the same.

`ReviewStore::get_review`'s doc says it is a keyed lookup.

**Measured:** `atm review show CR-400 --json`, release builds, median of 15: 33 ms before, 24 ms after. What is left is the process and opening the project.

**To check:** `review_key`'s table (`folder/tests.rs`), and the new store tests in `folder/tests/folders.rs`: found by reference and by ID (with the `CR-8.2` reference), an unreadable folder beside it, and a review in a folder of another number.
