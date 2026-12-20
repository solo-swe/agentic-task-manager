# ATM-1129: each line of a review is owned by the task that wrote it

Tested on 2026-12-19 in Chromium, against the build, in a 1200×700 window. The page is CR-2, a review of ATM-1 whose
range also holds a commit of ATM-2: it changed `src/a.rs`'s line 9 and all of `src/b.rs`. The page's data is what atm
answers for such a range, each file's `review_lines` from the commits' tasks.

## This review, the default

| Light | Dark |
|---|---|
| ![](this-review-light.png) | ![](this-review-dark.png) |

The files sidebar starts on *This review*: `src/b.rs`, only ATM-2's, isn't listed, and its diff isn't shown. The
counts in the sidebar's header are the listed files'. `src/a.rs` is listed, as ATM-1 changed its line 3, and its whole
diff shows, line 9 too.

## Everything in the range, this review's lines colored

| Light | Dark |
|---|---|
| ![](range-colored-light.png) | ![](range-colored-dark.png) |

*Everything in the range* lists `src/b.rs` too. *Color this review's lines* (the palette button beside Wrap, off by
default) draws ATM-2's changes in gray: `src/a.rs`'s line 9 on both sides and `src/b.rs`'s change. ATM-1's line 3
keeps the change color. Both choices are kept in this browser, with the layout.

The toggle shows only when the range holds a file the review's tasks didn't change, and the coloring button only when
atm said whose the lines are: a review of no task, or of the working tree, looks as before.

## The same review in the terminal

`atm review show CR-1 --round 1` ends with the review's lines, as in the CLI suite's test (*a range holding another
task's commit*):

```
This review's lines (its tasks'):
  a.txt: lines 2, 4; deleted 2
  b.txt: another task's
```

With `--json`, the same is `review_lines`, by path.

## Tests

- e2e, `reviews.spec.ts`: *This review lists its own files, Everything in the range all; its lines colored apart
  from others' on asking*.
- Unit, `page.test.ts`: the review's own files and lines.
- CLI suite, `reviews/keys.test.mjs`: *a range holding another task's commit*.
- Rust: atm-review's attribution, the record applied and the cache; atm-lib's `review_lines`; the page route; the
  terminal text.
