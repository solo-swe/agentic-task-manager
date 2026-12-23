//! What a user chose of how atm shows itself to them (docs/ui-simplification-design.md §5, §6; ATM-903): which tabs
//! each view shows, in which order, which chips task cards show, in which order and how (ATM-905), and how the
//! headers' Progress and Activity pills show (ATM-906), and which features are on (ATM-964). Everyone has their own,
//! the same in the app and every browser, and none of it is in a project's files: atm keeps it per user (atm-db's
//! `CustomizationStore`).
//!
//! What is kept is a [`CustomizationRecord`], read leniently: a field of the wrong type reads as not set, and the
//! fields a newer atm added are written back as they were. What atm serves and takes is a [`Customization`]: each view
//! made from the record's entries against the tabs this atm has, a tab it doesn't know left out and one the record
//! lacks added, hidden, at the end; the cards' chips the same way. Every project shows the same view and the same
//! chips: a project of its own is for later.

use serde::{Deserialize, Serialize};

use crate::json_record::{Layout, json_record, lenient, lenient_list};
use crate::{Error, Result, ReviewMode};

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

/// The chips a task card can show (§5.2), in their default order: what describes a task. Those saying where it stands
/// (its sprint, stage, review, branch) aren't chosen: a card shows them when they apply.
pub const CARD_CHIPS: [&str; 4] = ["priority", "kind", "labels", "components"];

/// How a card shows a chip: as text, its name (the badge cards have always had), or as color, a swatch of the chip's
/// color with its name in its tooltip and for screen readers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum ChipLook {
    Text,
    Color,
}

/// A chip task cards can show, whether they show it, and how.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CardChip {
    pub chip: String,
    pub shown: bool,
    pub look: ChipLook,
}

impl CardChip {
    fn of(chip: &str, shown: bool) -> Self {
        Self {
            chip: chip.to_string(),
            shown,
            look: ChipLook::Text,
        }
    }
}

/// A new user's cards' chips (§5.2): every chip in the default order, the priority alone shown, each as text.
fn default_card_chips() -> Vec<CardChip> {
    CARD_CHIPS
        .iter()
        .map(|chip| CardChip::of(chip, *chip == "priority"))
        .collect()
}

/// The cards' chips that `entries` give, as a record holds them: each entry naming a chip, the first for a chip only, in
/// their order; then each chip no entry names, hidden, as text, in the default order. Showing none is a choice too.
fn card_chips_from(entries: &[CardChip]) -> Vec<CardChip> {
    let mut chips: Vec<CardChip> = Vec::new();
    for entry in entries {
        if CARD_CHIPS.contains(&entry.chip.as_str()) && !chips.iter().any(|c| c.chip == entry.chip)
        {
            chips.push(entry.clone());
        }
    }
    for chip in CARD_CHIPS {
        if !chips.iter().any(|c| c.chip == chip) {
            chips.push(CardChip::of(chip, false));
        }
    }
    chips
}

/// Whether `chips` may be kept as the cards' chips: each one of [`CARD_CHIPS`], none twice.
fn check_card_chips(chips: &[CardChip]) -> Result<()> {
    for (at, entry) in chips.iter().enumerate() {
        if !CARD_CHIPS.contains(&entry.chip.as_str()) {
            return Err(Error::Invalid(format!(
                "{:?} isn't a chip task cards show: one of {}",
                entry.chip,
                CARD_CHIPS.join(", ")
            )));
        }
        if chips[..at].iter().any(|c| c.chip == entry.chip) {
            return Err(Error::Invalid(format!(
                "the cards' chips have {:?} twice",
                entry.chip
            )));
        }
    }
    Ok(())
}

/// The features a user can turn on or off (docs/settings-page-design.md §3.4, ATM-964), in Settings' order: each a
/// part of atm the dashboard shows, not what atm does. `reviews` and `analysis` are their groups' own switches, over
/// `live_reviews` and the features after `analysis`; the dashboard shows a feature when it and its group's switch are
/// on. What is always on (a project's Kanban, All Projects' Overview) has no switch, and neither does a tab that is
/// only a tab (Task List, Omniboard, Dependencies, …): Settings ▸ Tabs shows or hides it. A record keeping a feature
/// no longer here reads without it ([`features_from`]). `frozen_tabs` (ATM-1153): the app's frozen tabs, off unless
/// turned on.
pub const FEATURES: [&str; 13] = [
    "sprints",
    "releases",
    "components",
    "reviews",
    "live_reviews",
    "inbox",
    "timeline",
    "analysis",
    "progress",
    "forecasts",
    "activity",
    "workspaces",
    "frozen_tabs",
];

/// A feature, and whether its switch is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct FeatureSwitch {
    pub feature: String,
    pub on: bool,
}

/// Every feature, in [`FEATURES`]' order, each `on` or not.
fn features_all(on: bool) -> Vec<FeatureSwitch> {
    FEATURES
        .iter()
        .map(|feature| FeatureSwitch {
            feature: (*feature).to_string(),
            on,
        })
        .collect()
}

