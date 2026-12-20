+++
id = "01a28de5-ea2f-73c7-9c70-aca6c60cb4c6"
number = 471
title = "ATM-1071: rounds are commits, their diffs derived, never stored"
status = "approved"
tasks = ["ATM-1071"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T10:43:04Z
updated = 2026-12-19T20:38:33Z
+++

ADR-018 §11 task 1: a review round is a commit, its diff derived and never stored. Built model first (no I/O, unit-tested on atm-vcs's fake and mocks), then wired in.

## What is in it
- **The model** (`atm-review/src/code_review.rs`): `RoundNumber`, `CommitId`, `Markdown`, `Round`, `CodeReview` (`add_round`, `start_of`, `recipe`, `span`, `whole`) and `DiffRecipe` with its options, version and key.
- **Version control** (atm-vcs's `VersionControl`, git's and the fake's, the fake checked against git in integration tests): `is_ancestor`, `submodules_at`, `file_changes` with diff options, `blame`, `blame_reverse`, `line_history`, range comparison (patch ID, then subject), `keep` and `kept`, `data_folder`.
- **A round's changes** with submodules walked under their paths (`changes()`), and **whose each line is** (`attribute()`, done ahead for ATM-1129).
- **Round keeps:** each commit round's commit kept under `refs/atm/rounds/<CR>/<N>` once the round is recorded. It survives a deleted branch and `git gc` in every worktree. A keep holding another commit is refused, and the command says the round is recorded but not kept.
- **The cache** in `.git/atm/cache/`, keyed by recipe. A broken entry is computed again.
- **The commit round kind** (`RoundKind::Commit { commit, version, baseline }`): `--range` writes one with no `rounds/N.diff`. Round 1 records the baseline, and a later round starts where the round before ended.
- **Commit picking by message is gone** (§9). Every commit of the range is in the round, including another task's. Attribution tells their lines apart.
- **Old reviews read as they are:** range, own-commits, working and files rounds, with their `.diff` files.
- `docs/agent/reviews.md` and `docs/security-architecture.md` (I32) are updated.

## To check
- The baseline is on round 1's record (`baseline`), not in the review header, so `ReviewHeader` and its ~40 literals stay as they are.
- A commit round still lists its files (`files`), so a list of rounds reads no diff.
- ATM-979's scenarios: those of removed behavior (own commits, other work left out) are rewritten to ADR-018's rule. The 17 ignored ones still fail, as before. Four ignore reasons now name the ADR task that answers them (ATM-1129, ATM-1131). The rest wait on the `--file` view, submodule walking in the views, and anchors (ATM-1130).

## Questions for you
1. **Pushing and fetching the keeps.** The task says they are "pushed with the review". Today atm writes them in the clone only. Pushing them means either a push refspec in the clone's git config (`remote.origin.push`, which changes what a plain `git push` pushes) or `/atm-push` pushing `refs/atm/*` explicitly. Fetching needs the same choice. Which do you want? This touches git config and a skill, so I left it to you.
2. **`--file` as a view.** It needs a page mode that shows a document whole on a commit round, and a change to how agents open a document review (commit first, then `--file` names a file of the round). Should it be done here, or split into its own task?
3. **The agent sandbox:** `docs/agent/` changed, so it should run before the release PR. It needs your API key.
