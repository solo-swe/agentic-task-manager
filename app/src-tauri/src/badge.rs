//! What needs the user, from the app (T-518, T-520; docs/app-desktop-ui-design.md §7): the workspace's needs-you count
//! (in review, blocked on the user, work done together) on the app's icon, and a system notification when a project's
//! count goes up; Settings turns each off (T-517). macOS and Linux show a count (`set_badge_count`; Linux where the
//! desktop shows one); Windows, where Tauri has no count, a small icon of it over the taskbar button
//! (`set_overlay_icon`). The counts and the projects' names are the app's own, read from the user's project list: the
//! page only says which workspace it shows, so no text of the page's reaches a notification.
// The overlay icon is Windows' only; its tests run everywhere
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use std::collections::HashMap;
use std::sync::Mutex;

use atm_common::{ProjectId, WorkspaceId};
use atm_lib::summary::NeedsYouByScope;
use atm_lib::workspaces::ProjectListEntry;
use serde::Deserialize;
use specta::Type;
use tauri::{Manager, Runtime, State, WebviewWindow};

use crate::commands::{AppError, AppState};

/// A notification's title: the app's name (T-531).
const TITLE: &str = crate::menu::APP_NAME;
/// A project's name in a notification is at most this long.
const MAX_NAME: usize = 80;

/// A project with tasks that need the user, and how many.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectNeed {
    pub id: ProjectId,
    pub name: String,
    pub count: u32,
}

/// What the user's Settings count as needing them (ATM-1094): which of the kinds, and in which scope, every task's or
/// the active sprint's only. The page sends it with each report; the counts stay the app's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[allow(clippy::struct_excessive_bools)] // reason: Settings' switches, each its own
pub struct NeedsYouChoice {
    /// Tasks in review
    pub review: bool,
    /// Code reviews waiting on the user
    pub code_reviews: bool,
    /// Tasks blocked on the user
    pub blocked: bool,
    /// Work to do together with the user
    pub together: bool,
    /// The active sprint's only (a project without one counts every task)
    pub active_sprint_only: bool,
}

impl NeedsYouChoice {
    /// What `by` counts of the kinds chosen, in the scope chosen.
    #[must_use]
    pub fn count(&self, by: &NeedsYouByScope) -> usize {
        let counts = if self.active_sprint_only {
            &by.active_sprint
        } else {
            &by.all
        };
        [
            (self.review, counts.review),
            (self.code_reviews, counts.code_reviews),
            (self.blocked, counts.blocked_on_user),
            (self.together, counts.together),
        ]
        .into_iter()
        .filter_map(|(on, n)| on.then_some(n))
        .fold(0, usize::saturating_add)
    }
}

/// How many things need the user in each project of a listing (`list_projects`'s), of what `choice` counts: tasks in
/// review, code reviews waiting on them (ATM-606: a task in review through one of those is counted once, by atm-lib),
/// tasks blocked on them and work done together, as the dashboard counts them (`needsYou`); a missing project has none.
#[must_use]
pub fn waiting_of(projects: &[ProjectListEntry], choice: &NeedsYouChoice) -> Vec<ProjectNeed> {
    projects
        .iter()
        .filter_map(|p| {
            Some(need(
                p.id.as_ref()?,
                p.name.as_deref().unwrap_or_default(),
                choice.count(&p.summary.as_ref()?.needs_you_by_scope),
            ))
        })
        .collect()
}

/// Project `id`'s need, called `name`: `count`, at most what a `u32` holds.
fn need(id: &ProjectId, name: &str, count: usize) -> ProjectNeed {
    ProjectNeed {
        id: id.clone(),
        name: name.to_owned(),
        count: u32::try_from(count).unwrap_or(u32::MAX),
    }
}

/// What a notification says of a project whose `count` went up.
#[must_use]
pub fn notice(name: &str, count: u32) -> String {
    let name: String = name
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME)
        .collect();
    // Tasks and code reviews alike (ATM-606)
    if count == 1 {
        format!("{name}: 1 thing needs you")
    } else {
        format!("{name}: {count} things need you")
    }
}

/// The counts seen last, per workspace, so a notification says only what is new; and each window's workspace and its
/// total, for the badge.
#[derive(Default)]
pub struct BadgeTracker {
    seen: Mutex<HashMap<WorkspaceId, HashMap<ProjectId, u32>>>,
    shown: Mutex<WindowTotals>,
}

/// Which workspace each window (by its label) shows, and each workspace's total as last read.
#[derive(Default)]
struct WindowTotals {
    windows: HashMap<String, WorkspaceId>,
    totals: HashMap<WorkspaceId, u32>,
}