/// The features that were always on before they had a switch (ATM-1119: the Review lane and the review links): a
/// record kept before then, which doesn't name them, has them on, so nothing its user saw goes away.
const SWITCHED_LATER: [&str; 1] = ["reviews"];

/// The switches `entries` give, as a record holds them: every feature in [`FEATURES`]' order, each as the first entry
/// naming it says; one no entry names is off, unless it was always on before it had a switch ([`SWITCHED_LATER`]).
fn features_from(entries: &[FeatureSwitch]) -> Vec<FeatureSwitch> {
    FEATURES
        .iter()
        .map(|feature| FeatureSwitch {
            feature: (*feature).to_string(),
            on: entries
                .iter()
                .find(|entry| entry.feature == *feature)
                .map_or(SWITCHED_LATER.contains(feature), |entry| entry.on),
        })
        .collect()
}

/// Whether `features` may be kept: each one of [`FEATURES`], none twice.
fn check_features(features: &[FeatureSwitch]) -> Result<()> {
    for (at, entry) in features.iter().enumerate() {
        if !FEATURES.contains(&entry.feature.as_str()) {
            return Err(Error::Invalid(format!(
                "{:?} isn't a feature: one of {}",
                entry.feature,
                FEATURES.join(", ")
            )));
        }
        if features[..at].iter().any(|f| f.feature == entry.feature) {
            return Err(Error::Invalid(format!(
                "the features have {:?} twice",
                entry.feature
            )));
        }
    }
    Ok(())
}

/// How the Progress and Activity pills at the right of a page's header show (§5.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum PillStyle {
    /// Not at all.
    Hidden,
    /// What they show as plain information, its tooltip saying what it is: not a button, no popup. A new user's.
    #[default]
    Basic,
    /// Buttons that open their popups.
    Advanced,
}

/// A tab of a view, and whether the view shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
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

/// The page a view is of: a project's, or All Projects'. Each has its own tabs, and a view of it lists every one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Project,
    AllProjects,
}

impl Page {
    /// Its tabs, in their default order; the first is the one a new user's view shows.
    fn tabs(self) -> &'static [&'static str] {
        match self {
            Self::Project => &PROJECT_TABS,
            Self::AllProjects => &ALL_PROJECTS_TABS,
        }
    }

    fn has(self, tab: &str) -> bool {
        self.tabs().contains(&tab)
    }

    /// A new user's view of it: every tab in the default order, only the first shown.
    fn default_view(self) -> Vec<ViewTab> {
        let tabs = self.tabs();
        tabs.iter()
            .map(|tab| ViewTab::of(tab, *tab == tabs[0]))
            .collect()
    }

    /// The view of it that `entries` give, as a record holds them: each entry naming one of its tabs, the first for a
    /// tab only, in their order; then each tab no entry names, hidden, in the default order. None when that shows no
    /// tab (a view always shows one).
    fn view_from(self, entries: &[ViewTab]) -> Option<Vec<ViewTab>> {
        let mut view: Vec<ViewTab> = Vec::new();
        for entry in entries {
            if self.has(&entry.tab) && !view.iter().any(|t| t.tab == entry.tab) {
                view.push(entry.clone());
            }
        }
        for tab in self.tabs() {
            if !view.iter().any(|t| t.tab == *tab) {
                view.push(ViewTab::of(tab, false));
            }
        }
        view.iter().any(|t| t.shown).then_some(view)
    }

    /// Whether `view`, named `title` in an error, may be kept as a view of it: each entry one of its tabs, none twice,
    /// one at least shown.
    fn check(self, view: &[ViewTab], title: &str) -> Result<()> {
        for (at, entry) in view.iter().enumerate() {
            if !self.has(&entry.tab) {
                return Err(Error::Invalid(format!(
                    "{:?} isn't a tab of the {title}: one of {}",
                    entry.tab,
                    self.tabs().join(", ")
                )));
            }
            if view[..at].iter().any(|t| t.tab == entry.tab) {
                return Err(Error::Invalid(format!(
                    "the {title} has {:?} twice",
                    entry.tab
                )));
            }
        }
        if !view.iter().any(|t| t.shown) {
            return Err(Error::Invalid(format!(
                "the {title} shows no tab: one at least stays shown"
            )));
        }
        Ok(())
    }
}

/// A user's customization, each view whole: every tab this atm has for it, in the user's order, shown or not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(deny_unknown_fields)]
pub struct Customization {
    /// The tabs every project shows.
    pub project_view: Vec<ViewTab>,
    /// All Projects' tabs.
    pub all_projects_view: Vec<ViewTab>,
    /// Whether All Projects' Overview shows its timeline strip.
    pub timeline_strip: bool,
    /// The chips task cards show, in their order, each as text or color: every chip this atm has, shown or not.
    pub card_chips: Vec<CardChip>,
    /// How the headers' Progress and Activity pills show.
    pub pills: PillStyle,
    /// The features' switches (ATM-964): every feature this atm has, on or not.
    pub features: Vec<FeatureSwitch>,
    /// The review mode the user chose for the projects they create (ATM-1119), kept whether or not the `reviews`
    /// feature is on: [`Self::new_project_review`] is the one a new project starts with. Not chosen (and from a page
    /// from before it, which sends none), [`UNCHOSEN_REVIEW`].
    #[serde(default = "unchosen_review")]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub new_project_review: ReviewMode,
}

