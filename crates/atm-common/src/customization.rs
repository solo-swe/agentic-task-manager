//! What a user chose of how atm shows itself to them (docs/ui-simplification-design.md §5, §6; ATM-903): which tabs
//! each view shows, in which order, which chips task cards show, in which order and how (ATM-905), and how the
//! headers' Progress and Activity pills show (ATM-906), and which features are on (ATM-964). Everyone has their own,
//! the same in the app and every browser, and none of it is in a project's files: atm keeps it per user (atm-db's
//! `CustomizationStore`).
//!
//! What is kept is a [`CustomizationRecord`] (`customization.conf`, config), read leniently: a value that isn't one
//! reads as not set, and the keys a newer atm added are written back as they were. What atm serves and takes is a [`Customization`]: each view
//! made from the record's entries against the tabs this atm has, a tab it doesn't know left out and one the record
//! lacks added, hidden, at the end; the cards' chips the same way. Every project shows the same view and the same
//! chips: a project of its own is for later.

use serde::{Deserialize, Serialize};

use crate::json_record::{lenient, lenient_list};
use crate::{ConfigEntry, ConfigValues, Error, Result, ReviewMode};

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum ChipLook {
    Text,
    Color,
}

/// A chip task cards can show, whether they show it, and how.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, specta::Type)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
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
    #[specta(optional)]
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

/// A user's customization as kept (`customization.conf`, config), each part read leniently: a value that isn't one
/// reads as not set and is written back as it was, an entry of a list that isn't one (a tab of a view, a chip) is left
/// out, and a key this atm doesn't know is written back as it was.
///
/// ```text
/// project_view.0 = kanban
/// project_view.0.shown = true
/// card_chips.0 = priority
/// card_chips.0.shown = true
/// card_chips.0.look = text
/// features.inbox = true
/// timeline_strip = false
/// pills = basic
/// new_project_review = async
/// ```
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct CustomizationRecord {
    #[serde(default, deserialize_with = "lenient_list")]
    project_view: Option<Vec<ViewTab>>,
    #[serde(default, deserialize_with = "lenient_list")]
    all_projects_view: Option<Vec<ViewTab>>,
    #[serde(default, deserialize_with = "lenient")]
    timeline_strip: Option<bool>,
    #[serde(default, deserialize_with = "lenient_list")]
    card_chips: Option<Vec<CardChip>>,
    #[serde(default, deserialize_with = "lenient")]
    pills: Option<PillStyle>,
    #[serde(default, deserialize_with = "lenient_list")]
    features: Option<Vec<FeatureSwitch>>,
    #[serde(default, deserialize_with = "lenient")]
    new_project_review: Option<ReviewMode>,
    /// The file's keys it doesn't read, as the file has them: a newer atm's, and values that aren't what they should be
    #[serde(skip)]
    unread: ConfigValues,
}

/// The record's keys in its file.
const PROJECT_VIEW: &str = "project_view";
const ALL_PROJECTS_VIEW: &str = "all_projects_view";
const TIMELINE_STRIP: &str = "timeline_strip";
const CARD_CHIPS_KEY: &str = "card_chips";
const PILLS: &str = "pills";
const FEATURES_KEY: &str = "features";
const NEW_PROJECT_REVIEW: &str = "new_project_review";
/// A list entry's keys, under it.
const SHOWN: &str = "shown";
const LOOK: &str = "look";

impl ChipLook {
    fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Color => "color",
        }
    }

    fn of_name(name: &str) -> Option<Self> {
        [Self::Text, Self::Color]
            .into_iter()
            .find(|look| look.name() == name)
    }
}

impl PillStyle {
    fn name(self) -> &'static str {
        match self {
            Self::Hidden => "hidden",
            Self::Basic => "basic",
            Self::Advanced => "advanced",
        }
    }

    fn of_name(name: &str) -> Option<Self> {
        [Self::Hidden, Self::Basic, Self::Advanced]
            .into_iter()
            .find(|style| style.name() == name)
    }
}

/// A view's tabs as config list entries, and back: an entry without a tab or a `shown` that is one left out.
fn view_of(values: &ConfigValues, key: &str) -> Option<Vec<ViewTab>> {
    let entries = values.list(key);
    (!entries.is_empty()).then(|| {
        entries
            .iter()
            .filter_map(|entry| {
                Some(ViewTab {
                    tab: entry.value.clone()?,
                    shown: entry.keys.get(SHOWN)?.parse().ok()?,
                })
            })
            .collect()
    })
}

