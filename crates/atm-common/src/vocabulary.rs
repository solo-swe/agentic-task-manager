//! A project's vocabularies (docs/v4/data-model.md §2–3): its statuses with their kinds, types and priorities, and the
//! lists and settings of `meta` every command checks before it does anything (sprints, releases, components, the
//! workflow), with the defaults of `crates/atm-common/schema/vocabularies.json` for what a project doesn't define.
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::ids::{PriorityId, StatusId, TypeId, valid_branch};
use crate::project_info::WorkflowType;
use crate::project_record::VocabList;
use crate::quote::quoted;
use crate::{Component, ProjectInfo, Release, ReviewMode, Sprint, SprintNaming, SprintState};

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

// Its TypeScript type: its names, as it is served
const _: () = {
    #[derive(serde::Serialize, specta::Type)]
    #[serde(rename = "Kind", rename_all = "lowercase")]
    #[expect(dead_code, reason = "only its type is read, for TypeScript")]
    enum KindName {
        Todo,
        Active,
        Review,
        Blocked,
        Done,
        Skipped,
    }
    impl specta::Type for Kind {
        fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
            <KindName as specta::Type>::definition(types)
        }
    }
};

/// How far along a status's kind is (DM-3.3), in order: the one ranking, for the merge driver's choice between two
/// copies of a task and for which working copy's copy of a task the board shows (ATM-724).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Progress {
    /// To do, or a status without a kind.
    NotStarted,
    /// Active, in review or blocked.
    Underway,
    /// Done or skipped.
    Finished,
}

impl Progress {
    /// A kind's progress; a status without a kind hasn't started.
    #[must_use]
    pub fn of(kind: Option<Kind>) -> Self {
        match kind {
            Some(Kind::Active | Kind::Blocked | Kind::Review) => Self::Underway,
            Some(Kind::Done | Kind::Skipped) => Self::Finished,
            Some(Kind::Todo) | None => Self::NotStarted,
        }
    }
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

/// An entry of a vocabulary: a type (`Term<TypeId>`) or a priority (`Term<PriorityId>`); its ID as the settings list
/// it, a text, while they are read.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct Term<Id> {
    /// Its ID, as tasks name it.
    pub id: Id,
    /// Its label: the one `meta` gives, else (none, empty, or not a text) the ID in words.
    pub label: String,
}

/// A status: a term with its kind.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename = "StatusTerm")]
pub struct Status {
    /// Its ID, as tasks name it.
    pub id: StatusId,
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
    pub types: Vec<Term<TypeId>>,
    /// The priorities, most urgent first.
    pub priorities: Vec<Term<PriorityId>>,
    /// The priority of a task without one (or with an unknown one); one of `priorities`.
    pub default_priority: PriorityId,
    /// The sprints, in order, each with its `state` filled in.
    pub sprints: Vec<Sprint>,
    /// The releases, in order, each with its `state` filled in.
    pub releases: Vec<Release>,
    /// How new sprints are named.
    pub sprint_names: SprintNaming,
    /// The project's review mode.
    pub review: ReviewMode,
    /// The components, in order, each with its `paths` filled in.
    pub components: Vec<Component>,
    /// The collection whose tasks it names (ADR-019): the inbox's statuses are fixed, not meta's.
    pub collection: crate::Collection,
}

struct Defaults {
    statuses: Vec<Status>,
    types: Vec<Term<TypeId>>,
    priorities: Vec<Term<PriorityId>>,
    default_priority: PriorityId,
}

