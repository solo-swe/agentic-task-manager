# ATM-1095: CompMD 1.2.0 and its packs 1.0.0

A task whose text uses each of the four packs atm bundles, in the details panel, on the upgraded CompMD: a Mermaid
diagram, a wireframe, a card and columns. Taken in Playwright against the built dashboard, in Chromium and in WebKit
(the app's engine on macOS), in the dark and the light theme.

| | Chromium | WebKit |
|---|---|---|
| Dark | ![dark, Chromium](01-packs-dark-chromium.png) | ![dark, WebKit](01-packs-dark-webkit.png) |
| Light | ![light, Chromium](02-packs-light-chromium.png) | ![light, WebKit](02-packs-light-webkit.png) |

What to see:
- The diagram and the wireframe draw, each in its own strict frame, and follow the theme.
- The card and the columns lay out in the page, side by side at the panel's width.

The embeds (YouTube, Spotify and the other player and post packs) aren't bundled, and task text can't import a pack,
so they aren't shown here. With `"embeds": "confirm"` they stay as they were: strict, asking the reader before a
player opens. ATM-1017 tests them in a document.