fn view_entries(view: &[ViewTab]) -> Vec<ConfigEntry> {
    view.iter()
        .map(|tab| ConfigEntry {
            value: Some(tab.tab.clone()),
            keys: ConfigValues::default().with(SHOWN, &tab.shown.to_string()),
        })
        .collect()
}

impl CustomizationRecord {
    /// The record the config `values` hold.
    #[must_use]
    pub fn from_config(values: &ConfigValues) -> Self {
        let chips = values.list(CARD_CHIPS_KEY);
        let card_chips = (!chips.is_empty()).then(|| {
            chips
                .iter()
                .filter_map(|entry| {
                    Some(CardChip {
                        chip: entry.value.clone()?,
                        shown: entry.keys.get(SHOWN)?.parse().ok()?,
                        look: ChipLook::of_name(entry.keys.get(LOOK)?)?,
                    })
                })
                .collect()
        });
        let switches = values.section(FEATURES_KEY);
        let features = (!switches.is_empty()).then(|| {
            switches
                .keys()
                .filter_map(|feature| {
                    Some(FeatureSwitch {
                        feature: feature.to_string(),
                        on: switches.get(feature)?.parse().ok()?,
                    })
                })
                .collect()
        });
        let timeline_strip = values.get(TIMELINE_STRIP).and_then(|v| v.parse().ok());
        let pills = values.get(PILLS).and_then(PillStyle::of_name);
        let new_project_review = values.get(NEW_PROJECT_REVIEW).and_then(ReviewMode::parse);
        let project_view = view_of(values, PROJECT_VIEW);
        let all_projects_view = view_of(values, ALL_PROJECTS_VIEW);
        // What it read goes from the keys kept as they are; what it couldn't stays, to be written back
        let mut unread = values.clone();
        for (key, read) in [
            (PROJECT_VIEW, project_view.is_some()),
            (ALL_PROJECTS_VIEW, all_projects_view.is_some()),
            (CARD_CHIPS_KEY, card_chips.is_some()),
            (FEATURES_KEY, features.is_some()),
            (TIMELINE_STRIP, timeline_strip.is_some()),
            (PILLS, pills.is_some()),
            (NEW_PROJECT_REVIEW, new_project_review.is_some()),
        ] {
            if read {
                unread.clear(key);
            }
        }
        Self {
            project_view,
            all_projects_view,
            timeline_strip,
            card_chips,
            pills,
            features,
            new_project_review,
            unread,
        }
    }

    /// What `customization.json`'s text, an earlier atm's, holds as config, to move it: none when it isn't such an
    /// object.
    #[must_use]
    pub fn config_of_json(text: &str) -> Option<ConfigValues> {
        serde_json::from_str::<Self>(text)
            .ok()
            .map(|record| record.to_config())
    }

    /// Its config, as its file holds it.
    #[must_use]
    pub fn to_config(&self) -> ConfigValues {
        let mut values = self.unread.clone();
        if let Some(view) = &self.project_view {
            let _ = values.set_list(PROJECT_VIEW, &view_entries(view));
        }
        if let Some(view) = &self.all_projects_view {
            let _ = values.set_list(ALL_PROJECTS_VIEW, &view_entries(view));
        }
        if let Some(chips) = &self.card_chips {
            let entries: Vec<ConfigEntry> = chips
                .iter()
                .map(|chip| ConfigEntry {
                    value: Some(chip.chip.clone()),
                    keys: ConfigValues::default()
                        .with(SHOWN, &chip.shown.to_string())
                        .with(LOOK, chip.look.name()),
                })
                .collect();
            let _ = values.set_list(CARD_CHIPS_KEY, &entries);
        }
        if let Some(features) = &self.features {
            let mut switches = ConfigValues::default();
            for switch in features {
                let _ = switches.set(&switch.feature, &switch.on.to_string());
            }
            let _ = values.set_section(FEATURES_KEY, &switches);
        }
        let scalars = [
            (TIMELINE_STRIP, self.timeline_strip.map(|on| on.to_string())),
            (PILLS, self.pills.map(|p| p.name().to_string())),
            (
                NEW_PROJECT_REVIEW,
                self.new_project_review.map(|m| m.name().to_string()),
            ),
        ];
        for (key, value) in scalars {
            if let Some(value) = value {
                let _ = values.set(key, &value);
            }
        }
        values
    }

    /// The record the config text `text` holds: the empty one when there is none, or it isn't config (read as missing,
    /// replaced by the next change).
    #[must_use]
    pub fn of_text(text: &str) -> Self {
        Self::from_config(&ConfigValues::parse(text).unwrap_or_default())
    }

    /// Its text, as its file holds it.
    #[must_use]
    pub fn to_text(&self) -> String {
        self.to_config().to_text()
    }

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
