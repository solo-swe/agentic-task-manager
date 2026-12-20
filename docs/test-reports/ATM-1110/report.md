# ATM-1110: Settings ▸ Sidebar: minimal or card tabs

Tested on Linux against the build (`pnpm run build:page`), in the app as the e2e fixture plays it. The fixture's
Standard Project and a second project, with:

- two tasks' own pages (T-001, done; T-005, in progress);
- two code reviews (CR-2, changes asked, with a long title; CR-3, approved);
- a document (`docs/sidebar.md`, titled *Sidebar design*);

each shown once, so the page has what it shows. Then Settings ▸ Sidebar, Tab size switched, in each tab layout,
light and dark.

## Steps and results

1. **Minimal** (the default), project in each title: the tabs as before, one line each.

   ![Light, titled, minimal](light-titled-minimal.png)

2. **Card**: each of the five tabs that show something with a title of its own gets a second line.
   - the tasks: their names, with their status under the page's icon (done green, in progress the accent);
   - the reviews: their titles, with their status (changes asked red, approved green);
   - the document: its title, with no status.

   CR-2's long title is cut at two lines. The project's Tasks, the second project's Tasks and Settings stay one line.

   ![Light, titled, card](light-titled-card.png)

3. Grouped by project: the same cards, under each project's header, their id line without the project.

   ![Light, grouped, minimal](light-grouped-minimal.png) ![Light, grouped, card](light-grouped-card.png)

4. Dark, the same four. The status colors are the theme's.

   ![Dark, titled, minimal](dark-titled-minimal.png) ![Dark, titled, card](dark-titled-card.png)
   ![Dark, grouped, minimal](dark-grouped-minimal.png) ![Dark, grouped, card](dark-grouped-card.png)

5. The settings page: the Tab size choice under Tabs. The preview's Open tabs follow it: a review's, a task's and a
   document's tab as cards, the Overview one line.

   ![Light, the settings page](light-settings.png) ![Dark, the settings page](dark-settings.png)

## Where a card's title and status come from

From what the page already has; nothing is asked for a card.

- **A task:** the project shown, or one of the last few kept (T-525).
- **A review:** what the Code Reviews tab and the Overview's Reviews have listed or shown, kept with the statuses a
  task's review link already used (`reviews/known.svelte.ts`, now with titles).
- **A document:** the titles the Documents page's listing gives, and those of the documents the viewer opens
  (`known-documents.svelte.ts`).

A tab whose item isn't known yet stays one line, and becomes a card once it is. Only that tab grows.

## What was not run

- The app on macOS and Windows: the layout is plain CSS (a grid, `line-clamp`). The e2e spec runs in WebKit too, the
  app's engine on macOS.

## Checks

- **Unit:**
  - `tab-cards.test.ts`: the title and status per page kind, none for a page with no title of its own, none for an
    item not loaded;
  - `known-documents.test.ts` and `known-reviews.test.ts`;
  - `state.test.ts`: `cardTask` from the project shown and a kept one, and the setting kept;
  - `sidebar-look.test.ts` and `project-documents.test.ts`.
- **Components:**
  - `Sidebar.component.test.ts`: minimal; cards, with their titles, statuses, colors and descriptions for a screen
    reader; a tab becoming a card once its review is learned; grouped; the rail unchanged;
  - `SidebarSection.component.test.ts`: the choice, kept, and the preview.
- **e2e:** `card-tabs.spec.ts`, in Chromium and WebKit (`@webkit`). It switches to cards and back, checking each
  tab's title and status, that a card is 1.8 to 2.8 minimal tabs tall, the long title cut, and the rail.
