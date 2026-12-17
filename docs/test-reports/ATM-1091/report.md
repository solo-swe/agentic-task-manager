# Test report: ATM-1091, Settings ▸ Sidebar, what the sidebar's tabs show

Tested on 2026-12-16, in Chromium and in WebKit (Playwright's, close to the WebKitGTK the app runs in on Linux). Both
ran this branch's build, with the e2e fixture playing the atm app (its commands, its tab-focused layout and sidebar).
There are two projects, Standard Project and a second one, and four open tabs: two of Standard Project's, one of the
second's, and Settings.

## Results

| Check | Result |
|---|---|
| Settings lists **Sidebar** after Header and tabs, at `/settings/sidebar`. atm serves that page (atm-api's page test), and the search finds it by *stripe*, *grouped* or *sidebar* | ✅ |
| **Defaults** as before: the color stripe on, both names, each tab titled with its project | ✅ |
| **Grouped by project:** in Pinned and in Open, each project's tabs come under a subtle header (its logo and name), the groups in the order of their first tab. Each tab is titled without its project, and Settings sits under *Other* with its whole title | ✅ |
| A screen reader hears the project with each grouped tab (`Inbox, ALP · Alpha`). The headers are hidden from it | ✅ (component test) |
| **Drag, grouped:** a tab dropped inside another project's group goes nowhere. One dropped within its own group moves there, and one dragged into Pinned is pinned under its own header | ✅ (e2e, 5× in each engine; component test) |
| **Project names:** key, name or both. The Projects rows, the headers and the sample follow each choice. A tab gives the key for both, and the name, cut to 16 characters, for name | ✅ |
| **Color stripe off:** no tab, and no row in the sample, carries its project's color | ✅ |
| **Hidden sidebar:** the rail keeps each header's line, its logo alone, so no tab moves when the sidebar shows | ✅ |
| The sidebar follows each choice at once, and they are kept (localStorage); a value it doesn't know reads as the default | ✅ |
| The functional e2e suite (755), unit (2079, coverage floor held), integration (809) and repository checks (956), svelte-check, ESLint | ✅ |

## Screenshots

The defaults, with the sample beside the choices:

![Defaults, dark](01-chromium-dark-defaults.png)
![Defaults, light, WebKit](01-webkit-light-defaults.png)

Grouped by project, both in the sidebar on the left and in the sample:

![Grouped, dark](02-chromium-dark-grouped.png)
![Grouped, light, WebKit](02-webkit-light-grouped.png)

Names only, color stripe off:

![Names, no stripe, dark](03-chromium-dark-names-no-stripe.png)
![Names, no stripe, light, WebKit](03-webkit-light-names-no-stripe.png)

Hidden, grouped: the rail keeps each header's line:

![Rail, dark](04-chromium-dark-rail-grouped.png)
![Rail, light, WebKit](04-webkit-light-rail-grouped.png)

The other engine and mode of each are beside them in this folder.

## Changed after the first look

- The headers first carried their project's color stripe too, which repeated the stripe on their tabs. They are now
  only the logo and the name, as subtle as a machine's header.
- The Tabs choices wrapped ("Project in each title" on two lines). Each now stays on one line.

## Not tested here

- **The app's own window on Linux:** this machine has no display and no tool to drive one. The page above is the one
  the app shows, run in its layout by the fixture; WebKit covers the engine family.
- **macOS and Windows:** nothing in this change is platform-specific (no app command, only the page and its
  preferences).
