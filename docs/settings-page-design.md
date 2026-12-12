# Settings as a page: design

**Status: proposal (ATM-964), a mock to review before any code.**

Settings today is in three places: the ⋯ popup on the web, a sheet in the app, and the Customization dialog that
opens from either. This design puts them in **one Settings page**, opened as a tab, with a small menu left for the one
thing people change often: dark, light or system.

## 1. In short

- **The small menu** (the ⋯ in the title bar, as today): the mode switch, then *Settings…*. Nothing else.
- **The Settings page**: one page with every setting, sections down a list on its left, each section a column of
  labeled rows on its right, a search at the top. A section that needs room (Customization) has tabs inside it.
- **Where it opens:** in the app, a tab in Open, the same one each time (*Settings…* or ⌘, shows it if it is open);
  on the web, the page at `/settings`, Back returning where you were.
- **Changes apply at once**, as they do today: no Save button. *Show everything* and *Back to the defaults* still ask
  first.
- **Gone:** the ⋯ popup's controls, the settings sheet and the Customization dialog.

## 2. The small menu

```wireframe {alt="The ⋯ menu, open under the title bar: the Dark, Light and System switch, then Settings…"}
window "atm, the ⋯ menu" device=desktop:
  header:
    row justify=between:
      text "ATM · Kanban" bold
      button "⋯" id=more
  row justify=end:
    col 260:
      panel id=menu:
        text "Mode" muted
        row:
          button "☀ Light"
          button "☾ Dark" primary
          button "▭ System"
        separator
        button "Settings…   ⌘," id=open
        text "Updates as tasks change · last loaded 23:14" muted size=small
annotation "Opens the Settings page in a tab of its own (one only), or shows it" target="open" position=left
annotation "As today: the title bar's ⋯, in the app and on the web" target="more" position=bottom
```

- The mode is the only setting here: people switch it by the time of day, the rest is set once.
- On the web, the *last loaded* line stays here too: it says whether what you see is fresh, which belongs next to the
  page, not in Settings.

## 3. The Settings page

A page like a project's: the title bar names it (*Settings*), and it scrolls on its own. On its left, the sections;
on its right, the chosen section. A wide window shows them side by side; a narrow one stacks the list above.

### 3.1 Look

```wireframe {alt="The Settings page on Look: the sections on the left, the mode and the themes as a grid of swatches on the right"}
window "atm, Settings" device=desktop:
  row:
    col 200:
      panel id=sections:
        input placeholder="Search settings" id=search
        list:
          item "Look" chevron
          item "Documents"
          item "Customization"
          item "Features"
          item "Notifications"
          item "General"
    col fill:
      section "Look":
        text "Mode" bold
        row:
          radio "Light" group="mode"
          radio "Dark" group="mode" selected
          radio "System" group="mode"
        separator
        text "Theme" bold
        grid cols=4 rows=2 id=themes:
          cell "● Default" row=1 col=1
          cell "Nord" row=1 col=2
          cell "Solarized" row=1 col=3
          cell "Catppuccin" row=1 col=4
          cell "Tokyo Night" row=2 col=1
          cell "Gruvbox" row=2 col=2
          cell "High contrast" row=2 col=3
          cell "…" row=2 col=4
        text "Themes that draw the board" bold
        grid cols=4 rows=1:
          cell "Sticky notes" row=1 col=1
          cell "Hand-drawn" row=1 col=2
annotation "Each theme a card: its name and its colors, in this mode; a click applies it" target="themes" position=bottom
annotation "Filters the rows of every section by their names, as you type" target="search" position=right
```

- **The themes as cards**, not a list: each shows its colors in the current mode, so you can choose by sight. The
  two that draw the board (sticky notes, hand-drawn) are a group of their own, as the list's separator says today.
- **The mode** is here too, beside the themes it changes.

### 3.2 Documents

