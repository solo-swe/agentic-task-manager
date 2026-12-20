# ATM-1105: a files round's rendered document shows the images it doesn't name

This checkout's atm (`target/debug/atm`, the dashboard built into it) served this repository through `atm _serve`, on
a private state folder. The page was read in Chromium (Linux).

| | What was done | Result |
|---|---|---|
| 1 | CR-359, round 3 (a files round of two files: `docs/test-reports/ATM-1017/report.md` and `docs/tests/compmd-components.comp.md`), Diffs, `report.md` in the Rendered view | All 11 of the report's screenshots load. Each image the round doesn't name came from the working copy, and no file request failed. Before the fix, each one got a 404 at the round's tree, so none showed. |

![CR-359 round 3, the report rendered with its screenshots](01-cr-359-round-3.png)

**Not run:** the app and a remote project. They need the Docker harness (`tests/remote-e2e/`). The change is in the
review page's own code, which the app shares.

## Tests

- Unit (`tests/unit/page.test.ts`), `filesRoundTrees`:
  - round N a files round: its side, with its files;
  - since a files round M: its side too;
  - a range round's side never;
  - none from the base, for a side a file doesn't have, or for a round not among the rounds.
- Unit (`tests/unit/review-data.test.ts`): a files round's side loads its own files at its tree, and every other file
  and image from the working copy.
- e2e (`reviews.spec.ts`): a files round's document shows an image it doesn't name, from the working copy, and never
  asks the tree for it. The spec's fixtures' rounds are now commit ranges: a files round naming no files can't happen.
