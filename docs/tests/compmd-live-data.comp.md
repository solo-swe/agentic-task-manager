---
md:
  version: 1
  import:
    - from: "@comp-markdown/chart@1"
      names: [chart]
    - from: "@comp-markdown/data-table@1"
      names: [data-table]
    - from: "@comp-markdown/embed-youtube@1"
      names: [embed-youtube]
  data:
    - from: https://api.github.com/repos/comp-markdown/compmd/releases?per_page=8
      as: releases
      cache: 1h
    - from: https://api.open-meteo.com/v1/forecast?latitude=52.52&longitude=13.41&current=temperature_2m,wind_speed_10m&hourly=temperature_2m&forecast_days=1
      as: weather
      cache: 15m
title: CompMD with data from the web, in a review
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

A test document for the review page's rendered view, in today's pane and on the canvas. Its parts take their data from
the document, from the project's files and from the web as the page renders it, so a part still coming changes the
document's height while it is read.

## Pictures

The project's logo, from its own files:

![The atm logo](../../branding/atm-logo.png)

CompMD's organization picture, from the web:

![CompMD's picture on GitHub](https://github.com/comp-markdown.png)

## The weather in Berlin now, from a web service

::: if {when=(has(md.data.weather.current))}
It is :value[a few degrees]{of=(md.number(md.data.weather.current.temperature_2m, 1) + " °C")}, with the wind at :value[a breeze]{of=(md.number(md.data.weather.current.wind_speed_10m, 0) + " km/h")}.
:: #else
The weather service didn't answer.
::: /if

:: chart[Today's temperature in Berlin, hour by hour, from Open-Meteo] {type=line rows=(lists.range(size(md.data.weather.hourly.time)).map(i, {"hour": md.data.weather.hourly.time[i].substring(11, 16), "temperature": md.data.weather.hourly.temperature_2m[i]})) x=hour y=temperature ylabel="°C"}

## CompMD's latest releases, from GitHub

::: data-table {rows=(md.data.releases.map(r, {"release": r.tag_name, "name": r.name, "published": r.published_at.substring(0, 10)})) columns=["release", "name", "published"]}
The latest releases of CompMD, read from GitHub's API as the page renders.
::: /data-table

## A chart from the document's own data

:: chart[CI runs during the 0.49.0 release, by day and result: 26 runs, 13 failed, 10 canceled, 3 passed] {type=bar rows=(md.doc.runs) x=day y=runs series=result ylabel="CI runs"}

## A YouTube embed

:: embed-youtube[[YouTube's player demo video](https://youtu.be/M7lc1UVf-VE)]{url="https://youtu.be/M7lc1UVf-VE"}

## Text after everything else

The paragraphs below are here to be read while the parts above come in: the place read should stay where it is.

Paragraph 1 of the text after everything else, long enough to read as one.

Paragraph 2 of the text after everything else, long enough to read as one.

Paragraph 3 of the text after everything else, long enough to read as one.

Paragraph 4 of the text after everything else, long enough to read as one.

Paragraph 5 of the text after everything else, long enough to read as one.