```wireframe {alt="Documents: the document style and the text size, with a sample paragraph drawn in both"}
window "atm, Settings: Documents" device=desktop:
  row:
    col 200:
      panel:
        list:
          item "Look"
          item "Documents" chevron
          item "Customization"
          item "Features"
          item "Notifications"
          item "General"
    col fill:
      section "Documents":
        text "How the document viewer and a review's rendered side show a document" muted
        row:
          col fill:
            combo "Style" value="GitHub" options="Theme (the theme's page), GitHub, Docs, Magazine"
            combo "Text size" value="Medium" options="Tiny, Small, Medium, Large, Huge"
          col fill:
            panel id=sample:
              text "The design" bold size=large
              text "A paragraph of a document, in the style and size chosen, so a change shows here at once." 
annotation "A sample in the chosen style and size, updated as they change" target="sample" position=right
```

### 3.3 Customization

Today's Customization dialog, given room: three tabs, each what one part of it chooses.

```wireframe {alt="Customization: tabs for Views, Task cards and Header; the Views tab lists a project's tabs, each checked or not, dragged to order"}
window "atm, Settings: Customization" device=desktop:
  row:
    col 200:
      panel:
        list:
          item "Look"
          item "Documents"
          item "Customization" chevron
          item "Features"
          item "Notifications"
          item "General"
    col fill:
      section "Customization":
        tabs:
          tab "Views" active
          tab "Task cards"
          tab "Header"
        row:
          col fill:
            text "A project" bold
            list id=project-view:
              item "⠿ ☑ Kanban"
              item "⠿ ☑ Task List"
              item "⠿ ☐ Dependencies"
              item "⠿ ☐ Overview"
              item "⠿ ☐ Inbox"
              item "⠿ ☑ Code Reviews"
              item "⠿ ☐ Documents"
              item "⠿ ☐ Timeline"
              item "⠿ ☐ Progress"
              item "⠿ ☐ Agents"
          col fill:
            text "All Projects" bold
            list:
              item "⠿ ☑ Overview"
              item "⠿ ☐ Kanban"
              item "⠿ ☐ Task List"
              item "⠿ ☐ Code Reviews"
              item "⠿ ☐ Timeline"
              item "⠿ ☐ Progress"
              item "⠿ ☐ Agents"
            checkbox "Overview's timeline strip"
        separator
        row justify=end:
          button "Show everything"
          button "Back to the defaults"
annotation "Dragged by ⠿, or ⌥↑ and ⌥↓; one tab always stays" target="project-view" position=bottom
```

```wireframe {alt="Customization's Task cards tab: the four chips, each checked or not, dragged to order, each shown as text or color, beside a sample card"}
window "atm, Settings: Customization, Task cards" device=desktop:
  row:
    col 200:
      panel:
        list:
          item "Look"
          item "Documents"
          item "Customization" chevron
          item "Features"
          item "Notifications"
          item "General"
    col fill:
      section "Customization":
        tabs:
          tab "Views"
          tab "Task cards" active
          tab "Header"
        row:
          col fill:
            text "The chips a card shows" bold
            list id=chips:
              item "⠿ ☑ Priority      [Text | Color]"
              item "⠿ ☑ Kind          [Text | Color]"
              item "⠿ ☐ Labels        [Text | Color]"
              item "⠿ ☐ Components    [Text | Color]"
            text "Where a task stands (its sprint, stage, review, branch) shows when it applies" muted size=small
          col fill:
            text "A card, as it will look" bold
            panel id=card:
              text "ATM-964" muted size=small
              text "Settings as a full tab" bold
              row:
                button "P1"
                button "feature"
        separator
        row justify=end:
          button "Show everything"
          button "Back to the defaults"
annotation "Dragged by ⠿, or ⌥↑ and ⌥↓; a card may show no chip" target="chips" position=bottom
annotation "Updated as you choose: Color shows a swatch, its name in the tooltip" target="card" position=right
```

```wireframe {alt="Customization's Header tab: the Progress and Activity pills as Hidden, Basic or Advanced, each choice with a picture of the header it gives"}
window "atm, Settings: Customization, Header" device=desktop:
  row:
    col 200:
      panel:
        list:
          item "Look"
          item "Documents"
          item "Customization" chevron
          item "Features"
          item "Notifications"
          item "General"
    col fill:
      section "Customization":
        tabs:
          tab "Views"
          tab "Task cards"
          tab "Header" active
        text "The Progress and Activity pills in a page's header" bold
        grid cols=3 rows=1 id=pills:
          cell "○ Hidden: no pills" row=1 col=1
          cell "● Basic: 12/40 done · 3 active, a tooltip on each" row=1 col=2
          cell "○ Advanced: the same, as buttons opening their popups" row=1 col=3
        separator
        row justify=end:
          button "Show everything"
          button "Back to the defaults"
annotation "Each choice a card with a picture of the header it gives; a click applies it" target="pills" position=bottom
```

