# ATM-1134: a review's page loads in a fraction of a second however many rounds it has

## The cause

CR-453 has 15 rounds, most of them rounds of the review's own commits (ATM-786), and 14 chains. A round of own commits
has no tree of its own: it is rebuilt from the round before it, back to the first round, with a git diff per commit
for its binary files. The page asked for those trees again and again: once for the view, and twice for each chain and
draft it placed (the round it was made on and the round shown). Each ask rebuilt every round before it, with nothing
kept between asks. So a load cost about chains × rounds × commits git processes.

## The fix

`round_tree` takes a round's tree from its rounds when they kept it (`RoundDiffs::kept_tree`) and keeps one it rebuilt
(`keep_tree`). `RoundTrees` keeps each round's tree for as long as it lives. A page load (`shown_with`: the view, its
chains and drafts) and `atm review show --round` read their rounds through it, so each round's tree is rebuilt once.

## Measured

`GET /api/v1/projects/<id>/reviews/CR-453` on this checkout's atm, served by `atm _serve` on a private state folder for
this repository:

| View | Before (debug) | After (debug) | After (release) |
|---|---|---|---|
| round 15, the latest | 5.9 s | 0.56 s | 0.36 s |
| round 13 | | 0.50 s | 0.30 s |
| round 15 since round 13 | | | 0.36 s |
| CR-459, two rounds | 0.30 s | 0.29 s | 0.11 s |

The time you measured was 14 s, on the installed atm. A second load costs the same as the first: the trees are kept
for one load, not between loads (see the review's summary).

## On the page

| | What was done | Result |
|---|---|---|
| 1 | CR-453 opened in Chromium, on the debug atm | Its page shows 0.9 s after the address, with all 15 rounds and 14 comments. |
| 2 | The answer held back by the browser for 4 s | The page says "Loading CR-453… still reading it, 4 s" and counts on, where it used to say a bare "Loading CR-453…". |
| 3 | An answer that fails (the e2e test: a 404 "CR-2 has no round 9") | The page shows atm's message, and the loading line is gone. |

![1: CR-453 loaded](01-cr-453-loaded.png)
![2: A long read counts the seconds](02-a-long-read-counts-the-seconds.png)

## Tests

- atm-review, `rounds::tests::repository`:
  - through `RoundTrees`, a page's asks (a view since round 1, an anchor placed in round 3, round 3's tree) read each
    round's diff once, even across two loads; without it, each is read more than once;
  - a kept tree is taken as it is, and one rebuilt is passed on to be kept, so rounds that keep trees read no diff on a
    second load.
- The Rust workspace, clippy and fmt.
- e2e: the loading line counts the seconds after 2 s, and a failed read shows atm's message. The reviews and app specs
  pass.
