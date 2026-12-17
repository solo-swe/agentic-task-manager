//! The dashboard's pages (T-429; `dashboard/src/lib/address.ts` `PAGE_PATH`): the same page at each, which shows the
//! one its path names. Nothing else is served under them: a project's ID or tab is only text the page reads.

use atm_common::MachineId;

/// The Settings page's sections, each at `settings/<section>` (`address.ts` `SETTINGS_SECTIONS`)
const SETTINGS_SECTIONS: [&str; 7] = [
    "look",
    "documents",
    "tabs",
    "sidebar",
    "features",
    "general",
    "about",
];

/// A page's path without its leading `/` and an optional trailing `/`: the root, `board`, `list` (every project's
/// tasks as a list, ATM-751), `progress`, `agents`, `timeline` (ATM-818), `reviews` (every project's, ATM-575), `new` (the app's new tab,
/// ATM-751), `workspaces` (ATM-844), `settings`, `settings/<section>` and `help` (ATM-964), `projects`, `projects/<id>` (a remote project's ID is `<id>@<machine>`, ATM-1040), `projects/<id>/<tab>` (a tab in lowercase letters: `inbox` and `documents`
/// too) or a review's page, `projects/<id>/reviews/<CR>` (its reference: letters, digits, `-` and `.`, as `CR-8.2`),
/// on its Overview, or `…/<CR>/diffs` or `…/<CR>/comments`, its other sub-tabs (ATM-697), or a task's page,
/// `projects/<id>/tasks/<key>` (its key or ID, the same characters; ATM-805), or a document's page,
/// `projects/<id>/documents/<path>` (its path's segments, never `.` or `..`; ATM-806). The page reads the document
/// through the documents route, which checks the path as it always does: this only says the page is served here.
fn is_form(rest: &str) -> bool {
    if matches!(
        rest,
        "" | "board"
            | "list"
            | "progress"
            | "agents"
            | "timeline"
            | "reviews"
            | "new"
            | "workspaces"
            | "settings"
            | "help"
            | "projects"
    ) {
        return true;
    }
    // A section of the Settings page (ATM-964)
    if let Some(section) = rest.strip_prefix("settings/") {
        return SETTINGS_SECTIONS.contains(&section);
    }
    let Some(after) = rest.strip_prefix("projects/") else {
        return false;
    };
    let parts: Vec<&str> = after.split('/').collect();
    let tab = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_lowercase());
    let reference = |r: &str| {
        !r.is_empty()
            && r.len() <= 64
            && r.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
    };
    // A document's path in its page's (ATM-806): one or more segments, none empty, `.` or `..`
    let document = |segments: &[&str]| {
        !segments.is_empty()
            && segments
                .iter()
                .all(|s| !s.is_empty() && *s != "." && *s != "..")
    };
    // A project's ID: any text, or a remote project's, `<id>@<machine>` (ATM-1040), its machine's ID as atm takes one
    let project = |id: &str| match id.split_once('@') {
        None => !id.is_empty(),
        Some((local, machine)) => !local.is_empty() && MachineId::parse(machine).is_ok(),
    };
    match parts.as_slice() {
        [id] => project(id),
        [id, t] => project(id) && tab(t),
        [id, "reviews" | "tasks", r] | [id, "reviews", r, "diffs" | "comments"] => {
            project(id) && reference(r)
        }
        [id, "documents", path @ ..] => project(id) && document(path),
        _ => false,
    }
}

/// Whether `path` is one of the dashboard's pages: one of the forms, or one in a workspace (`/w/<w>`, the workspace's
/// landing page, or `/w/<w>/<form>`; ADR-003 §5).
pub fn is_page(path: &str) -> bool {
    let Some(mut rest) = path.strip_prefix('/') else {
        return false;
    };
    if let Some(after) = rest.strip_prefix("w/") {
        let (workspace, page) = after.split_once('/').unwrap_or((after, ""));
        if workspace.is_empty() {
            return false;
        }
        rest = page;
    }
    is_form(rest) || rest.strip_suffix('/').is_some_and(is_form)
}

#[cfg(test)]
mod tests {
    use super::is_page;