- **Views**: every tab each view can have, in the default order: a project's ten and All Projects' seven. A new
  user's projects show Kanban only and All Projects its Overview only; the mock shows a user who also turned on Task
  List and Code Reviews.
- **Task cards**: the chips a card shows (priority, kind, labels, components), in their order, each as text or as
  color, beside a sample card that shows the choice (today's *Task cards* part, ATM-905). The mock shows priority
  and kind turned on; a new user's cards show priority only, as text.
- **Header**: how the Progress and Activity pills show, hidden, basic (a new user's) or advanced, each with a
  picture of what it looks like (ATM-906).
- *Show everything* and *Back to the defaults* stay at the section's foot and still ask first; they reset the three
  tabs together, as today.

### 3.4 Features

**What a feature is** (to agree, §4.1): a part of atm you may not use at all, such as code reviews, the inbox or
the timeline. Turned off, it is gone everywhere: its tabs in projects and All Projects, its counts in the sidebar and
the menu's items. Turned on, its tabs come back, at the end of Customization's views, where you can move them.

```wireframe {alt="Features: each feature with a line on what it does and a switch"}
window "atm, Settings: Features" device=desktop:
  row:
    col 200:
      panel:
        list:
          item "Look"
          item "Documents"
          item "Customization"
          item "Features" chevron
          item "Notifications"
          item "General"
    col fill:
      section "Features":
        row justify=between:
          text "Code reviews: review an agent's work, comment and decide"
          toggle "" on
        row justify=between:
          text "Inbox: notes for later, triaged into tasks"
          toggle "" on id=inbox
        row justify=between:
          text "Documents: the project's Markdown files"
          toggle "" on
        row justify=between:
          text "Timeline: sprints and releases over time"
          toggle "" off
        row justify=between:
          text "Progress and analysis: charts and forecasts"
          toggle "" on
        row justify=between:
          text "Agents: what each agent is doing"
          toggle "" off
        row justify=between:
          text "Dependency graph"
          toggle "" off
annotation "Off: its tabs, counts and menu items gone everywhere; a link to it still opens it, as a tab not shown does" target="inbox" position=bottom
```

### 3.5 Notifications and General

```wireframe {alt="Notifications in the app: the count on the icon and the notifications; General: auto-refresh on the web, and About"}
window "atm, Settings: Notifications" device=desktop:
  row:
    col 200:
      panel:
        list:
          item "Look"
          item "Documents"
          item "Customization"
          item "Features"
          item "Notifications" chevron
          item "General"
    col fill:
      section "Notifications":
        text "When a task starts needing you" muted
        toggle "The count on the app's icon" on
        toggle "A notification" on
      section "General":
        row:
          toggle "Auto-refresh (the web)" on id=refresh
          combo "every" value="5 s"
        text "atm 0.49.0 · up to date" muted
        row:
          button "What's new"
          button "About"
          button "Help"
annotation "On the web only: the app updates as tasks change" target="refresh" position=bottom
```

- **Notifications** shows in the app only; on the web the section says the app does them.
- **General** keeps the rest: the web's auto-refresh, the version, and what the ⋯ menu's About, Help and What's
  new lead to.

## 4. To decide

1. **Features:** is the list in §3.4 what you mean by features: the parts of atm a user may not use, each switching
   its tabs off everywhere? If so, Customization's *Views* only orders and hides tabs of the features turned on.
2. **The sections on the left**, as macOS's and VS Code's settings do, or as tabs across the top?
3. **The search** at the top of the list: worth it with about fifteen settings, or later?
4. **On the web**, the same page at `/settings`, or the web keeps the ⋯ popup and only the app gets the page?
