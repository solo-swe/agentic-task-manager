# Keyboard shortcuts, with hints when ⌘ or Ctrl is held

ATM-1263, from ATM-IN-72. How the app and the dashboard take the keys people already know from browsers, editors and
chat apps: the sidebar, closing a tab, jumping to a tab by its number, a project's own tabs by theirs, and the numbers
shown where they apply while ⌘ (Ctrl elsewhere) is held. ⌘ below is Ctrl on Windows and Linux, ⌥ is Alt, and ⌃ is
Ctrl on a Mac.

## 1. What there is

The app's menus (`app/src-tauri/src/menu.rs`) carry most shortcuts; the page runs a menu item's shortcut itself when
the webview takes the key first (`dashboard/src/lib/menu-keys.ts`). Others are the page's own.

| Keys | Does | Where | Since |
|---|---|---|---|
| ⌘1 to ⌘9 | The first nine Projects rows of the workspace shown | app | ATM-961 |
| ⌘W | Close the tab shown; nothing on a project's row | app | |
| ⇧⌘T | Reopen the tab closed last | app | ATM-889 |
| ⌃Tab, ⌃⇧Tab | Next and previous tab | app | |
| ⌘[ and ⌘] (Alt+← and Alt+→ elsewhere) | Back and forward in the tab's history | app | |
| ⌥⌘1 to ⌥⌘6 | Graph, Kanban, List, Agents, Progress, Project | app | |
| ⌃⌘S (Ctrl+B elsewhere) | Show or hide the sidebar | app | |
| ⌥⌘F | Show or hide the filters | app | |
| ⇧⌘O | Projects overview | app | |
| ⌘F | Find; on a review's Diffs, the diffs' own find | both | ATM-1024 |
| ⌘, | Settings | app | |
| ⌘N, ⌘R, ⌥⌘C | New window, reload, copy the page's link | app | |
| ⇧⌘/ (F1 elsewhere) | Help | app | |
| n p, c ⇧C, ] [, v, ? | A review's changes, threads, files, viewed, its key list | both | ATM-1142 |
| ⌘B, ⌥⌘B | A review's files and threads sidebars | both | ATM-1139 |
| q | Add to the inbox | both | |
| Backspace | One level up, under the zoom shell (docs/zoom-shell-design.md); not while typing, nor at the top | app | ATM-1397 |
| ⌃0 to ⌃9 (Alt+Shift+0 to 9 elsewhere) | The project switcher's entries, under the zoom shell: 0 All projects, then the workspace's projects in order, the view kept; not while typing | app | ATM-1414 |

In a browser, ⌘1 to ⌘9, ⌘W, ⇧⌘T, ⌃Tab and ⌘N are the browser's own and never reach the page; the page has no
sidebar, its chevron menu lists the projects, and the browser's tabs are its tabs.

## 2. What others do

- **Browsers** (Chrome, Firefox, Safari, Edge): ⌘1 to ⌘8 go to that tab, ⌘9 to the last one whatever their number;
  ⌘W closes the tab, ⇧⌘T reopens the last closed, ⌃Tab steps.
- **Editors:** VS Code shows and hides its sidebar with ⌘B, and ⌘1 to ⌘3 focus its editor groups.
- **macOS's own apps** (Finder, Mail, Notes): ⌃⌘S shows and hides the sidebar, as atm's View ▸ Show Sidebar does.
- **Chat apps:** Slack's ⌘1 to ⌘9 go to a workspace, the sidebar's list in its order.
- **Hints:** Office shows each command's key where the command is while Alt is held (its key tips); a tab strip or a
  sidebar that numbers its entries only while the modifier is held keeps them out of sight the rest of the time.
- **Taken by the system:** on a Mac ⇧⌘3, ⇧⌘4 and ⇧⌘5 take screenshots (⇧⌘6 too, on a Touch Bar Mac), before any app
  sees them. On Windows and Linux, Ctrl+Alt is AltGr on many European layouts (Ctrl+Alt+2 types @ on a German one):
  the key still comes with its place (`Digit2`), so a shortcut read by its place works, but only outside a field.

## 3. The design

### 3.1 ⌘ and a number: the sidebar's entries, in its order

⌘1 to ⌘8 select the sidebar's entries in the order they are shown: the Projects rows, All Projects when there is
one, then Pinned, then Open. ⌘9 selects the last entry, as a browser's ⌘9 does. The rows come first, so their numbers
stay what ATM-961 made them; past them the pinned and open tabs take the numbers left. A number with no entry does
nothing. Projects from another machine count as rows, in their place.

### 3.2 A project's tabs: ⌥⌘ and a number, in its tab bar's order

⌥⌘1 to ⌥⌘9 select the project's tabs in the order of its tab bar (Settings ▸ Header and tabs), not the six views the
menu names today: a tab the person turned off has no number, and one they added has its place's. The menu's View
items keep their names and take their tab's number, or none.

The request asked for ⇧⌘ and a number. On a Mac ⇧⌘3 to ⇧⌘5 are the system's screenshots, which no app gets, so the
third to fifth tabs would never be reached, so on a Mac it is ⌥⌘, what the View menu uses today. On Windows and Linux
nothing takes Ctrl+Shift and a number, so there it is Ctrl+Shift, as asked (§3.7).

### 3.3 The sidebar: ⌃⌘S, as it is

⌃⌘S (Ctrl+B elsewhere) stays. ⌘B is VS Code's, but on a review's page it opens and closes the files sidebar, and a
page key and the app's would then do two things at once. Help lists the key with the others (§3.6).

### 3.4 Close the tab: ⌘W, as it is

⌘W closes the tab shown. On a project's row it does nothing today; the row's number blinks once instead, so the key
is seen to have been heard and the row to stay.

### 3.5 Hints while ⌘ is held

Holding ⌘ alone for 400 ms shows each entry's number where it is: in the sidebar, at the right of each of the first
eight entries and on the last, where the needs-you count is (the count makes room for it, ATM-IN-75, and comes back on
release); on the collapsed rail, over each icon. Holding ⌥ with it shows the numbers of the project's tabs in its tab
bar instead. The numbers go when the keys are released, another key is pressed, or the window loses the focus.

The 400 ms keep them from flashing on every ⌘C or ⌘F. A screen reader is told each number through the entry's
accessible name (Kanban, ⌥⌘2), not through the hint, which is hidden from it. Reduced motion shows and hides them
without a fade.

In a browser only ⌥⌘ shows anything: the tab bar's numbers. ⌘ held there does nothing, as the browser owns ⌘1 to ⌘9.

### 3.6 One list of the keys

`?`, anywhere a field doesn't have the focus, opens the list of keys for this page: the app's, then the page's own (the
review page's list, §1, becomes its second part). Help's **The sidebar and tabs in the app** gets a **Keys** section
with the same table, written from the same source (`pageKeys` and the menu's definition), so it can't drift.

### 3.7 Windows and Linux

The same targets and hints, with the keys people there know from Chrome, Firefox, Edge and VS Code:

| Does | Mac | Windows and Linux |
|---|---|---|
| A sidebar entry by its number; the last | ⌘1 to ⌘8; ⌘9 | Ctrl+1 to Ctrl+8; Ctrl+9 |
| A project's tab by its number | ⌥⌘1 to ⌥⌘9 | Ctrl+Shift+1 to Ctrl+Shift+9 |
| Close the tab | ⌘W | Ctrl+W, and Ctrl+F4 |
| Next and previous tab | ⌃Tab, ⌃⇧Tab | Ctrl+Tab, Ctrl+Shift+Tab, and Ctrl+PageDown, Ctrl+PageUp |
| Back and forward | ⌘[, ⌘] | Alt+←, Alt+→ |
| Show or hide the sidebar | ⌃⌘S | Ctrl+B |
| The sidebar's numbers | ⌘ held | Ctrl held |
| The tab bar's numbers | ⌥⌘ held | Ctrl+Shift held |

Why these differ from the Mac's:

- **Ctrl+Shift, not Ctrl+Alt, for a project's tabs.** On Windows, and on Linux with many European layouts, Ctrl+Alt
  is AltGr: Ctrl+Alt+2 types @ on a German layout, Ctrl+Alt+7 types { . In a field the shortcut would eat the
  character, and outside one the person may have meant the character. Ctrl+Shift with a number types nothing and no
  browser or desktop takes it by default. A person who gave Windows' input languages Ctrl+Shift and a number (Settings
  ▸ Time and language ▸ Typing ▸ Advanced keyboard settings ▸ Input language hot keys) loses that number to the system,
  as with any app.
- **Ctrl+F4 and Ctrl+PageDown** are how Windows apps and the browsers there close and step through tabs; atm takes
  them beside Ctrl+W and Ctrl+Tab.
- **Ctrl+B** is the sidebar's key there today. On a review's page the page's own Ctrl+B (the files sidebar) comes
  first, as on a Mac with ⌘B, so the app's sidebar is toggled from the menu or the title bar there.
- **Holding Ctrl** happens on every Ctrl+C and Ctrl-click, which the 400 ms leave alone. GNOME's *Locate pointer*
  (Accessibility, off by default) also answers a Ctrl pressed alone: both show, neither takes the key. The hints never
  use Alt held alone, which shows a Windows window's menu mnemonics and moves the focus to its menu bar.
- **In a browser** Ctrl+1 to Ctrl+9, Ctrl+W, Ctrl+F4, Ctrl+Tab and Ctrl+PageDown are the browser's. The page has
  Ctrl+Shift and a number for the project's tabs, and its hint.

### 3.8 Changing a key

**Settings ▸ Keys** lists every action that has a key: the app's (the menus' items, the sidebar's numbers, the tab
bar's) and the pages' own (a review's n, p, c, …, the inbox's q), grouped as the menus are, each with its key for this
machine. Clicking a key and pressing another sets it; **×** takes the key away; **Reset** gives back the default, one
action or all.

- **Kept** in the user's customization (`api/v1/customization`, the app's customization commands), so every window,
  the app and a browser alike, has the same keys, and a change is checked against the revision it was made from as any
  customization change is. Only the keys changed are kept; the rest follow atm's defaults, so a new default reaches a
  user who never changed that key.
- **One key per platform family:** a change made on a Mac is kept for Macs, one made on Windows or Linux for those, as
  ⌘ and Ctrl aren't the same key (§3.7).
- **The menus** are built from the keys in force, so a changed key shows beside its item and runs it, whoever takes
  the key first, the menu or the page.
- **Refused as it is pressed,** with why: a key another action has (offered: move it here, the other left without
  one); one the system takes before any app (⇧⌘3 to ⇧⌘5, ⌘Q, ⌘Tab, ⌃⌘Q on a Mac; Ctrl+Alt+Del, Alt+F4, Alt+Tab, Win+…
  elsewhere); Esc, Enter, Tab and the arrows alone, which the page needs; a letter or digit with Alt alone on Windows and
  Linux (the menu's mnemonics) or with Ctrl+Alt (AltGr, §3.7).
- **The numbers** are changed as a pair of modifiers, not nine keys: ⌘ (Ctrl) for the sidebar's, ⌥⌘ (Ctrl+Shift) for
  the tab bar's, and the hints follow what is set.
- **In a browser** a key the browser takes (§1) is offered but marked *in the app only*.

## 4. What changes, in one table

Mac keys first, Windows and Linux after the slash.

| Keys | Today | Proposed |
|---|---|---|
| ⌘1 to ⌘9 / Ctrl+1 to Ctrl+9 | Projects rows only | Every sidebar entry in order; 9 the last |
| ⌥⌘1 to ⌥⌘9 / Ctrl+Shift+1 to Ctrl+Shift+9 | Six fixed views (Ctrl+Alt elsewhere) | The project's tabs, in its tab bar's order |
| ⌘ held / Ctrl held | Nothing | The sidebar's numbers after 400 ms |
| ⌥⌘ held / Ctrl+Shift held | Nothing | The tab bar's numbers after 400 ms |
| ⌘W on a row / Ctrl+W, Ctrl+F4 on a row | Nothing | The row's number blinks |
| — / Ctrl+F4, Ctrl+PageDown, Ctrl+PageUp | Nothing | Close, next and previous tab |
| ? | A review's keys | This page's keys, the app's first |

## 5. Implementation tasks proposed

1. **Every sidebar entry by its number** (§3.1): `rowNumberOf` and `selectRow` over the shown entries, ⌘9 the last;
   unit tests for each section's numbering and an empty or short sidebar.
2. **A project's tabs by their number** (§3.2, §3.7): the View menu's items and their keys from the tab bar's order,
   up to nine, ⌥⌘ on a Mac and Ctrl+Shift elsewhere; Ctrl+F4 and Ctrl+PageDown and PageUp on Windows and Linux; the
   menu tests per platform; an e2e spec switching tabs by key.
3. **The hints** (§3.5): the held-key timer and what cancels it, the numbers in the sidebar, the rail and the tab bar,
   the needs-you counts making room; component tests, a screenshot of each, WebKit included.
4. **One list of the keys** (§3.6): `?` on every page, the review page's list as its second part, Help's Keys section
   generated from the same source, with its check.
5. **⌘W on a row** (§3.4): the blink, with reduced motion.
6. **Keys the user changes** (§3.8): the keys in the customization, per platform family, with its type and its
   lenient reading; the menus built from the keys in force; Settings ▸ Keys with its refusals; the page's keys and
   the hints reading the same; unit tests of each refusal, a component test of the settings, an e2e spec changing a
   key and using it.

Task 6 comes after 1 to 4, whose keys it lists; the others don't depend on one another.