    #[test]
    fn the_pages_are_the_dashboards_paths_and_nothing_under_them() {
        for page in [
            "/",
            "/projects",
            "/projects/",
            "/projects/abcd1234",
            "/projects/abcd1234/list",
            "/projects/any-id/",
            "/board",
            "/progress/",
            "/agents",
            "/reviews",
            "/w/work/reviews/",
            "/w/work",
            "/w/work/",
            "/w/work/board",
            "/w/work/projects/abcd1234/list",
            "/projects/abcd1234/reviews",
            "/projects/abcd1234/reviews/CR-7",
            "/projects/abcd1234/reviews/CR-8.2/",
            "/projects/abcd1234/reviews/0193c0de-77aa",
            "/w/work/projects/abcd1234/reviews/CR-7",
            "/projects/abcd1234/reviews/CR-7/comments",
            "/projects/abcd1234/reviews/CR-7/diffs/",
            "/w/work/projects/abcd1234/reviews/CR-8.2/diffs",
            // The sidebar overhaul's pages (ATM-751): All's List, the app's new tab, a project's Inbox and Documents
            "/list",
            "/w/work/list/",
            "/new",
            "/w/work/new",
            "/projects/abcd1234/inbox",
            "/projects/abcd1234/documents",
            // A task's own page (ATM-805)
            "/projects/abcd1234/tasks/ATM-7",
            "/projects/abcd1234/tasks/T-001/",
            "/w/work/projects/abcd1234/tasks/0193c0de-77aa",
            // A document's own page (ATM-806)
            "/projects/abcd1234/documents/README.md",
            "/projects/abcd1234/documents/docs/guides/svelte.md",
            "/projects/abcd1234/documents/src/app.ts:L40-L45",
            "/w/work/projects/abcd1234/documents/docs/x.md%23routes",
            // All projects' timeline (ATM-818)
            "/timeline",
            "/w/work/timeline/",
            // The Workspaces screen (ATM-844)
            "/workspaces",
            "/workspaces/",
            "/w/work/workspaces",
            // Settings and Help (ATM-964)
            "/settings",
            "/settings/",
            "/w/work/settings",
            "/settings/look",
            "/settings/about/",
            "/w/work/settings/features",
            // What the sidebar shows (ATM-1091)
            "/settings/sidebar",
            "/help",
            "/w/work/help/",
            // A remote project's pages (ATM-1040)
            "/projects/1f3a9c2e@build-box/kanban",
            "/projects/atm@box",
            "/w/work/projects/atm@box/reviews/CR-7/diffs",
            "/projects/atm@box/tasks/ATM-7",
            "/projects/atm@box/documents/docs/x.md",
        ] {
            assert!(is_page(page), "{page}");
        }
    }

    #[test]
    fn a_path_under_a_page_or_beside_one_is_not_a_page() {
        for other in [
            "/projects/abcd1234/tasks.json",
            "/projects/abcd1234/list/x",
            "/projects/abcd1234/List",
            "/projects//",
            "/boards",
            "/board/x",
            "/reviews/CR-7",
            "/tasks.json",
            "/w",
            "/w/",
            "/w//projects",
            "/w/work/tasks.json",
            "/w/work/projects/abcd1234/list/x",
            "/projects/abcd1234/reviews//",
            "/projects/abcd1234/reviews/CR-7/overview",
            "/projects/abcd1234/reviews/CR-7/files",
            "/projects/abcd1234/reviews/CR-7/diffs/x",
            "/projects/abcd1234/reviews/CR-7/Diffs",
            "/projects//reviews/CR-7/diffs",
            "/projects/abcd1234/reviews/CR 7",
            "/projects/abcd1234/reviews/CR_7",
            "/projects/abcd1234/reviews/<x>",
            "/projects/abcd1234/list/CR-7",
            "/projects//reviews/CR-7",
            "/new/x",
            "/list/x",
            "/news",
            "/timeline/x",
            "/workspaces/work",
            "/workspace",
            "/settings/colors",
            // Task cards, Header and Notifications, sections before they were parts of others (ATM-964)
            "/settings/cards",
            "/settings/header",
            "/settings/notifications",
            "/settings/About",
            "/settings/about/x",
            "/settings//",
            "/help/topics",
            "/helps",
            "/projects/abcd1234/tasks/ATM-7/notes",
            "/projects/abcd1234/tasks/ATM 7",
            "/projects//tasks/ATM-7",
            "/projects/abcd1234/documents/../secret",
            "/projects/abcd1234/documents/docs/./x.md",
            "/projects/abcd1234/documents/docs//x.md",
            "/projects//documents/x.md",
            // `@` only as a remote project's form: an ID before it, a machine's ID after it, once
            "/projects/@box",
            "/projects/atm@",
            "/projects/atm@-box",
            "/projects/atm@box@other",
            "/projects/atm@b_x/list",
            "",
        ] {
            assert!(!is_page(other), "{other}");
        }
    }
}