static DEFAULTS: LazyLock<Defaults> = LazyLock::new(|| {
    fn terms<Id>(data: &Value, key: &str, parse: fn(&str) -> Result<Id>) -> Vec<Term<Id>> {
        data[key]
            .as_array()
            .expect("vocabularies.json lists each vocabulary")
            .iter()
            .map(|t| Term {
                id: parse(t["id"].as_str().expect("each term has an id"))
                    .expect("each term's id is an ID"),
                label: t["label"]
                    .as_str()
                    .expect("each term has a label")
                    .to_string(),
            })
            .collect()
    }
    let data: Value =
        serde_json::from_str(VOCABULARIES_JSON).expect("vocabularies.json is valid JSON");
    let statuses = data["statuses"]
        .as_array()
        .expect("vocabularies.json lists the statuses")
        .iter()
        .map(|s| Status {
            id: StatusId::parse(s["id"].as_str().expect("each status has an id"))
                .expect("each status's id is an ID"),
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
        types: terms(&data, "types", TypeId::parse),
        priorities: terms(&data, "priorities", PriorityId::parse),
        default_priority: PriorityId::parse(
            data["default_priority"]
                .as_str()
                .expect("vocabularies.json has a default priority"),
        )
        .expect("the default priority is an ID"),
    }
});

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
    let shown = quoted(name);
    if name.trim().is_empty() || name != name.trim() || name.chars().count() > MAX_SPRINT_NAME {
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

/// A vocabulary's entries as `meta` lists them, each with its kind when the vocabulary has kinds.
type Entries = Vec<(Term<String>, Option<Kind>)>;

/// The label a term without one is shown by: its ID in words, the first letter upper case and the rest lower
/// (`in_review` is `In review`).
fn label_of(id: &str) -> String {
    let words = id.replace('_', " ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first
            .to_uppercase()
            .chain(chars.flat_map(char::to_lowercase))
            .collect()
    })
}

/// The project's own `list` as terms, each with its kind when `need_kind`, or None when `meta` doesn't have it (the
/// defaults then). Checked entry by entry, so the first problem is the one reported. An entry atm can't read was left
/// out as it was read (ATM-1191), so a list of none it can read is an empty one.
fn terms(info: &ProjectInfo, list: VocabList, need_kind: bool) -> Result<Option<Entries>> {
    let key = list.meta_key();
    let Some(items) = list.of(info) else {
        return Ok(None);
    };
    if items.is_empty() {
        return Err(fail(format!("meta.{key} must be a non-empty list")));
    }
    let no_id = || {
        fail(format!(
            "meta.{key}: every entry needs an \"id\" (a non-empty string)"
        ))
    };
    let mut seen: Vec<&str> = Vec::new();
    let mut found = Vec::new();
    for item in items {
        let Some(id) = item.id().filter(|id| !id.is_empty()) else {
            return Err(no_id());
        };
        if seen.contains(&id) {
            return Err(fail(format!("meta.{key}: \"{id}\" is listed twice")));
        }
        // Agents paste these into commands (`atm task state <id> <status>`): shell-safe, as releases' and components'
        // IDs are (ATM-665)
        if !crate::ids::valid_short_id(id) {
            return Err(fail(format!(
                "meta.{key}: {} is not an ID atm takes: letters, digits, `.`, `_` and `-`, starting with a letter or digit, at most 64",
                quoted(id)
            )));
        }
        seen.push(id);
        // A label that isn't text (a hand edit: the schema says text) is read as none, as atm doctor's check names it
        let label = item
            .label()
            .filter(|l| !l.is_empty())
            .map_or_else(|| label_of(id), String::from);
        let kind = match (need_kind, item.kind()) {
            (false, _) => None,
            (true, Some(kind)) => Some(kind),
            (true, None) => {
                let kinds: Vec<&str> = Kind::ALL.iter().map(|k| k.as_str()).collect();
                return Err(fail(format!(
                    "meta.{key}: \"{id}\" has the kind none; use one of {}",
                    kinds.join(", ")
                )));
            }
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
            id: StatusId::parse(&term.id).expect("a term's ID is checked as it is read"),
            label: term.label,
            kind: kind.expect("statuses are read with their kinds"),
        })
        .collect())
}

fn plain_terms<Id: Clone>(
    info: &ProjectInfo,
    list: VocabList,
    defaults: &[Term<Id>],
    parse: fn(&str) -> Result<Id>,
) -> Result<Vec<Term<Id>>> {
    let Some(found) = terms(info, list, false)? else {
        return Ok(defaults.to_vec());
    };
    found
        .into_iter()
        .map(|(term, _)| {
            Ok(Term {
                id: parse(&term.id)?,
                label: term.label,
            })
        })
        .collect()
}

/// The settings `usable` without the one `message` (why they don't read) names, `meta.<key>`, and with `priorities`
/// the default priority, which names one of them. A message that names none that is there leaves nothing to narrow
/// it to: the defaults, which always read, so [`Vocabulary::tolerant`] ends.
fn narrow(usable: &mut ProjectInfo, message: &str) {
    let key = message.find("meta.").map(|at| {
        message[at + "meta.".len()..]
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect::<String>()
    });
    match key.filter(|k| !k.is_empty()) {
        Some(key) if usable.remove(&key) => {
            if key == "priorities" {
                usable.remove("default_priority");
            }
        }
        _ => *usable = ProjectInfo::default(),
    }
}

