//! A project's vocabularies (docs/v4/data-model.md §2–3): its statuses with their kinds, types and priorities, and the
//! lists and settings of `meta` every command checks before it does anything (sprints, releases, components, the
//! workflow), with the defaults of `crates/atm-common/schema/vocabularies.json` for what a project doesn't define.
//! As the Python atm's `common/model.py` `vocabulary()`: the same checks, in the same order, with the same messages.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::ids::valid_branch;
use crate::project_info::WorkflowType;
use crate::project_record::VocabList;
use crate::py::{capitalize, py_repr, py_repr_opt, repr_str, strip};
use crate::{Component, ProjectInfo, Release, Sprint, SprintState};

/// The vocabularies' one source, shared with the dashboard.
const VOCABULARIES_JSON: &str = include_str!("../schema/vocabularies.json");

/// What a status means: every rule acts on a status's kind, never its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Waiting to be started.
    Todo,
    /// Being worked on.
    Active,
    /// Waiting for a review's decision.
    Review,
    /// Waiting on a decision (a person's or an agent's).
    Blocked,
    /// Finished with its work done.
    Done,
    /// Finished without its work done.
    Skipped,
}

impl Kind {
    /// Every kind, in the order `vocabularies.json` lists them.
    pub const ALL: [Kind; 6] = [
        Kind::Todo,
        Kind::Active,
        Kind::Review,
        Kind::Blocked,
        Kind::Done,
        Kind::Skipped,
    ];

    /// The kind's name, as `tasks.json` and `--json` write it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Todo => "todo",
            Kind::Active => "active",
            Kind::Review => "review",
            Kind::Blocked => "blocked",
            Kind::Done => "done",
            Kind::Skipped => "skipped",
        }
    }

    /// The kind with this name, if there is one.
    #[must_use]
    pub fn parse(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.as_str() == name)
    }
}

/// Served as its name ([`Kind::as_str`]).
impl serde::Serialize for Kind {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// Read from its name; any other text is no kind.
impl<'de> Deserialize<'de> for Kind {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Kind::parse(&name).ok_or_else(|| serde::de::Error::custom(format!("{name:?} is no kind")))
    }
}

/// An entry of a vocabulary: a type or a priority.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Term {
    /// Its ID, as tasks name it.
    pub id: String,
    /// Its label: the one `meta` gives, else (none, empty, or not a text) the ID in words.
    pub label: String,
}

/// A status: a term with its kind.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Status {
    /// Its ID, as tasks name it.
    pub id: String,
    /// Its label (see [`Term::label`]).
    pub label: String,
    /// What it means.
    pub kind: Kind,
}

/// A project's vocabularies, checked: what `meta` defines, the defaults for the rest.
#[derive(Debug, Clone, PartialEq)]
pub struct Vocabulary {
    /// The statuses, in order; at least one each of the kinds todo, active and done.
    pub statuses: Vec<Status>,
    /// The task types.
    pub types: Vec<Term>,
    /// The priorities, most urgent first.
    pub priorities: Vec<Term>,
    /// The priority of a task without one (or with an unknown one); one of `priorities`.
    pub default_priority: String,
    /// The sprints, in order, each with its `state` filled in.
    pub sprints: Vec<Sprint>,
    /// The releases, in order, each with its `state` filled in.
    pub releases: Vec<Release>,
    /// How new sprints are named: `people` or `time`.
    pub sprint_names: String,
    /// The project's review mode: `blocker`, `async`, `batch` or `none`.
    pub review: String,
    /// The components, in order, each with its `paths` filled in.
    pub components: Vec<Component>,
}

struct Defaults {
    statuses: Vec<Status>,
    types: Vec<Term>,
    priorities: Vec<Term>,
    default_priority: String,
}