impl BadgeTracker {
    /// `window` shows `workspace`, `total` things needing the user: what the app's one badge shows, the totals of the
    /// workspaces the windows show, each workspace once (ATM-677, audit A9: the badge is the app's, not the window's
    /// that asked last).
    pub fn badge_total(&self, window: &str, workspace: &WorkspaceId, total: u32) -> u32 {
        let mut shown = crate::locked(&self.shown);
        shown.windows.insert(window.to_owned(), workspace.clone());
        shown.totals.insert(workspace.clone(), total);
        // A workspace in two windows counts once, as its latest total (the same projects)
        let WindowTotals { windows, totals } = &mut *shown;
        totals.retain(|w, _| windows.values().any(|v| v == w));
        totals.values().fold(0, |sum, n| sum.saturating_add(*n))
    }

    /// `window` closed: its workspace counts no more, unless another window shows it.
    pub fn forget(&self, window: &str) {
        crate::locked(&self.shown).windows.remove(window);
    }
    /// `workspace`'s projects wait as `now` says: what to notify, a notice per project whose count went up since the
    /// last time. The first time for a workspace (the app's start, a switch) only sets what was seen.
    pub fn update(&self, workspace: &WorkspaceId, now: &[ProjectNeed]) -> Vec<String> {
        let mut seen = crate::locked(&self.seen);
        let counts: HashMap<ProjectId, u32> = now.iter().map(|w| (w.id.clone(), w.count)).collect();
        let notices = seen.get(workspace).map_or_else(Vec::new, |before| {
            now.iter()
                .filter(|w| w.count > before.get(&w.id).copied().unwrap_or(0))
                .map(|w| notice(&w.name, w.count))
                .collect()
        });
        seen.insert(workspace.clone(), counts);
        notices
    }
}

/// The overlay icon's size, in pixels (Windows draws it at 16×16).
const SIZE: u32 = 16;
/// The badge's color and its text's (RGBA).
const RED: [u8; 4] = [0xd9, 0x30, 0x25, 0xff];
const WHITE: [u8; 4] = [0xff, 0xff, 0xff, 0xff];

/// The count a badge shows: none for nothing (no badge).
#[must_use]
pub fn badge_count(count: Option<u32>) -> Option<i64> {
    count.filter(|n| *n > 0).map(i64::from)
}

/// A 3×5 glyph per character the overlay icon writes (1 to 9, and the `+` of "9+"), a row per entry, its three bits
/// left to right.
fn glyph(c: char) -> [u8; 5] {
    match c {
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b001, 0b001, 0b001],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        _ => [0b000, 0b010, 0b111, 0b010, 0b000],
    }
}

/// Windows' overlay icon for `count` (at least 1): a red disc with the count in white, "9+" past nine. Its RGBA
/// pixels, `SIZE` × `SIZE`.
#[must_use]
pub fn overlay_icon(count: u32) -> Vec<u8> {
    let size = SIZE as usize;
    let mut pixels = vec![0u8; size * size * 4];
    let mut put = |x: usize, y: usize, color: [u8; 4]| {
        if x < size && y < size {
            let at = (y * size + x) * 4;
            pixels[at..at + 4].copy_from_slice(&color);
        }
    };
    // The disc, in half pixels from its center (each pixel's middle), so it stays whole numbers
    let diameter = i64::from(SIZE);
    for (y, row) in (0..diameter).zip(0..size) {
        for (x, col) in (0..diameter).zip(0..size) {
            let (dx, dy) = (2 * x + 1 - diameter, 2 * y + 1 - diameter);
            if dx * dx + dy * dy <= diameter * diameter {
                put(col, row, RED);
            }
        }
    }
    // The count: one digit twice the glyphs' size, two characters at their size
    let text = if count > 9 {
        "9+".to_owned()
    } else {
        count.to_string()
    };
    let (scale, gap) = if text.len() == 1 { (2, 0) } else { (1, 1) };
    let width = text.len() * 3 * scale + (text.len() - 1) * gap;
    let (left, top) = ((size - width) / 2, (size - 5 * scale) / 2);
    for (n, c) in text.chars().enumerate() {
        let x0 = left + n * (3 * scale + gap);
        for (row, bits) in glyph(c).iter().enumerate() {
            for col in 0..3 {
                if bits & (0b100 >> col) != 0 {
                    for dy in 0..scale {
                        for dx in 0..scale {
                            put(x0 + col * scale + dx, top + row * scale + dy, WHITE);
                        }
                    }
                }
            }
        }
    }
    pixels
}

