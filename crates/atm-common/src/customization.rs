//! What a user chose of how atm shows itself to them (docs/ui-simplification-design.md §5, §6; ATM-903): which tabs
//! each view shows, in which order. Everyone has their own, the same in the app and every browser, and none of it is
//! in a project's files: atm keeps it per user (atm-db's `CustomizationStore`).
//!
//! What is kept is a [`CustomizationRecord`], read leniently: a field of the wrong type reads as not set, and the
//! fields a newer atm added are written back as they were. What atm serves and takes is a [`Customization`]: each view
//! resolved against the tabs this atm has, a tab it doesn't know left out and one the record lacks added, hidden, at
//! the end.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::json_record::{Layout, json_record, lenient, lenient_list};
use crate::{Error, ProjectId, Result, WorkspaceId};

/// A project's tabs, in their default order (§5.1): Kanban first. The names its addresses have (`…/kanban`).
pub const PROJECT_TABS: [&str; 10] = [
    "kanban",
    "list",
    "graph",
    "project",
    "inbox",
    "reviews",
    "documents",
    "timeline",
    "progress",
    "agents",
];

/// All Projects' tabs, in their default order (§5.1): Overview (`projects`) first.
pub const ALL_PROJECTS_TABS: [&str; 7] = [
    "projects", "board", "list", "reviews", "timeline", "progress", "agents",
];

/// A tab of a view, and whether the view shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewTab {
    pub tab: String,
    pub shown: bool,
}

impl ViewTab {
    fn of(tab: &str, shown: bool) -> Self {
        Self {
            tab: tab.to_string(),
            shown,
        }
    }
}

/// `known` in its order, only `shown` shown: a view's defaults.
fn view_of(known: &[&str], shown: &str) -> Vec<ViewTab> {
    known
        .iter()
        .map(|tab| ViewTab::of(tab, *tab == shown))
        .collect()
}

/// `stored` against the tabs `known`: each it has that is known, once, in its order, then those it lacks, hidden, in
/// `known`'s. None when it shows none of them (a view always shows one).
fn resolved(stored: &[ViewTab], known: &[&str]) -> Option<Vec<ViewTab>> {
    let mut view: Vec<ViewTab> = Vec::new();
    for entry in stored {
        if known.contains(&entry.tab.as_str()) && !view.iter().any(|t| t.tab == entry.tab) {
            view.push(entry.clone());
        }
    }
    for tab in known {
        if !view.iter().any(|t| t.tab == *tab) {
            view.push(ViewTab::of(tab, false));
        }
    }
    view.iter().any(|t| t.shown).then_some(view)
}

/// Whether `view`, the view `what`, may be kept: each of its tabs one of `known`, once, and one at least shown.
fn check_view(view: &[ViewTab], known: &[&str], what: &str) -> Result<()> {
    for (at, entry) in view.iter().enumerate() {
        if !known.contains(&entry.tab.as_str()) {
            return Err(Error::Invalid(format!(
                "{:?} isn't a tab of the {what}: one of {}",
                entry.tab,
                known.join(", ")
            )));
        }
        if view[..at].iter().any(|t| t.tab == entry.tab) {
            return Err(Error::Invalid(format!(
                "the {what} has {:?} twice",
                entry.tab
            )));
        }
    }
    if !view.iter().any(|t| t.shown) {
        return Err(Error::Invalid(format!(
            "the {what} shows no tab: one at least stays shown"
        )));
    }
    Ok(())
}

/// A project's own views, by workspace and project.
pub type ProjectViews = BTreeMap<WorkspaceId, BTreeMap<ProjectId, Vec<ViewTab>>>;

/// A user's customization, each view whole: every tab this atm has for it, in the user's order, shown or not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Customization {
    /// The tabs every project shows, unless it has its own view.
    pub project_view: Vec<ViewTab>,
    /// All Projects' tabs.
    pub all_projects_view: Vec<ViewTab>,
    /// Whether All Projects' Overview shows its timeline strip.
    pub timeline_strip: bool,
    /// The projects that have a view of their own: none uses the default project view.
    #[serde(default)]
    pub project_views: ProjectViews,
}