static DEFAULTS: LazyLock<Defaults> = LazyLock::new(|| {
    let data: Value =
        serde_json::from_str(VOCABULARIES_JSON).expect("vocabularies.json is valid JSON");
    let terms = |key: &str| -> Vec<Term> {
        data[key]
            .as_array()
            .expect("vocabularies.json lists each vocabulary")
            .iter()
            .map(|t| Term {
                id: t["id"].as_str().expect("each term has an id").to_string(),
                label: t["label"]
                    .as_str()
                    .expect("each term has a label")
                    .to_string(),
            })
            .collect()
    };
    let statuses = data["statuses"]
        .as_array()
        .expect("vocabularies.json lists the statuses")
        .iter()
        .map(|s| Status {
            id: s["id"].as_str().expect("each status has an id").to_string(),
            label: s["label"]
                .as_str()
                .expect("each status has a label")
                .to_string(),
            kind: Kind::parse(s["kind"].as_str().expect("each status has a kind"))
                .expect("each status's kind is a kind"),
        })
        .collect();
    Defaults {
        statuses,
        types: terms("types"),
        priorities: terms("priorities"),
        default_priority: data["default_priority"]
            .as_str()
            .expect("vocabularies.json has a default priority")
            .to_string(),
    }
});

/// The statuses every project has unless `meta.statuses` names its own.
#[must_use]
pub fn default_statuses() -> &'static [Status] {
    &DEFAULTS.statuses
}

const SPRINT_STATES: [&str; 3] = crate::SprintState::NAMES;
const SPRINT_NAMING: [&str; 2] = ["people", "time"];
/// The review modes (SR-3.8): a task's, a component's or the project's.
pub const REVIEW_MODES: [&str; 4] = ["blocker", "async", "batch", "none"];
const RELEASE_STATES: [&str; 3] = crate::ReleaseState::NAMES;
/// The longest sprint name, in characters.
pub const MAX_SPRINT_NAME: usize = 48;

fn fail(message: impl Into<String>) -> Error {
    Error::failed(message)
}

/// The punctuation a sprint name may have besides letters, digits and spaces (ATM-665): what names have (`Task&review
/// state machine`, `Code reviews: records and CLI`, `The atm app, continued`, a generated `Nov 20-3:05pm`), and
/// nothing a shell reads specially: no `$`, backtick, `;`, `|`, quotes, `!`, `<`, `>`, `\`, `*`, `?` or newline.
const SPRINT_NAME_PUNCTUATION: &str = "._-&,:()/+#";

/// What the loop and `sprint move --to` take as words, never a sprint's name: a sprint so named couldn't be meant.
pub const RESERVED_SPRINT_NAMES: [&str; 4] = ["backlog", "new", "active", "next"];

/// Why `name` isn't a sprint's name, or none: at most [`MAX_SPRINT_NAME`] characters, no space at either end, and
/// letters, digits, spaces and [`SPRINT_NAME_PUNCTUATION`] only (agents paste it into `--sprint '<name>'`, ATM-665).
/// The reserved words are refused where a sprint is named, not on load ([`reserved_sprint_name`]).
#[must_use]
pub fn sprint_name_problem(name: &str) -> Option<String> {
    let shown = repr_str(name);
    if name.trim().is_empty() || name != strip(name) || name.chars().count() > MAX_SPRINT_NAME {
        return Some(format!(
            "{shown} is not a sprint name (at most {MAX_SPRINT_NAME} characters, no space at either end)"
        ));
    }
    let bad: Vec<char> = name
        .chars()
        .filter(|c| !(c.is_alphanumeric() || *c == ' ' || SPRINT_NAME_PUNCTUATION.contains(*c)))
        .collect();
    if bad.is_empty() {
        return None;
    }
    // Each as Rust writes a char ('$', '`', '\'', '\n'): readable whatever it is
    let mut listed: Vec<String> = Vec::new();
    for c in bad {
        let shown = format!("{c:?}");
        if !listed.contains(&shown) {
            listed.push(shown);
        }
    }
    Some(format!(
        "{shown} is not a sprint name: {} not allowed (letters, digits, spaces and {SPRINT_NAME_PUNCTUATION})",
        listed.join(", ")
    ))
}