/// Show `count` (none, or 0, for no badge) on the app's icon, through `window`: on Windows, as an overlay icon.
#[cfg(target_os = "windows")]
fn show_badge<R: Runtime>(window: &WebviewWindow<R>, count: Option<u32>) -> tauri::Result<()> {
    window.set_overlay_icon(
        badge_count(count)
            .and(count)
            .map(|n| tauri::image::Image::new_owned(overlay_icon(n), SIZE, SIZE)),
    )
}

/// Show `count` (none, or 0, for no badge) on the app's icon, through `window`.
#[cfg(not(target_os = "windows"))]
fn show_badge<R: Runtime>(window: &WebviewWindow<R>, count: Option<u32>) -> tauri::Result<()> {
    window.set_badge_count(badge_count(count))
}

/// The calling window's page shows `workspace`: the app reads how many things need the user in its projects, of what
/// `choice` counts (ATM-1094), shows the total on its icon (`badge`), and notifies a project whose count went up
/// (`notify`; not while one of the app's windows is in front, where the user sees it). The page calls it as the
/// workspace's projects, or the user's Settings, change.
///
/// # Errors
/// No such workspace; a badge the platform can't show.
#[tauri::command]
#[specta::specta]
pub async fn needs_you<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    choice: NeedsYouChoice,
    badge: bool,
    notify: bool,
) -> Result<(), AppError> {
    // Its projects as `list_projects` lists them, without making it the one opened last (T-520)
    let projects = state
        .workspaces()
        .workspace(&workspace)?
        .listing()
        .projects();
    let now = waiting_of(&projects, &choice);
    let notices = state.needs_you().update(&workspace, &now);
    let total = now.iter().fold(0u32, |sum, w| sum.saturating_add(w.count));
    let all = state
        .needs_you()
        .badge_total(window.label(), &workspace, total);
    show_badge(&window, badge.then_some(all))?;
    let app = window.app_handle();
    let in_front = app
        .webview_windows()
        .values()
        .any(|w| w.is_focused().unwrap_or(false));
    notification::show(app, TITLE, due(notify, in_front, notices));
    Ok(())
}

/// The notices to show: none unless the page asks for them (`notify`), nor while one of the app's windows is in front,
/// where the user sees the change.
fn due(notify: bool, in_front: bool, notices: Vec<String>) -> Vec<String> {
    if notify && !in_front {
        notices
    } else {
        Vec::new()
    }
}

/// The system's notifications.
mod notification;

#[cfg(test)]
mod tests {
    use super::*;

    fn workspace(id: &str) -> WorkspaceId {
        WorkspaceId::parse(id).unwrap()
    }

    fn project(id: &str) -> ProjectId {
        ProjectId::parse(id).unwrap()
    }

    /// Every kind chosen, in `scope`
    fn every_kind(active_sprint_only: bool) -> NeedsYouChoice {
        NeedsYouChoice {
            review: true,
            code_reviews: true,
            blocked: true,
            together: true,
            active_sprint_only,
        }
    }

    /// 1 in review, 2 code reviews, 4 blocked, 8 together of every task; 16, 32, 64, 128 of the active sprint's: each
    /// sum names what it added
    fn by_scope() -> NeedsYouByScope {
        let counts = |base: usize| atm_lib::summary::NeedsYouCounts {
            review: base,
            code_reviews: base * 2,
            blocked_on_user: base * 4,
            together: base * 8,
        };
        NeedsYouByScope {
            all: counts(1),
            active_sprint: counts(16),
        }
    }

    /// ATM-1094: the kinds chosen are added up, in the scope chosen; none chosen counts nothing
    #[test]
    fn a_choice_counts_its_kinds_in_its_scope() {
        let by = by_scope();
        let only = |kind: usize, active_sprint_only| NeedsYouChoice {
            review: kind == 0,
            code_reviews: kind == 1,
            blocked: kind == 2,
            together: kind == 3,
            active_sprint_only,
        };
        for (kind, (all, sprint)) in [(1, 16), (2, 32), (4, 64), (8, 128)]
            .into_iter()
            .enumerate()
        {
            assert_eq!(only(kind, false).count(&by), all, "kind {kind}, every task");
            assert_eq!(
                only(kind, true).count(&by),
                sprint,
                "kind {kind}, the active sprint"
            );
        }
        assert_eq!(every_kind(false).count(&by), 15);
        assert_eq!(every_kind(true).count(&by), 240);
        assert_eq!(only(9, false).count(&by), 0, "none chosen");
    }

