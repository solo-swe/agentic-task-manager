---
md:
  version: 1
  import:
    - from: "@comp-markdown/chart@1"
      names: [chart]
  data:
    - from: https://raw.githubusercontent.com/plotly/datasets/master/2014_apple_stock.csv
      as: apple
      schema: {AAPL_x: string, AAPL_y: number}
title: Remote data in a document
---

# {{md.doc.title}}

A test of a document's data from the web (ATM-1101): a CSV fetched from `raw.githubusercontent.com` (atm lets
documents read any origin, so nothing is asked), then drawn as a chart.

The CSV has :value[no]{of=(string(size(md.data.apple)))} rows.

:: chart[Apple's share price in 2014, from a CSV on the web] {type=line rows=(md.data.apple) x=AAPL_x y=AAPL_y ylabel="USD"}