/// Whether `name` is one of [`RESERVED_SPRINT_NAMES`], in any case.
#[must_use]
pub fn reserved_sprint_name(name: &str) -> bool {
    RESERVED_SPRINT_NAMES
        .iter()
        .any(|r| r.eq_ignore_ascii_case(name.trim()))
}

/// The record's field `name` when the file has it but not as text.
fn not_text<'r>(layout: &'r crate::json_record::Layout, name: &str) -> Option<&'r Value> {
    layout.refused(name).filter(|value| !value.is_string())
}

/// A vocabulary's entries as `meta` lists them, each with its kind when the vocabulary has kinds.
type Entries = Vec<(Term, Option<Kind>)>;

/// The setting `key` when the settings have it but couldn't read it as what it should be (it is kept as the file has
/// it): what a check names.
fn refused<'i>(info: &'i ProjectInfo, key: &str) -> Option<&'i Value> {
    info.layout().refused(key)
}

/// The project's own `list` as terms, each with its kind when `need_kind`, or None when `meta` doesn't have it (the
/// defaults then). Checked entry by entry, as Python does, so the first problem is the one reported.
fn terms(info: &ProjectInfo, list: VocabList, need_kind: bool) -> Result<Option<Entries>> {
    let key = list.meta_key();
    let not_a_list = || fail(format!("meta.{key} must be a non-empty list"));
    let Some(items) = list.of(info) else {
        return match refused(info, key) {
            Some(_) => Err(not_a_list()),
            None => Ok(None),
        };
    };
    if items.is_empty() {
        return Err(not_a_list());
    }
    let mut seen: Vec<&str> = Vec::new();
    let mut found = Vec::new();
    for item in items {
        let (item, id) = item
            .as_ref()
            .and_then(|entry| entry.id().filter(|id| !id.is_empty()).map(|id| (entry, id)))
            .ok_or_else(|| {
                fail(format!(
                    "meta.{key}: every entry needs an \"id\" (a non-empty string)"
                ))
            })?;
        if seen.contains(&id) {
            return Err(fail(format!("meta.{key}: \"{id}\" is listed twice")));
        }
        // Agents paste these into commands (`atm task state <id> <status>`): shell-safe, as releases' and components'
        // IDs are (ATM-665)
        if !crate::ids::valid_short_id(id) {
            return Err(fail(format!(
                "meta.{key}: {} is not an ID atm takes: letters, digits, `.`, `_` and `-`, starting with a letter or digit, at most 64",
                repr_str(id)
            )));
        }
        seen.push(id);
        // A label that isn't text (a hand edit: the schema says text) is read as none, as atm doctor's check names it
        let label = item
            .label()
            .filter(|l| !l.is_empty())
            .map_or_else(|| capitalize(&id.replace('_', " ")), String::from);
        let kind = if need_kind {
            let parsed = item.kind().ok_or_else(|| {
                let kinds: Vec<&str> = Kind::ALL.iter().map(|k| k.as_str()).collect();
                fail(format!(
                    "meta.{key}: \"{id}\" has the kind {}; use one of {}",
                    py_repr_opt(item.layout().refused("kind")),
                    kinds.join(", ")
                ))
            })?;
            Some(parsed)
        } else {
            None
        };
        found.push((
            Term {
                id: id.to_string(),
                label,
            },
            kind,
        ));
    }
    Ok(Some(found))
}

fn statuses(info: &ProjectInfo) -> Result<Vec<Status>> {
    let Some(found) = terms(info, VocabList::Status, true)? else {
        return Ok(DEFAULTS.statuses.clone());
    };
    Ok(found
        .into_iter()
        .map(|(term, kind)| Status {
            id: term.id,
            label: term.label,
            kind: kind.expect("statuses are read with their kinds"),
        })
        .collect())
}