/// `meta.workflow`, when set (docs/v4/skills-and-workflows.md S-1.1): an error naming what's wrong. A setting the
/// workflow couldn't read as what it should be is absent (ATM-1191).
///
/// # Errors
/// When the workflow has no type atm knows, or one of its settings isn't what it must be.
pub(crate) fn check_workflow(info: &ProjectInfo) -> Result<()> {
    let Some(workflow) = info.workflow.as_ref() else {
        return Ok(());
    };
    if workflow.kind().is_none() {
        return Err(fail(format!(
            "meta.workflow.type must be one of {}",
            WorkflowType::ALL.map(WorkflowType::as_str).join(", ")
        )));
    }
    let checks = [
        (
            "base",
            workflow
                .base()
                .is_none_or(|base| valid_branch(base.as_str())),
            crate::project_info::BASE_BRANCH_RULE,
        ),
        (
            "max_rounds",
            workflow.max_rounds().is_none_or(|n| n > 0),
            "a positive whole number",
        ),
        (
            "commit_template",
            workflow.commit_template().is_none_or(|t| !t.is_empty()),
            "a message template like \"feat({id}): {name}\"",
        ),
    ];
    match checks.into_iter().find(|(_, valid, _)| !valid) {
        Some((key, _, expected)) => Err(fail(format!("meta.workflow.{key} must be {expected}"))),
        None => Ok(()),
    }
}

