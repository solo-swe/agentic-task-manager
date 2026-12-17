---
md:
  version: 1
  import:
    - from: "@comp-markdown/chart@1"
      names: [chart]
    - from: "@comp-markdown/data-table@1"
      names: [data-table]
    - from: "@comp-markdown/embed-spotify@1"
      names: [embed-spotify]
    - from: "@comp-markdown/embed-youtube@1"
      names: [embed-youtube]
title: CompMD components in a review
runs:
  - {day: "Dec 11", result: failed, runs: 1}
  - {day: "Dec 12", result: passed, runs: 1}
  - {day: "Dec 12", result: failed, runs: 11}
  - {day: "Dec 12", result: canceled, runs: 4}
  - {day: "Dec 13", result: passed, runs: 2}
  - {day: "Dec 13", result: failed, runs: 1}
  - {day: "Dec 13", result: canceled, runs: 6}
---

# {{md.doc.title}}

A test of four CompMD packs that atm doesn't bundle, so the viewer loads them from the registry: a chart, a data
table, a Spotify embed and a YouTube embed. The data is the 0.49.0 release's CI runs on the sprint branch.

## A chart

:: chart[CI runs during the 0.49.0 release, by day and result: 26 runs, 13 failed, 10 canceled, 3 passed] {type=bar rows=(md.doc.runs) x=day y=runs series=result ylabel="CI runs"}

## A data table

::: data-table {rows=(md.doc.runs) columns=["day", "result", "runs"]}
| day | result | runs |
| --- | --- | --- |
| Dec 11 | failed | 1 |
| Dec 12 | passed | 1 |
| Dec 12 | failed | 11 |
| Dec 12 | canceled | 4 |
| Dec 13 | passed | 2 |
| Dec 13 | failed | 1 |
| Dec 13 | canceled | 6 |
::: /data-table

## A Spotify embed: Today's Top Hits

:: embed-spotify[[Today's Top Hits on Spotify](https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M)]{url="https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M"}

## A YouTube embed

:: embed-youtube[[YouTube's player demo video](https://youtu.be/M7lc1UVf-VE)]{url="https://youtu.be/M7lc1UVf-VE"}