fn plain_terms(info: &ProjectInfo, list: VocabList, defaults: &[Term]) -> Result<Vec<Term>> {
    Ok(terms(info, list, false)?.map_or_else(
        || defaults.to_vec(),
        |found| found.into_iter().map(|(t, _)| t).collect(),
    ))
}

/// `meta.workflow`, when set (docs/v4/skills-and-workflows.md S-1.1): an error naming what's wrong. A setting the
/// workflow couldn't read as what it should be (kept as the file has it) is one it isn't.
///
/// # Errors
/// When the workflow's type isn't one atm knows or one of its settings isn't what it must be.
pub(crate) fn check_workflow(info: &ProjectInfo) -> Result<()> {
    let type_error = || {
        fail(format!(
            "meta.workflow.type must be one of {}",
            WorkflowType::ALL.map(WorkflowType::as_str).join(", ")
        ))
    };
    let Some(workflow) = info.workflow.as_ref() else {
        // Set, but not an object: no workflow atm can follow (`null` is none)
        return match refused(info, "workflow") {
            Some(set) if !set.is_null() => Err(type_error()),
            _ => Ok(()),
        };
    };
    if workflow.kind().is_none() {
        return Err(type_error());
    }
    let refused = |key: &str| workflow.layout().refused(key).is_some();
    let base_ok = !refused("base") && workflow.base().is_none_or(valid_branch);
    let rounds_ok = !refused("max_rounds") && workflow.max_rounds().is_none_or(|n| n > 0);
    let template_ok =
        !refused("commit_template") && workflow.commit_template().is_none_or(|t| !t.is_empty());
    let checks = [
        (
            "base",
            base_ok,
            "a branch name (letters, digits, `.`, `_`, `/`, `-`; not starting with `-`)",
        ),
        ("verify", !refused("verify"), "true or false"),
        ("max_rounds", rounds_ok, "a positive whole number"),
        (
            "commit_template",
            template_ok,
            "a message template like \"feat({id}): {name}\"",
        ),
        (
            "trailers",
            !refused("trailers"),
            "\"forbid\" or {\"require\": [\"Co-Authored-By: ...\"]}",
        ),
    ];
    for (key, valid, expected) in checks {
        if !valid {
            return Err(fail(format!("meta.workflow.{key} must be {expected}")));
        }
    }
    Ok(())
}

/// Why the entry at `at` of `meta.sprints` (kept as the file has it, `stored`) is no sprint: it has no name, or one a
/// sprint can't have.
fn no_sprint(stored: Option<&Value>, at: usize) -> Error {
    let name = stored
        .and_then(|list| list.get(at))
        .and_then(|sprint| sprint.get("id"))
        .and_then(Value::as_str)
        .filter(|id| !strip(id).is_empty());
    match name.and_then(sprint_name_problem) {
        Some(problem) => fail(format!("meta.sprints: {problem}")),
        None => fail("meta.sprints: every sprint needs an \"id\", its name (a non-empty string)"),
    }
}

fn check_sprints(info: &ProjectInfo) -> Result<Vec<Sprint>> {
    let Some(sprints) = info.sprints.as_ref() else {
        return match refused(info, "sprints") {
            Some(_) => Err(fail("meta.sprints must be a list of sprints")),
            None => Ok(Vec::new()),
        };
    };
    let mut seen: Vec<String> = Vec::new();
    let mut active: Vec<&str> = Vec::new();
    let mut checked = Vec::new();
    for (at, sprint) in sprints.iter().enumerate() {
        let Some(sprint) = sprint else {
            return Err(no_sprint(refused(info, "sprints"), at));
        };
        let name = sprint.id().as_str();
        let folded = name.to_lowercase();
        if seen.contains(&folded) {
            return Err(fail(format!(
                "meta.sprints: {} is listed twice",
                repr_str(name)
            )));
        }
        seen.push(folded);
        let layout = sprint.layout();
        if let Some(state) = layout.refused("state") {
            return Err(fail(format!(
                "meta.sprints: {} has the state {}; use one of {}",
                repr_str(name),
                py_repr(state),
                SPRINT_STATES.join(", ")
            )));
        }
        if sprint.state() == SprintState::Active {
            active.push(name);
        }
        if let Some(due) = layout.refused("due") {
            return Err(fail(format!(
                "meta.sprints: {} has the due date {}; use YYYY-MM-DD",
                repr_str(name),
                py_repr(due)
            )));
        }
        for key in ["goal", "release", "start", "end"] {
            if not_text(layout, key).is_some() {
                return Err(fail(format!(
                    "meta.sprints: {}'s {key} must be a string",
                    repr_str(name)
                )));
            }
        }
        checked.push(sprint.clone());
    }
    if active.len() > 1 {
        return Err(fail(format!(
            "meta.sprints: only one sprint can be active, but {} are",
            active.join(" and ")
        )));
    }
    Ok(checked)
}

