## crates/atm-common/src/customization.rs:60-63 · round 1 · t1
> /// `stored` against the tabs `known`: each it has that is known, once, in its order, then those it lacks, hidden, in
> /// `known`'s. None when it shows none of them (a view always shows one).
> fn resolved(stored: &[ViewTab], known: &[&str]) -> Option<Vec<ViewTab>> {
>     let mut view: Vec<ViewTab> = Vec::new();

- [x] **Hakan Serce** · 2026-12-11T10:43:37Z · c1
  stop using these names, give them names telling what they really are, stick with the guide
  - **claude:04883633** · 2026-12-11T10:49:20Z · c6
    Agreed. The helpers are now methods of a Page type (the project page or All Projects) that knows its tabs: default_view, view_from(entries) and check. No participles left. The same rule across the task: changed is next_text, expected is base (the revision a change was made from), Revision::given is from_client. In the dashboard KeptCustomization is CustomizationSnapshot, and toggled, moved, movedBefore, withTabAdded are toggle, move, moveBefore, addTab. In the next round.

## crates/atm-common/src/customization.rs:115-117 · round 1 · t2
>     /// The projects that have a view of their own: none uses the default project view.
>     #[serde(default)]
>     pub project_views: ProjectViews,

- [x] **Hakan Serce** · 2026-12-11T10:45:28Z · c2
  We don't need project specific customization, maybe later.
  - **claude:04883633** · 2026-12-11T10:49:17Z · c4
    Removed: no project_views anywhere (atm-common, the route, the app command, the dashboard, the dialog). One Project view every project shows, and the All Projects view. A record an earlier build wrote with project_views keeps that field untouched (as any field this atm doesn’t know), so a later version can pick it up. ATM-915 gets a note. In the next round.

## crates/atm-common/src/customization.rs:103 · round 1 · t3
> pub type ProjectViews = BTreeMap<WorkspaceId, BTreeMap<ProjectId, Vec<ViewTab>>>;

- [x] **Hakan Serce** · 2026-12-11T10:46:09Z · c3
  again no project specific, just All Projects and Project (that applies to each project)
  - **claude:04883633** · 2026-12-11T10:49:17Z · c5
    Yes: just All Projects and Project, the latter for every project. ProjectViews is gone, with the rest of c2.
