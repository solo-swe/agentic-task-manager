# Switching tabs back to a long review: findings and a proposal (ATM-1499)

Measured with `dashboard/tests/e2e/tab-switch.spec.ts`: the app's tabs as the e2e suite drives them (the page in app
mode, its commands answered by the fixture), a review of 94 files (about 3,000 lines) and 30 threads, scrolled deep,
then another tab and back, six times. Each frame from the click until nothing changes for 20 frames is recorded.

## Part 1: what a switch back does now

Showing a tab again builds its page from nothing. Leaving it destroyed the page; what it had (its place, folds, find,
filter) was parked for the tab (`tab-parked.ts`) and is put back.

| | Chromium | WebKit (Linux, the test engine) |
|---|---|---|
| The review's frame (`#reviews-tab`) | 8 ms | 11 ms |
| Nothing of the review drawn | 1 to 3 frames | 1 to 2 frames |
| The page: tree, file cards and threads, in one block | 51 to 65 ms | 79 to 92 ms |
| The first diff line | 61 to 76 ms | 89 to 105 ms |
| Nothing changes any more | 88 to 114 ms | 90 to 106 ms (once 182) |
| The place | right at once | right at once (once it moved) |

- **Every switch reads the whole review again** (`project_review`): its answer is kept by `ReviewsTab`, which is
  destroyed with the tab. The fixture answers at once, which hides the largest part: a real service takes 75 to 101
  ms (CR-690), 199 to 219 ms (CR-689) and 240 to 272 ms (CR-691), over HTTP. So a real switch back to a long review is
  about 300 ms, two thirds of it with the review's place empty.
- **Then the page is built in one synchronous block**: about 45 ms in Chromium and 70 ms in WebKit after the frame is
  there.
- What the eye sees: the old tab gone, one to three empty frames, then the page at once. In Chromium rows keep coming
  in below for three frames more.

**No rebuild reaches 10 ms.** Skipping the read would leave the build, several times over the bar; making the build
of 94 cards, the tree and 30 threads 5 to 9 times faster is not in sight. So the redraw can't be made fast enough or
hidden, and Part 2 is the way.

## Part 2: keeping tabs mounted

### What a mounted page holds (Chromium, after garbage collection)

| Page | Elements in it | Nodes in the document | JS heap |
|---|---|---|---|
| The list | 360 | 4,436 | 8.0 MB |
| The board | 287 | 4,544 | 8.5 MB |
| The long review | 6,500 to 7,170 | 22,700 to 23,200 | 23.4 to 24.4 MB |
| After leaving it | 438 | 6,289 | 14.1 MB |

A long review kept mounted costs about **17,000 nodes and 10 MB** over what its data costs cached anyway. A board or a
list costs a few hundred elements.

### Hiding a mounted page and showing it again

The long review hidden and shown six times, the time from the change to the next frame drawn:

| Hidden by | Chromium | WebKit (Linux, the test engine) | Place kept |
|---|---|---|---|
| `display: none` | 14 to 16 ms (the next frame) | 59 to 68 ms | yes, in both |
| `visibility: hidden` | 3 to 16 ms | 37 to 55 ms | not in Chromium |
| `content-visibility: hidden` | 13 to 17 ms | 58 to 63 ms | not in Chromium |

- In Chromium a kept page is back on the next frame, nothing seen moving: the bar is met, as no change can show sooner
  than the next frame.
- The test's WebKit (Linux, headless, painting in software) takes 40 to 60 ms even to paint the page again with its
  layout kept, so it can't judge the bar. **The macOS app needs a measurement on a Mac** before the numbers for WebKit
  are known.

### What browsers learned, and what it means here

- **Background tabs are throttled** (timers, animation frames, work paused): a hidden page here must stop what it does
  on its own, its reload on window focus (`ReviewsTab`), its live subscriptions, and its window-wide keys (the review's
  `keydown`, its find's capture) must answer only while it is the active tab.
- **Frozen and discarded tabs**: under memory pressure a browser unloads the least recently used tab and restores it
  from its saved state when it is shown again. Here: keep a few pages mounted, the least recently shown one destroyed
  past the limit, restored as today from what it parked. Nothing new is needed for a page that isn't kept.
- **The back-forward cache** keeps a whole page in memory, with a limit on how many and for how long: the same limit
  by count, and by time if wanted.
- **`inert`** keeps a hidden page out of focus and the accessibility tree.

### The canvas

The same long review on the canvas prototype (CR-689), one run each:

| | Today's pane | The canvas |
|---|---|---|
| Elements in the page | 5,300 to 6,800 | 1,850 |
| Page built, Chromium / WebKit | 50 to 63 / 83 ms | 47 to 50 / 58 ms |
| Drawn, Chromium | 56 to 78 ms | 59 to 79 ms |

It isn't faster to come back, so keeping pages mounted is worth it there too; at a third of the elements, more pages
could be kept. How many waits for the decision on the canvas.

### The proposal, in two steps

1. **Keep the last review page for each tab** (`ReviewsTab`'s answer, parked like its place), so a switch back shows it
   without reading the review again; a read afterwards brings what changed, as the page does now on focus. This alone
   takes away the read, the largest part of a real switch, for every review and however many tabs are open. It also
   keeps the texts of the files in sight, so their lines are there at once: the canvas shows a file's placeholder for
   one or two frames (15 to 40 ms) while they are asked for again. Built first, then measured again.
2. **Keep the review pages of the last few tabs mounted** (four, to begin with, more with the canvas), once the Mac's
   numbers show `display: none` is fast there: each hidden with `display: none` and `inert` when its tab isn't shown,
   shown again by taking that away. A page past the limit is destroyed and restored from what it parked, as now,
   a comment being typed included (with a test). `ReviewPage` reads nothing from the page's shared state, only its
   props, so it can stay as it is. **Whether a page is the one shown is told in one place**, and `ReviewsTab`'s reads
   of the shared state (12), its listeners, subscriptions and timers hang on it, so a listener added later can't
   forget to ask.
3. **Other pages stay as they are** until measured: a board or a list is a few hundred elements. They read the page's
   shared state for one project at a time, so keeping them mounted for other projects would need per-tab state, a far
   larger change not proposed here.
4. **A timed test** of the switch (`@timed`): in Chromium the page back on the next frame, the same place and rows in
   every frame from it; WebKit's numbers taken on a Mac. It replaces the measurement, which prints its numbers and
   runs only when asked (`ATM_MEASURE=1`).

Cost: four long reviews kept are about 70,000 nodes and 40 MB. The change is in the layout's pages and `ReviewsTab`,
estimated at 200 to 300 lines with its tests.

### Open

- The macOS app's numbers for showing a kept page (WebKit painting on a real machine).
- How many to keep, and whether by time too.