fn check_releases(info: &ProjectInfo) -> Result<Vec<Release>> {
    let Some(releases) = info.releases.as_ref() else {
        return match refused(info, "releases") {
            Some(_) => Err(fail("meta.releases must be a list of releases")),
            None => Ok(Vec::new()),
        };
    };
    let mut seen: Vec<&str> = Vec::new();
    let mut checked = Vec::new();
    for release in releases {
        // An entry that isn't an object with an ID is no release
        let release = release.as_ref().ok_or_else(|| {
            fail("meta.releases: every release needs an \"id\" of letters, digits, \".\", \"-\" and \"_\" (at most 64)")
        })?;
        let id = release.id().as_str();
        if seen.contains(&id) {
            return Err(fail(format!(
                "meta.releases: {} is listed twice",
                repr_str(id)
            )));
        }
        seen.push(id);
        let layout = release.layout();
        if let Some(state) = layout.refused("state") {
            return Err(fail(format!(
                "meta.releases: {} has the state {}; use one of {}",
                repr_str(id),
                py_repr(state),
                RELEASE_STATES.join(", ")
            )));
        }
        if let Some(target) = layout.refused("target") {
            return Err(fail(format!(
                "meta.releases: {} has the target {}; use YYYY-MM-DD",
                repr_str(id),
                py_repr(target)
            )));
        }
        for key in ["name", "released_at"] {
            if not_text(layout, key).is_some() {
                return Err(fail(format!(
                    "meta.releases: {}'s {key} must be a string",
                    repr_str(id)
                )));
            }
        }
        checked.push(release.clone());
    }
    Ok(checked)
}

fn check_components(info: &ProjectInfo) -> Result<Vec<Component>> {
    let Some(components) = info.components.as_ref() else {
        return match refused(info, "components") {
            Some(_) => Err(fail("meta.components must be a list of components")),
            None => Ok(Vec::new()),
        };
    };
    let mut seen: Vec<&str> = Vec::new();
    let mut checked = Vec::new();
    for component in components {
        // An entry that isn't an object with an ID is no component
        let component = component.as_ref().ok_or_else(|| {
            fail("meta.components: every component needs an \"id\" of letters, digits, \".\", \"-\" and \"_\" (at most 64)")
        })?;
        let name = component.id().as_str();
        if seen.contains(&name) {
            return Err(fail(format!(
                "meta.components: {} is listed twice",
                repr_str(name)
            )));
        }
        seen.push(name);
        let layout = component.layout();
        if layout.refused("paths").is_some() || component.paths().any(str::is_empty) {
            return Err(fail(format!(
                "meta.components: {}'s paths must be a list of globs (strings)",
                repr_str(name)
            )));
        }
        let review = layout.refused("review").map(py_repr).or_else(|| {
            component
                .review()
                .filter(|review| !REVIEW_MODES.contains(review))
                .map(repr_str)
        });
        if let Some(review) = review {
            return Err(fail(format!(
                "meta.components: {} has the review {review}; use one of {}",
                repr_str(name),
                REVIEW_MODES.join(", ")
            )));
        }
        if not_text(layout, "label").is_some() {
            return Err(fail(format!(
                "meta.components: {}'s label must be a string",
                repr_str(name)
            )));
        }
        checked.push(component.clone());
    }
    Ok(checked)
}