/// The review mode of new projects for a user who hasn't chosen one: `async`, a project's own when it names none
/// (ATM-1097), so a user with Review on gets what new projects got before there was a choice.
pub const UNCHOSEN_REVIEW: ReviewMode = ReviewMode::Async;

fn unchosen_review() -> ReviewMode {
    UNCHOSEN_REVIEW
}

impl Default for Customization {
    /// A new user's (§5.1 to §5.3): projects show Kanban only, All Projects its Overview only, without the timeline
    /// strip; cards their priority only, as text; the pills basic; every feature off, only what is always on shown.
    fn default() -> Self {
        Self {
            project_view: Page::Project.default_view(),
            all_projects_view: Page::AllProjects.default_view(),
            timeline_strip: false,
            card_chips: default_card_chips(),
            pills: PillStyle::default(),
            features: features_all(false),
            new_project_review: UNCHOSEN_REVIEW,
        }
    }
}

impl Customization {
    /// The review mode a project this user creates starts with, as its `meta.review` (ATM-1119): the one they chose
    /// while the `reviews` feature is on, `none` while it is off.
    #[must_use]
    pub fn new_project_review(&self) -> ReviewMode {
        let reviews = self.features.iter().any(|f| f.feature == "reviews" && f.on);
        if reviews {
            self.new_project_review
        } else {
            ReviewMode::None
        }
    }

    /// Whether it may be kept: each view's tabs this atm's, each once, one at least shown; the cards' chips and the
    /// features this atm's, each once.
    ///
    /// # Errors
    /// `Invalid`, naming the view, the chips or the features and what is wrong with them.
    pub fn check(&self) -> Result<()> {
        Page::Project.check(&self.project_view, "project view")?;
        Page::AllProjects.check(&self.all_projects_view, "All Projects view")?;
        check_card_chips(&self.card_chips)?;
        check_features(&self.features)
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
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    card_chips: Option<Vec<CardChip>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pills: Option<PillStyle>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    features: Option<Vec<FeatureSwitch>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    new_project_review: Option<ReviewMode>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(CustomizationRecord, Serialize);

impl CustomizationRecord {
    /// Whether it keeps anything: a choice the user made, or a field a newer atm wrote (ATM-961: a page from before
    /// customization starts the user with everything shown only while nothing is kept).
    #[must_use]
    pub fn keeps_any(&self) -> bool {
        *self != Self::default()
    }

    /// The customization it keeps, each view made from its entries against this atm's tabs: a view not kept, or
    /// showing none of them, is its default. The cards' chips are made from its entries the same way, the defaults'
    /// when it keeps none. Features not kept are every one off for a new user (it keeps nothing), and every one on for
    /// a user who kept a customization before there were features, so nothing they see goes away.
    #[must_use]
    pub fn customization(&self) -> Customization {
        let view = |page: Page, entries: &Option<Vec<ViewTab>>| {
            entries
                .as_deref()
                .and_then(|entries| page.view_from(entries))
                .unwrap_or_else(|| page.default_view())
        };
        Customization {
            project_view: view(Page::Project, &self.project_view),
            all_projects_view: view(Page::AllProjects, &self.all_projects_view),
            timeline_strip: self
                .timeline_strip
                .unwrap_or(Customization::default().timeline_strip),
            card_chips: self
                .card_chips
                .as_deref()
                .map_or_else(default_card_chips, card_chips_from),
            pills: self.pills.unwrap_or_default(),
            features: self
                .features
                .as_deref()
                .map_or_else(|| features_all(self.keeps_any()), features_from),
            new_project_review: self.new_project_review.unwrap_or(UNCHOSEN_REVIEW),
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
            "card_chips",
            "pills",
            "features",
            "new_project_review",
        ] {
            self.layout.forget(name);
        }
        self.project_view = Some(customization.project_view.clone());
        self.all_projects_view = Some(customization.all_projects_view.clone());
        self.timeline_strip = Some(customization.timeline_strip);
        self.card_chips = Some(customization.card_chips.clone());
        self.pills = Some(customization.pills);
        // Every feature named, so one switched later reads as kept, not as a record from before it
        self.features = Some(
            FEATURES
                .iter()
                .map(|feature| FeatureSwitch {
                    feature: (*feature).to_string(),
                    on: customization
                        .features
                        .iter()
                        .any(|f| f.feature == *feature && f.on),
                })
                .collect(),
        );
        self.new_project_review = Some(customization.new_project_review);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