    /// The choice as the page sends it (Settings' prefs, ATM-1094)
    #[test]
    fn a_choice_reads_as_the_page_sends_it() {
        let sent = serde_json::json!({
            "review": true, "code_reviews": false, "blocked": true, "together": false, "active_sprint_only": true
        });
        assert_eq!(
            serde_json::from_value::<NeedsYouChoice>(sent).expect("a choice"),
            NeedsYouChoice {
                review: true,
                code_reviews: false,
                blocked: true,
                together: false,
                active_sprint_only: true
            }
        );
    }

    /// The notices are due when the page asks for them and none of the app's windows is in front
    #[test]
    fn notices_are_due_when_asked_for_and_the_app_is_behind() {
        let notices = || vec!["Alpha needs you".to_owned()];
        assert_eq!(due(true, false, notices()), notices());
        assert_eq!(due(true, true, notices()), Vec::<String>::new());
        assert_eq!(due(false, false, notices()), Vec::<String>::new());
    }

    /// A project's need is its count, more than a `u32` holds its largest
    #[test]
    fn a_projects_need_is_its_count() {
        assert_eq!(
            need(&project("a"), "Alpha", 6),
            ProjectNeed {
                id: project("a"),
                name: "Alpha".into(),
                count: 6
            }
        );
        assert_eq!(need(&project("b"), "", usize::MAX).count, u32::MAX);
    }

    /// No projects need nothing; a missing project (no summary) and one without an ID are left out
    #[test]
    fn a_listing_without_summaries_needs_nothing() {
        assert_eq!(waiting_of(&[], &every_kind(false)), Vec::new());
        let entry = |id: Option<&str>, missing| ProjectListEntry {
            id: id.map(project),
            name: Some("Gone".into()),
            path: "/gone".into(),
            missing,
            summary: None,
            worktrees: Vec::new(),
            logo: None,
        };
        assert_eq!(
            waiting_of(
                &[entry(Some("c"), true), entry(None, false)],
                &every_kind(false)
            ),
            Vec::new()
        );
    }

    fn waiting(id: &str, count: u32) -> ProjectNeed {
        ProjectNeed {
            id: project(id),
            name: id.to_uppercase(),
            count,
        }
    }

    #[test]
    fn a_notice_only_for_a_count_that_went_up_and_none_at_the_start() {
        let seen = BadgeTracker::default();
        let default = workspace("default");
        assert_eq!(
            seen.update(&default, &[waiting("a", 2)]),
            Vec::<String>::new()
        );
        assert_eq!(
            seen.update(&default, &[waiting("a", 2)]),
            Vec::<String>::new()
        );
        assert_eq!(
            seen.update(&default, &[waiting("a", 3), waiting("b", 1)]),
            ["A: 3 things need you", "B: 1 thing needs you"]
        );
        assert_eq!(
            seen.update(&default, &[waiting("a", 1)]),
            Vec::<String>::new(),
            "fewer"
        );
        // Another workspace starts on its own
        assert_eq!(
            seen.update(&workspace("work"), &[waiting("a", 9)]),
            Vec::<String>::new()
        );
    }

    /// A project gone from the listing and back counts from nothing, as a new one does; a new one with nothing
    /// waiting says nothing
    #[test]
    fn a_project_new_to_the_listing_counts_from_nothing() {
        let seen = BadgeTracker::default();
        let default = workspace("default");
        seen.update(&default, &[waiting("a", 2)]);
        assert_eq!(
            seen.update(&default, &[waiting("b", 0)]),
            Vec::<String>::new()
        );
        assert_eq!(
            seen.update(&default, &[waiting("a", 2), waiting("b", 0)]),
            ["A: 2 things need you"]
        );
    }

    #[test]
    fn a_notice_shows_a_projects_name_without_control_characters_and_cut_short() {
        // At the limit it is whole; its characters, not its bytes, are counted
        let at_limit = "é".repeat(MAX_NAME);
        assert_eq!(
            notice(&at_limit, 1),
            format!("{at_limit}: 1 thing needs you")
        );
        assert_eq!(notice("", 3), ": 3 things need you");
        assert_eq!(notice("App\n\u{7}", 2), "App: 2 things need you");
        assert_eq!(
            notice(&"x".repeat(200), 1).chars().count(),
            MAX_NAME + ": 1 thing needs you".len()
        );
    }