/// One of the settings that name a choice (`sprint_names`, `review`): `given`, `default` without one.
fn check_setting(
    info: &ProjectInfo,
    (key, given): (&str, Option<&String>),
    choices: &[&str],
    default: &str,
) -> Result<String> {
    let chosen = match given {
        Some(chosen) => Some(chosen.as_str()),
        None if refused(info, key).is_some() => None,
        None => Some(default),
    };
    match chosen {
        Some(s) if choices.contains(&s) => Ok(s.to_string()),
        _ => Err(fail(format!(
            "meta.{key} must be one of {}",
            choices.join(", ")
        ))),
    }
}

/// The vocabularies a project that defines none has.
impl Default for Vocabulary {
    fn default() -> Self {
        Vocabulary::of_info(&ProjectInfo::default()).expect("the defaults work")
    }
}

impl Vocabulary {
    /// The vocabularies of a task file's document as JSON (`meta`, or none when it isn't an object), for what reads
    /// the file as it is: the migrations, the merge driver, `atm db doctor`.
    ///
    /// # Errors
    /// When `meta` defines something that can't work; the message names it.
    pub fn of_stored(document: &Value) -> Result<Vocabulary> {
        let info = document
            .get("meta")
            .filter(|meta| meta.is_object())
            .and_then(|meta| <ProjectInfo as Deserialize>::deserialize(meta).ok())
            .unwrap_or_default();
        Vocabulary::of_info(&info)
    }

    /// The vocabularies of a project's record (its settings, or none).
    ///
    /// # Errors
    /// When the settings define something that can't work; the message names it.
    pub fn of_record(record: &crate::ProjectRecord) -> Result<Vocabulary> {
        Vocabulary::of_info(record.info())
    }

    /// The vocabularies of `info` as far as they work, and what doesn't (the dashboard reads them so, T-377): each
    /// list or setting [`Vocabulary::of_info`] refuses is left out, its default used instead. Returns (the
    /// vocabularies, the problems in their words, the settings without what was left out).
    #[must_use]
    pub fn tolerant(info: &ProjectInfo) -> (Vocabulary, Vec<String>, ProjectInfo) {
        let mut usable = info.clone();
        let mut problems = Vec::new();
        loop {
            match Vocabulary::of_info(&usable) {
                Ok(vocab) => return (vocab, problems, usable),
                Err(e) => {
                    let message = e.to_string();
                    let key = message.find("meta.").map(|at| {
                        message[at + "meta.".len()..]
                            .chars()
                            .take_while(|c| c.is_alphanumeric() || *c == '_')
                            .collect::<String>()
                    });
                    problems.push(message);
                    match key.filter(|k| !k.is_empty()) {
                        Some(key) if usable.remove(&key) => {
                            if key == "priorities" {
                                // It names one of them
                                usable.remove("default_priority");
                            }
                        }
                        _ if usable.is_empty() => {
                            return (Vocabulary::default(), problems, usable);
                        }
                        // Nothing to narrow it to: the defaults
                        _ => usable = ProjectInfo::default(),
                    }
                }
            }
        }
    }

