## docs/ui-simplification-design.md:21 · round 1 · t1
> - **Customization,** a new Settings section, kept **per person** (the same in every project, in the app and in every

- [x] **Ebru Serce** · 2026-12-06T21:19:52Z · c1
  what do you mean per person?
  - **claude:04f0ee31** · 2026-12-06T21:20:03Z · c2
    Each person who uses atm has their own Customization, kept with their own atm: on their machine, in their atm state folder, beside their workspaces. It is the same in every project they open, in the app and in any browser on that machine. It is not stored in a project (`tasks.json`): two people on the same project, like us on this sprint, each keep their own tabs, chips and pills, and changing yours never changes Hakan’s. Today’s other settings are kept per browser instead, so the app and each browser differ; §6 explains why I chose per person, and §10.1 asks whether that is worth a new API route. It is per machine, not synced across your machines. I can reword line 21 to say all this, if you’d like.
    - **Ebru Serce** · 2026-12-06T21:21:31Z · c3
      yeah saying “per person” makes it confusing. you can just say it like everyone can customize their own tabs or something like that. per person makes it sound like there is some concept of people within atm
      - **claude:04f0ee31** · 2026-12-06T21:21:55Z · c4
        Reworded. Line 21 now says that everyone customizes their own atm, the same in every project, app and browser, without changing anything for anyone else on the project. I also took "per person" and "the person" out of the rest of the design (§2, §3, §4, §6, §7 and §10), using "you" and "your" instead.

## docs/ui-simplification-design.md:24-25 · round 2 · t2
> - **A minimal start.** A new user sees a project's Kanban, All Projects' Overview without its timeline strip, the
>   priority chip and basic pills. Everything else is a setting away.

- [ ] **Ebru Serce** · 2026-12-06T21:22:07Z · c5
  what is prioritiy chip and basic pills?
  - **claude:04f0ee31** · 2026-12-06T21:22:38Z · c6
    A **chip** is one of the small badges on a task card: the priority (`P1`), the kind (`feature`), labels and components. The default card shows only the priority one. The **pills** are the two small buttons at the right of the header: **Progress** (a ring with the share of tasks done, like `75%`) and **Activity** (a sparkline of tasks done over time). Clicked, each opens its details. **Basic** keeps what they show but as plain information: no button, no popup, just the tooltip. I wrote this into the summary (§1) and §5.3. I also fixed §5.3 and the wireframes, which wrongly showed the pills as `12/16 done` and `3 active`.

## docs/ui-simplification-design.md:27 · round 3 · t3
>   the Progress and Activity pills in the header (the ring with `75%`, and the sparkline of tasks done) as plain

- [ ] **Ebru Serce** · 2026-12-06T21:25:01Z · c7
  we should discuss this furtherr, whether it is a good idea to show only this specific badge or if even that is unnecessary or another badge would make more sense. we should actually think about what a user wants to see
  - **claude:04f0ee31** · 2026-12-06T21:25:20Z · c8
    Agreed: I took priority-only from IN-36 without asking what a user is looking for. I added it to §10 as question 7, starting from what a person looks at a board for. Mostly that is to see what needs them and what is moving. The state chips (*with you*, the review state, *Next up*) and the waiting line already show that, whatever the setting. Priority matters less to someone watching agents, since the loop already picks by it. Kind is rarely useful at a glance, and labels help only in larger projects. My leaning is **no descriptive chip by default**: just the key, the name and the state, with the rest one setting away. But this is one for you and Hakan to decide; §5.2 now marks the default as still open.

## docs/ui-simplification-design.md:28 · round 4 · t4
>   information rather than buttons that open their details (basic, §5.3). Everything else is a setting away.

- [ ] **Ebru Serce** · 2026-12-06T21:26:01Z · c9
  not sure how i feel about the buttons just not working at all until you add them in settings, not sure if im misunderstanding this rn but it sounds like some buttons won’t work until you sort of activate them in settings? thats quite unintuitive imo
  - **claude:04f0ee31** · 2026-12-06T21:26:25Z · c10
    Two answers here. **Tabs and the rest:** nothing is shown but disabled. A tab you haven't enabled isn't in the tab bar at all, and a link to it (from a review, an agent or *needs you*) still opens it (§2.3). So everything you can see works; Customization only decides what you see. I added that to §1, since "a setting away" read as if things wait to be switched on. **The pills are the real exception, and you've found a weak spot.** "Basic" is exactly a thing that shows but does nothing when clicked. I now say in §5.3 that basic is drawn as plain text rather than a button, so it doesn't look clickable. I also reopened its default in §10.3: basic, advanced (today's buttons, which always work) or hidden, and whether basic should exist at all. My leaning now is to drop basic: the pills are either shown and clickable, or hidden.

## docs/ui-simplification-design.md:64-65 · round 5 · t5
> - **A project opens on its first enabled tab,** not always on its Overview (today's `DEFAULT_VIEW`): Kanban for a
>   new user.

- [ ] **Ebru Serce** · 2026-12-06T21:30:06Z · c11
  makes most sense to open on kanban board i think at least when initially starting out
  - **claude:04f0ee31** · 2026-12-06T21:30:23Z · c12
    Agreed, and the design does that: a project opens on its first enabled tab, and Kanban is first in the default order. So a new user lands on the board. Someone upgrading, who starts with every tab enabled, also lands on the board now rather than on the Overview as today. That holds until you drag another tab ahead of Kanban in Customization. I made that explicit in §2.1, citing your comment.

## docs/ui-simplification-design.md:68 · round 6 · t6
> - A **review's** own page keeps its Overview · Diffs · Comments: they are the parts of one page, not tabs of the

- [ ] **Ebru Serce** · 2026-12-06T21:31:51Z · c13
  currently i find the CR page pretty clunky. we could take inspiration from amazon’s CRUX to fix this. its not intuitive for me what the buttons do and i feel like most people wouldnt need all that. worth discussing more
  - **claude:04f0ee31** · 2026-12-06T21:32:07Z · c14
    Worth doing, I think, but as its own design rather than inside this one. This design only moves where a review opens, and leaves the review page as it is; I now say so in §2.1. A review page redesign would ask what most people need when they review: probably the diff, comments, and approve or request changes. It would look at which of today's buttons could go or move behind a menu, what each one says it does, and how other tools (CRUX, GitHub) lay it out. I can't add inbox items for you (atm only lets a person add to their own project's inbox), so add one if you'd like it triaged; or I can create a design task for it in the backlog, if you tell me to.

## docs/ui-simplification-design.md:74 · round 7 · t7
> ```wireframe {alt="A project with only Kanban enabled: the header and the board, no tab bar"}

- [ ] **Ebru Serce** · 2026-12-06T21:32:38Z · c15
  when you say this do you mean theres no tabs at the top when you’re on a page?
  - **claude:04f0ee31** · 2026-12-06T21:32:53Z · c16
    Yes, but only when a project has a single tab enabled. The tab bar is the row of a project's tabs under its header (*Kanban · Task List · Code Reviews*). With two or more enabled it shows as usual. With just one, such as the default Kanban only, there is nothing to switch between, so the row isn't drawn and the board starts right under the header, which still says *ATM · Kanban*. The sidebar with Projects, Pinned and Open is there either way. I added this to the start of §2.2.

## docs/ui-simplification-design.md:118-119 · round 8 · t8
> command line or *N need you*, opens that page even if you haven't enabled its tab: the tab bar shows it at its
> end, marked as visiting (dashed), with *Add to my tabs* beside it, until you leave it. Nothing is enabled behind

- [ ] **Ebru Serce** · 2026-12-06T21:34:11Z · c17
  what does it mean to enable a tab? like just have it open on the side?
  - **claude:04f0ee31** · 2026-12-06T21:34:25Z · c18
    No, it is not about the sidebar. A project's **tabs** are its views (Kanban, Task List, Code Reviews, …) in the row along the top of its page. **Enabling** one means checking it in Settings ▸ Customization, so it appears in that row in every project. One you haven't enabled isn't in the row. Its page still exists and opens from a link, but you don't see it all the time. The sidebar holds the projects and the pages you opened (Pinned, Open), not a project's tabs. I added this definition to the start of §2.1, since the doc used "enabled" without saying what it means.

## docs/ui-simplification-design.md:130 · round 9 · t9
> ```wireframe {alt="The app's sidebar: Projects above Pinned and Open, the workspace switcher at the bottom; a project with three tabs enabled"}

- [ ] **Ebru Serce** · 2026-12-06T21:35:14Z · c19
  confused about purpose of a workspace
  - **claude:04f0ee31** · 2026-12-06T21:35:30Z · c20
    A workspace is a named set of projects, so you see only the ones that belong together: say *Work* with four projects and *Home* with two. Everyone has a `default` workspace, and with a few projects you never need another one. Switching workspace (the icons at the sidebar's bottom) changes which projects the Projects section lists, and gives you that workspace's own pinned and open tabs. A project can be in several workspaces. Workspaces already exist (ADR-003, ATM-792), and this design doesn't change them. I added this short explanation at the start of §3, since the doc assumed you knew it. Whether atm needs workspaces at all, or should show them only once someone has many projects, would be a fair question for the levels design (ATM-888).

## docs/ui-simplification-design.md:130 · round 10 · t10
> ```wireframe {alt="The app's sidebar: Projects above Pinned and Open, the workspace switcher at the bottom; a project with three tabs enabled"}

- [ ] **Ebru Serce** · 2026-12-06T21:35:53Z · c21
  not sure if this is a logical spot to have “All Projects”
  - **claude:04f0ee31** · 2026-12-06T21:36:12Z · c22
    Fair point: All Projects isn't a project, it's every project at once, yet it sits among them as if it were one. Putting it last, reorderable, comes from IN-36 (Hakan), so I didn't change it. Instead I made it open question §10.8 with the alternatives. One is first, above the projects, set apart by a line and fixed, as mail apps put *All Inboxes* above the accounts. The other is out of the list altogether: a row of its own at the top of the sidebar, or the *Projects* heading itself showing them all when clicked. My leaning is first, set apart: it is where people look for an overview. §3.1 now points at the question.

## docs/ui-simplification-design.md:186-187 · round 11 · t11
> - **A row is a tab that can't be closed:** like a pinned, frozen tab today, but permanent. There is no × on it, no
>   *Unpin* or *Unfreeze* in its menu, and no snowflake: it can only be moved.

- [ ] **Ebru Serce** · 2026-12-06T22:11:35Z · c23
  difference between pinned and frozen tab?
  - **claude:04f0ee31** · 2026-12-06T22:35:53Z · c30
    They are two separate things, and a tab can be either or both. **Pinned** is about keeping: a pinned tab sits in the Pinned section and stays when you quit the app, while tabs in Open close. **Frozen** (the snowflake) is about staying put: a link you click in a frozen tab opens in a new tab rather than taking that tab somewhere else, so it keeps showing its page. Say you have a board pinned and frozen: it is always there, and clicking a card or review link opens a new tab beside it while the board stays. A project's row in the Projects section is both, always, with no way to undo either. I added this explanation to §3.1.

## docs/ui-simplification-design.md:252 · round 11 · t12
> ```wireframe {alt="Settings, Customization: the project's tabs and All Projects' tabs as ordered lists with checkboxes; then cards and pills"}

- [ ] **Ebru Serce** · 2026-12-06T22:25:20Z · c24
  “ A Project ’s tabs” and “All projects tabs” is very confusing. what are these? unintuitive naming. maybe just “All projects view” and “[Project name] view” and “Default Project view” . could be nice for people to be able to set their own preferred tabs and settings per project. and also have a separate settings component to set a default project layout. speaking of which could also be another thing to think of, general layout customization but maybe thats unrelated right now.
  - **claude:04f0ee31** · 2026-12-06T22:37:16Z · c31
    Agreed, the names were unclear. Customization now calls them **views**: *Default project view* (the tabs every project shows), *All Projects view*, and one per project (*ATM view*, …). A project's own view starts as *Use the default project view*; unchecked, that project gets its own tabs and order. You can also reach it by right-clicking the project's row ▸ *Customize ATM view…* (§5.1, and the wireframe). For now a project's own view sets only its tabs. Whether it should set chips and pills too is §10.9. Customizing the layout itself I noted as a later idea (§5.1, §11), outside this design.

## docs/ui-simplification-design.md:310 · round 11 · t13
> - **Default:** priority only, as text, as IN-36 asks; still open (§10.7).

- [ ] **Ebru Serce** · 2026-12-06T22:26:55Z · c25
  feel like priority might not be the best one to have here as default? requires more thought/field research, could save as a later task.
  - **claude:04f0ee31** · 2026-12-06T22:37:16Z · c32
    Agreed it needs more thought. Per your c27, the default stays priority only for now. What a card should show by default is listed in §11 as a later task, with some research with users.

## docs/ui-simplification-design.md:408 · round 11 · t14
> 2. **Existing users:** start with Show everything (§7), or with the new minimal defaults like everyone else?

- [ ] **Ebru Serce** · 2026-12-06T22:31:28Z · c26
  coudl keep it as Show everything but upon update we could send a notification/popup on the app the be like “try out the minimal style” and have a quick way to switch back. maybe like a style view with a dummy card to show what it will roughly look like vs the show everything view
  - **claude:04f0ee31** · 2026-12-06T22:37:17Z · c33
    Good idea, now in §7. Existing users keep Show everything, and see a one-time invitation after the update, in a corner and never over the work. It shows the same sample card and header twice, *Everything* beside *Minimal*, with **Try minimal** and **Keep everything**. Trying it switches at once and leaves a *Switch back* in that corner for a while, and in Customization for good. §10.2 is marked decided.

## docs/ui-simplification-design.md:425 · round 11 · t15
>    - **another chip,** such as labels, for projects that use them to group work.

- [ ] **Ebru Serce** · 2026-12-06T22:32:20Z · c27
  can do priority only for now, easy change later
  - **claude:04f0ee31** · 2026-12-06T22:37:17Z · c34
    Done: priority only for now (§5.2), §10.7 marked decided, and the research is a later task in §11.

## docs/ui-simplification-design.md:428 · round 11 · t16
>    - **last in the list** (IN-36), reorderable like a project;

- [ ] **Ebru Serce** · 2026-12-06T22:33:16Z · c28
  i dont like the reorderable option. but maybe outline it or something and make it not reorderable but keep it under the projects area. so its clear that it serves a different purpose
  - **claude:04f0ee31** · 2026-12-06T22:37:17Z · c35
    Done. All Projects stays under the projects but set apart: outlined, and it can't be reordered, so it reads as all of them rather than one more project (§3.1, the wireframe). §10.8 is marked decided.

## docs/ui-simplification-design.md:406-407 · round 11 · t17
> 1. **Where Customization is kept:** in atm's state folder (§6), which is a new API route, or per app and
>    browser in today's preferences (simpler, but the app and the web app would differ).

- [ ] **Ebru Serce** · 2026-12-06T22:35:11Z · c29
  how is it kept today? in web app how do you currently access it?
  - **claude:04f0ee31** · 2026-12-06T22:37:18Z · c36
    Today the settings (light or dark, the theme, auto-refresh, the layout) are kept separately by each browser, and by the app for itself, in its local storage. That is why the app and a browser can differ. **In the web app** you reach them with the ⋯ button at the top right, which opens a small popup. **In the app** they are in Settings (⌘, or the same ⋯). Customization needs more room than that popup, so in the web app the popup gets a *Customize…* entry that opens it as a dialog; I added that to the start of §5. §10.1 is still open: keep Customization the way today's settings are kept (simple, but different in each browser), or keep it with atm so it is the same everywhere (needs a new API route).
    - **Ebru Serce** · 2026-12-06T22:39:48Z · c37
      lets make it a new API route
      - **claude:04f0ee31** · 2026-12-06T22:40:02Z · c38
        Done: §10.1 is marked decided. Customization is kept with atm, in its state folder, through a new API route (`api/v1/customization`, with an `ETag`), and an app command for the app, as §6 describes. So it is the same in the app and in every browser. ATM-903 carries the route, and the update to `docs/security-architecture.md` that a new entry point needs (§11).