    /// ATM-677, audit A9: the badge is the sum of what the windows show, a workspace in two windows once, a closed
    /// window's no more, and never past what a `u32` holds
    #[test]
    fn the_badge_sums_the_windows_workspaces_each_once() {
        let needs = BadgeTracker::default();
        let (default, work) = (workspace("default"), workspace("work"));
        assert_eq!(needs.badge_total("main", &default, 3), 3);
        assert_eq!(needs.badge_total("window-1", &work, 2), 5);
        // Another window on the same workspace: counted once, at its latest total
        assert_eq!(needs.badge_total("window-2", &work, 4), 7);
        // The window that asks shows a smaller count now
        assert_eq!(needs.badge_total("main", &default, 1), 5);
        needs.forget("window-1");
        assert_eq!(
            needs.badge_total("main", &default, 1),
            5,
            "window-2 shows work"
        );
        needs.forget("window-2");
        assert_eq!(needs.badge_total("main", &default, 1), 1);
        // A window switching workspace counts only the new one
        assert_eq!(needs.badge_total("main", &work, 6), 6);
        assert_eq!(
            needs.badge_total("window-3", &workspace("big"), u32::MAX),
            u32::MAX
        );
    }

    /// A page showing a workspace: its projects' needs are read from the app's own listing and seen, so the next
    /// change notifies only what went up, and the badge shown; a workspace that isn't there is refused. The
    /// notification itself is the system's (the plugin's): the integration tests'
    #[test]
    fn a_page_showing_a_workspace_reads_what_needs_the_user() {
        use tauri::async_runtime::block_on;
        let task = serde_json::from_value(serde_json::json!(
            {"id": "APP-1", "name": "One", "status": "in_review"}
        ))
        .expect("a task");
        let meta = serde_json::json!({"project": "App", "key": "APP"});
        let store =
            atm_lib::MemoryStore::new(vec![task], Vec::new(), meta.as_object().expect("settings"))
                .expect("task data");
        let app = tauri::test::mock_builder()
            .manage(AppState::new(
                atm_lib::runtime::MemoryRuntime::of(store).workspaces(),
            ))
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .expect("the mock app");
        let window = tauri::WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
            .build()
            .expect("a window");
        let default = WorkspaceId::default_workspace();
        for badge in [true, false] {
            assert_eq!(
                block_on(needs_you(
                    window.clone(),
                    app.state(),
                    default.clone(),
                    every_kind(false),
                    badge,
                    false
                )),
                Ok(())
            );
        }
        // Seen: one more is news at once (a workspace seen the first time would only be noted)
        let needs = app.state::<AppState>().inner().needs_you();
        assert_eq!(
            needs.update(&default, &[waiting("p1", 2)]).len(),
            1,
            "a notice for p1"
        );
        assert!(matches!(
            block_on(needs_you(
                window,
                app.state(),
                workspace("gone"),
                every_kind(false),
                true,
                false
            )),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn nothing_waiting_is_no_badge() {
        assert_eq!(badge_count(None), None);
        assert_eq!(badge_count(Some(0)), None);
        assert_eq!(badge_count(Some(3)), Some(3));
    }

    /// The pixel at (x, y)
    fn at(pixels: &[u8], x: usize, y: usize) -> [u8; 4] {
        let i = (y * SIZE as usize + x) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    }

    #[test]
    fn the_overlay_icon_is_a_red_disc_with_the_count() {
        for count in [1, 7, 12, 400] {
            let pixels = overlay_icon(count);
            assert_eq!(pixels.len(), (SIZE * SIZE * 4) as usize);
            // Clear corners, red edge, white text in the middle
            assert_eq!(at(&pixels, 0, 0)[3], 0, "{count}");
            assert_eq!(at(&pixels, 8, 0), RED, "{count}");
            let white = (0..SIZE as usize * SIZE as usize)
                .filter(|i| at(&pixels, i % 16, i / 16) == WHITE)
                .count();
            assert!(white > 5, "{count}: the count is drawn");
        }
        // Past nine, every count looks the same ("9+")
        assert_eq!(overlay_icon(12), overlay_icon(400));
        assert_ne!(overlay_icon(1), overlay_icon(7));
    }

    /// Each count from one to nine draws its own digit, and ten is the first "9+"
    #[test]
    fn each_count_to_nine_looks_its_own() {
        let icons: Vec<Vec<u8>> = (1..=10).map(overlay_icon).collect();
        for (a, first) in icons.iter().enumerate() {
            for (b, second) in icons.iter().enumerate().skip(a + 1) {
                assert_ne!(first, second, "{} and {} look the same", a + 1, b + 1);
            }
        }
        assert_eq!(overlay_icon(10), overlay_icon(u32::MAX));
    }
}