    /// The vocabularies the settings `info` define, with the defaults for the rest.
    ///
    /// # Errors
    /// When the settings define something that can't work; the message names it.
    pub fn of_info(info: &ProjectInfo) -> Result<Vocabulary> {
        let statuses = statuses(info)?;
        for kind in [Kind::Todo, Kind::Active, Kind::Done] {
            if !statuses.iter().any(|s| s.kind == kind) {
                return Err(fail(format!(
                    "meta.statuses needs at least one status of the kind {}",
                    repr_str(kind.as_str())
                )));
            }
        }
        let priorities = plain_terms(info, VocabList::Priority, &DEFAULTS.priorities)?;
        let ids: Vec<&str> = priorities.iter().map(|p| p.id.as_str()).collect();
        // Without a default: P2 if the project has it, else the middle priority (as the dashboard does)
        let fallback = if ids.contains(&DEFAULTS.default_priority.as_str()) {
            DEFAULTS.default_priority.clone()
        } else {
            ids[(ids.len() - 1) / 2].to_string()
        };
        let default_priority = match (&info.default_priority, refused(info, "default_priority")) {
            (Some(p), _) if ids.contains(&p.as_str()) => p.clone(),
            (Some(p), _) => {
                return Err(fail(format!(
                    "meta.default_priority {} is not one of meta.priorities",
                    repr_str(p)
                )));
            }
            (None, Some(other)) => {
                return Err(fail(format!(
                    "meta.default_priority {} is not one of meta.priorities",
                    py_repr(other)
                )));
            }
            (None, None) => fallback,
        };
        // meta.phases, from before sprints, isn't read: atm migrate turns it into sprints (SR-8.1, SR-8.3)
        check_workflow(info)?;
        Ok(Vocabulary {
            statuses,
            types: plain_terms(info, VocabList::Type, &DEFAULTS.types)?,
            priorities,
            default_priority,
            sprints: check_sprints(info)?,
            releases: check_releases(info)?,
            sprint_names: check_setting(
                info,
                ("sprint_names", info.sprint_names.as_ref()),
                &SPRINT_NAMING,
                "people",
            )?,
            review: check_setting(
                info,
                ("review", info.review.as_ref()),
                &REVIEW_MODES,
                "none",
            )?,
            components: check_components(info)?,
        })
    }

    /// The kind of a status, as [`Vocabulary::kind_of_name`] reads a text; any other value has none.
    #[must_use]
    pub fn kind_of(&self, status: Option<&Value>) -> Option<Kind> {
        self.kind_of_name(status?.as_str()?)
    }

    /// The kind of the status named `status`. One the project doesn't list keeps its default kind if it is a default
    /// status; any other has none.
    #[must_use]
    pub fn kind_of_name(&self, status: &str) -> Option<Kind> {
        self.statuses
            .iter()
            .chain(DEFAULTS.statuses.iter())
            .find(|s| s.id == status)
            .map(|s| s.kind)
    }

    /// A task's priority: its own when the project has it, else the default.
    #[must_use]
    pub fn priority_of(&self, task: &crate::Task) -> String {
        match task.priority() {
            Some(p) if self.priorities.iter().any(|t| t.id == p) => p.to_string(),
            _ => self.default_priority.clone(),
        }
    }

    /// The statuses of a kind, in the project's order.
    #[must_use]
    pub fn statuses_of(&self, kind: Kind) -> Vec<&str> {
        self.statuses
            .iter()
            .filter(|s| s.kind == kind)
            .map(|s| s.id.as_str())
            .collect()
    }

    /// The status a task moving to `kind` gets: `chosen` (`--status`), which must be of that kind, else the first
    /// status of that kind the project lists.
    ///
    /// # Errors
    /// A chosen status of another kind, or none the project has (exit code 2).
    pub fn status_for(&self, kind: Kind, chosen: Option<&str>) -> Result<String> {
        let options = self.statuses_of(kind);
        let Some(chosen) = chosen else {
            return Ok(options
                .first()
                .map(|s| (*s).to_string())
                .unwrap_or_default());
        };
        if options.contains(&chosen) {
            return Ok(chosen.to_string());
        }
        let what = match self.kind_of_name(chosen) {
            Some(known) => format!("its kind is {}", known.as_str()),
            None => "the project has no such status".into(),
        };
        Err(Error::Invalid(format!(
            "--status {chosen} is not one of the {} statuses ({what}); use {}",
            kind.as_str(),
            options.join(" or ")
        )))
    }
}

#[cfg(test)]
mod tests;