/// The sprints: an entry that isn't one is left out, a field of the wrong type is absent (a state, planned).
fn check_sprints(info: &ProjectInfo) -> Result<Vec<Sprint>> {
    let Some(sprints) = info.sprints.as_ref() else {
        return Ok(Vec::new());
    };
    let mut seen: Vec<String> = Vec::new();
    let mut active: Vec<&str> = Vec::new();
    let mut checked = Vec::new();
    for sprint in sprints {
        let name = sprint.id().as_str();
        let folded = name.to_lowercase();
        if seen.contains(&folded) {
            return Err(fail(format!(
                "meta.sprints: {} is listed twice",
                quoted(name)
            )));
        }
        seen.push(folded);
        if sprint.state() == SprintState::Active {
            active.push(name);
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

/// The releases: an entry that isn't one is left out, a field of the wrong type is absent (a state, planned).
fn check_releases(info: &ProjectInfo) -> Result<Vec<Release>> {
    let Some(releases) = info.releases.as_ref() else {
        return Ok(Vec::new());
    };
    let mut seen: Vec<&str> = Vec::new();
    let mut checked = Vec::new();
    for release in releases {
        let id = release.id().as_str();
        if seen.contains(&id) {
            return Err(fail(format!(
                "meta.releases: {} is listed twice",
                quoted(id)
            )));
        }
        seen.push(id);
        checked.push(release.clone());
    }
    Ok(checked)
}

/// The components: an entry that isn't one is left out, a field of the wrong type is absent.
fn check_components(info: &ProjectInfo) -> Result<Vec<Component>> {
    let Some(components) = info.components.as_ref() else {
        return Ok(Vec::new());
    };
    let mut seen: Vec<&str> = Vec::new();
    let mut checked = Vec::new();
    for component in components {
        let name = component.id().as_str();
        if seen.contains(&name) {
            return Err(fail(format!(
                "meta.components: {} is listed twice",
                quoted(name)
            )));
        }
        seen.push(name);
        if component.paths().any(str::is_empty) {
            return Err(fail(format!(
                "meta.components: {}'s paths must be a list of globs (strings)",
                quoted(name)
            )));
        }
        checked.push(component.clone());
    }
    Ok(checked)
}

/// One of the settings that name a choice (`sprint_names`, `review`): `given`, `default` without one.
fn check_setting<T: Copy>(
    (key, given): (&'static str, Option<&String>),
    (parse, choices): (fn(&str) -> Option<T>, String),
    default: T,
) -> Result<T> {
    match given {
        Some(chosen) => {
            parse(chosen).ok_or_else(|| fail(format!("meta.{key} must be one of {choices}")))
        }
        None => Ok(default),
    }
}

/// The vocabularies a project that defines none has.
impl Default for Vocabulary {
    fn default() -> Self {
        Vocabulary::of_info(&ProjectInfo::default()).expect("the defaults work")
    }
}

impl Vocabulary {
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
                    narrow(&mut usable, &message);
                    problems.push(message);
                }
            }
        }
    }

    /// The vocabularies the settings `info` define, with the defaults for the rest. A setting atm can't read (of the wrong type, or a list's entry that isn't one) is absent (ATM-1191): the store
    /// keeps it as it is, and `atm db doctor` names it.
    ///
    /// # Errors
    /// When the settings define something that can't work; the message names it.
    pub fn of_info(info: &ProjectInfo) -> Result<Vocabulary> {
        let collection = info.collection();
        // A collection whose statuses are fixed (the inbox's) reads none from meta, and needs no active one
        let statuses = if let Some(fixed) = collection.fixed_statuses() {
            fixed
        } else {
            let statuses = statuses(info)?;
            for kind in [Kind::Todo, Kind::Active, Kind::Done] {
                if !statuses.iter().any(|s| s.kind == kind) {
                    return Err(fail(format!(
                        "meta.statuses needs at least one status of the kind {}",
                        quoted(kind.as_str())
                    )));
                }
            }
            statuses
        };
        let priorities = plain_terms(
            info,
            VocabList::Priority,
            &DEFAULTS.priorities,
            PriorityId::parse,
        )?;
        let ids: Vec<&PriorityId> = priorities.iter().map(|p| &p.id).collect();
        // Without a default: P2 if the project has it, else the middle priority (as the dashboard does)
        let fallback = if ids.contains(&&DEFAULTS.default_priority) {
            DEFAULTS.default_priority.clone()
        } else {
            ids[(ids.len() - 1) / 2].clone()
        };
        let default_priority = match &info.default_priority {
            Some(p) => match ids.iter().find(|id| id.as_str() == p.as_str()) {
                Some(id) => (*id).clone(),
                None => {
                    return Err(fail(format!(
                        "meta.default_priority {} is not one of meta.priorities",
                        quoted(p)
                    )));
                }
            },
            None => fallback,
        };
        // meta.phases, from before sprints, isn't read: atm migrate turns it into sprints (SR-8.1, SR-8.3)
        check_workflow(info)?;
        Ok(Vocabulary {
            statuses,
            types: plain_terms(info, VocabList::Type, &DEFAULTS.types, TypeId::parse)?,
            priorities,
            default_priority,
            sprints: check_sprints(info)?,
            releases: check_releases(info)?,
            sprint_names: check_setting(
                ("sprint_names", info.sprint_names.as_ref()),
                (SprintNaming::parse, SprintNaming::names()),
                SprintNaming::People,
            )?,
            review: check_setting(
                ("review", info.review.as_ref()),
                (ReviewMode::parse, ReviewMode::names()),
                // ATM-1097: an agent's work gets a code review unless the project says otherwise
                ReviewMode::Async,
            )?,
            components: check_components(info)?,
            collection,
        })
    }

    /// What applies to the tasks it is the vocabulary of: their collection's policy (ADR-019), which a rule asks
    /// rather than which collection it is.
    #[must_use]
    pub fn policy(&self) -> crate::collection::Policy {
        self.collection.policy()
    }

    /// The kind of `status`. One the project doesn't list keeps its default kind if it is a default status; any other
    /// has none.
    #[must_use]
    pub fn kind_of_status(&self, status: &StatusId) -> Option<Kind> {
        self.statuses
            .iter()
            .chain(DEFAULTS.statuses.iter())
            .find(|s| s.id == *status)
            .map(|s| s.kind)
    }

    /// A task's priority: its own when the project has it, else the default.
    #[must_use]
    pub fn priority_of(&self, task: &crate::Task) -> PriorityId {
        match task.priority() {
            Some(p) if self.priorities.iter().any(|t| t.id == *p) => p.clone(),
            _ => self.default_priority.clone(),
        }
    }

    /// The statuses of a kind, in the project's order.
    #[must_use]
    pub fn statuses_of(&self, kind: Kind) -> Vec<&StatusId> {
        self.statuses
            .iter()
            .filter(|s| s.kind == kind)
            .map(|s| &s.id)
            .collect()
    }

    /// The status a task moving to `kind` gets: `chosen` (`--status`), which must be of that kind, else the first
    /// status of that kind the project lists. `chosen` is the name as given, looked up: one that can't be an ID is no
    /// status the project has.
    ///
    /// # Errors
    /// A chosen status of another kind, or none the project has; a project with no status of that kind (exit code 2).
    pub fn status_for(&self, kind: Kind, chosen: Option<&str>) -> Result<StatusId> {
        let options = self.statuses_of(kind);
        let Some(chosen) = chosen else {
            return options.first().map(|s| (*s).clone()).ok_or_else(|| {
                Error::Invalid(format!("the project has no {} status", kind.as_str()))
            });
        };
        if let Some(found) = options.iter().find(|s| **s == chosen) {
            return Ok((*found).clone());
        }
        let known = StatusId::parse(chosen)
            .ok()
            .and_then(|s| self.kind_of_status(&s));
        let what = match known {
            Some(known) => format!("its kind is {}", known.as_str()),
            None => "the project has no such status".into(),
        };
        Err(Error::Invalid(format!(
            "--status {chosen} is not one of the {} statuses ({what}); use {}",
            kind.as_str(),
            options
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(" or ")
        )))
    }
}

#[cfg(test)]
mod tests;
