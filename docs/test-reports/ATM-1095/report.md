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

## Packs from npm (CR-430)

A document that imports two packs atm doesn't bundle, [registry-pack.md](registry-pack.md): `@comp-markdown/timeline`
(a definition, no code) and `@comp-markdown/graphviz` (code in a strict frame, 1.5 MB with its WebAssembly). Opened on
`atm _serve` (this checkout's atm, the dashboard above embedded), so the viewer fetched each pack's metadata and
tarball from registry.npmjs.org through atm's registry proxy: every request answered 200, in both engines.

| Chromium | WebKit |
|---|---|
| ![npm packs, Chromium](03-npm-packs-dark-chromium.png) | ![npm packs, WebKit](03-npm-packs-dark-webkit.png) |

Nothing was made stricter: `imports` is still `any`, the registries still npm's, the proxy and its cap as before.
Through `pnpm run dev` the same document shows the fallback text: the proxy names its tarballs at the atm server
behind Vite (its own port), which the dev page's `connect-src` doesn't reach. That is the dev server's setup, not
atm's; `atm serve` and the app are unaffected.

## Embeds

The player and post embeds (YouTube, Spotify and the others) open as the page draws, CompMD 1.2.0's default, kept
(CR-430): the policy gives those packs trust of their own. atm's `frame-src` still keeps a provider's page out, so
an embed shows its fallback; ATM-1017 tests embeds with the user.
