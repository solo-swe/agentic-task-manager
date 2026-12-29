use atm_common::MachineId;

const SETTINGS_SECTIONS: [&str; 8] = [
    "look",
    "documents",
    "tabs",
    "sidebar",
    "features",
    "keys",
    "general",
    "about",
];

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
            | "all"
            | "all/projects"
    ) {
        return true;
    }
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
    let document = |segments: &[&str]| {
        !segments.is_empty()
            && segments
                .iter()
                .all(|s| !s.is_empty() && *s != "." && *s != "..")
    };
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
            "/list",
            "/w/work/list/",
            "/new",
            "/w/work/new",
            "/projects/abcd1234/inbox",
            "/projects/abcd1234/documents",
            "/projects/abcd1234/tasks/ATM-7",
            "/projects/abcd1234/tasks/T-001/",
            "/w/work/projects/abcd1234/tasks/0193c0de-77aa",
            "/projects/abcd1234/documents/README.md",
            "/projects/abcd1234/documents/docs/guides/svelte.md",
            "/projects/abcd1234/documents/src/app.ts:L40-L45",
            "/w/work/projects/abcd1234/documents/docs/x.md%23routes",
            "/timeline",
            "/w/work/timeline/",
            "/workspaces",
            "/workspaces/",
            "/w/work/workspaces",
            "/settings",
            "/settings/",
            "/w/work/settings",
            "/settings/look",
            "/settings/about/",
            "/w/work/settings/features",
            "/settings/sidebar",
            "/help",
            "/w/work/help/",
            "/all",
            "/w/work/all/",
            "/all/projects",
            "/w/work/all/projects/",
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
            "/settings/cards",
            "/settings/header",
            "/settings/notifications",
            "/settings/About",
            "/settings/about/x",
            "/settings//",
            "/help/topics",
            "/helps",
            "/all/x",
            "/all/board",
            "/all/projects/x",
            "/alls",
            "/projects/abcd1234/tasks/ATM-7/notes",
            "/projects/abcd1234/tasks/ATM 7",
            "/projects//tasks/ATM-7",
            "/projects/abcd1234/documents/../secret",
            "/projects/abcd1234/documents/docs/./x.md",
            "/projects/abcd1234/documents/docs//x.md",
            "/projects//documents/x.md",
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