impl Default for Customization {
    /// A new user's (§5.1): projects show Kanban only, All Projects its Overview only, without the timeline strip.
    fn default() -> Self {
        Self {
            project_view: view_of(&PROJECT_TABS, "kanban"),
            all_projects_view: view_of(&ALL_PROJECTS_TABS, "projects"),
            timeline_strip: false,
            project_views: ProjectViews::new(),
        }
    }
}

impl Customization {
    /// Whether it may be kept: each view's tabs this atm's, each once, one at least shown.
    ///
    /// # Errors
    /// `Invalid`, naming the view and what is wrong with it.
    pub fn check(&self) -> Result<()> {
        check_view(&self.project_view, &PROJECT_TABS, "default project view")?;
        check_view(
            &self.all_projects_view,
            &ALL_PROJECTS_TABS,
            "All Projects view",
        )?;
        for (workspace, projects) in &self.project_views {
            for (project, view) in projects {
                check_view(
                    view,
                    &PROJECT_TABS,
                    &format!("view of {project} in {workspace}"),
                )?;
            }
        }
        Ok(())
    }

    /// The tabs `project` of `workspace` shows: its own view's, else the default project view's.
    #[must_use]
    pub fn view_of_project(&self, workspace: &WorkspaceId, project: &ProjectId) -> &[ViewTab] {
        self.project_views
            .get(workspace)
            .and_then(|projects| projects.get(project))
            .unwrap_or(&self.project_view)
    }
}

/// A user's customization as kept, each part read leniently: one of the wrong type reads as not set, a tab of a view
/// that isn't one is left out, and a field this atm doesn't know is written back as it was.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct CustomizationRecord {
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    project_view: Option<Vec<ViewTab>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    all_projects_view: Option<Vec<ViewTab>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    timeline_strip: Option<bool>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    project_views: Option<ProjectViews>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(CustomizationRecord, Serialize);

impl CustomizationRecord {
    /// The customization it keeps, each view resolved against this atm's tabs: a view not kept, or showing none of
    /// them, is its default; a project's own view showing none goes, and the project uses the default one.
    #[must_use]
    pub fn customization(&self) -> Customization {
        let defaults = Customization::default();
        let view = |stored: &Option<Vec<ViewTab>>, known: &[&str], default: Vec<ViewTab>| {
            stored
                .as_deref()
                .and_then(|stored| resolved(stored, known))
                .unwrap_or(default)
        };
        let mut project_views = ProjectViews::new();
        for (workspace, projects) in self.project_views.iter().flatten() {
            let own: BTreeMap<ProjectId, Vec<ViewTab>> = projects
                .iter()
                .filter_map(|(project, stored)| {
                    resolved(stored, &PROJECT_TABS).map(|view| (project.clone(), view))
                })
                .collect();
            if !own.is_empty() {
                project_views.insert(workspace.clone(), own);
            }
        }
        Customization {
            project_view: view(&self.project_view, &PROJECT_TABS, defaults.project_view),
            all_projects_view: view(
                &self.all_projects_view,
                &ALL_PROJECTS_TABS,
                defaults.all_projects_view,
            ),
            timeline_strip: self.timeline_strip.unwrap_or(defaults.timeline_strip),
            project_views,
        }
    }

    /// It keeps `customization` now; what it kept that this atm doesn't know stays.
    ///
    /// # Errors
    /// What [`Customization::check`] refuses, nothing changed then.
    pub fn set(&mut self, customization: &Customization) -> Result<()> {
        customization.check()?;
        for name in [
            "project_view",
            "all_projects_view",
            "timeline_strip",
            "project_views",
        ] {
            self.layout.forget(name);
        }
        self.project_view = Some(customization.project_view.clone());
        self.all_projects_view = Some(customization.all_projects_view.clone());
        self.timeline_strip = Some(customization.timeline_strip);
        self.project_views = Some(customization.project_views.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests;
