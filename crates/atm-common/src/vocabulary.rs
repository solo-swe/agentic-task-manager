//! A project's vocabularies (docs/v4/data-model.md §2–3): its statuses with their kinds, types and priorities, and the
//! lists and settings of `meta` every command checks before it does anything (sprints, releases, components, the
//! workflow), with the defaults of `crates/atm-common/schema/vocabularies.json` for what a project doesn't define.
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::ids::{ComponentId, PriorityId, ReleaseId, SprintId, StatusId, TypeId, valid_branch};
use crate::json_record::MalformedField;
use crate::project_info::WorkflowType;
use crate::project_record::VocabList;
use crate::quote::{quoted, quoted_value};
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
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Term<Id> {
    /// Its ID, as tasks name it.
    pub id: Id,
    /// Its label: the one `meta` gives, else (none, empty, or not a text) the ID in words.
    pub label: String,
}

/// A status: a term with its kind.
#[derive(Debug, Clone, PartialEq, Serialize)]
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

const SPRINT_STATES: [&str; 3] = crate::SprintState::NAMES;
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

/// Where in the settings a field the vocabulary can't use is ([`MalformedSetting`]).
#[derive(Debug, Clone, PartialEq)]
pub enum SettingsPlace {
    /// The settings themselves (`meta`).
    Settings,
    /// `meta.workflow`.
    Workflow,
    /// An entry of a vocabulary's list: its place in the list (from 1), and its ID when it has one atm reads.
    Term {
        /// The list.
        list: VocabList,
        /// Its place, from 1.
        at: usize,
        /// Its ID.
        id: Option<String>,
    },
    /// A sprint of `meta.sprints`.
    Sprint(SprintId),
    /// A release of `meta.releases`.
    Release(ReleaseId),
    /// A component of `meta.components`.
    Component(ComponentId),
}

/// A field of the settings that the vocabulary can't use because atm can't read it (of the wrong type, or a list's
/// entry that isn't one): [`Vocabulary::of_info`] refuses settings that hold one, and
/// [`Vocabulary::of_info_lenient`] lists it and reads on without it. `field` is as the record names it among its
/// malformed fields (a list's element, or the field whole), or the field as stored when it holds `null`.
#[derive(Debug, Clone, PartialEq)]
pub struct MalformedSetting {
    /// The record that has it.
    pub place: SettingsPlace,
    /// The field, and what it holds.
    pub field: MalformedField,
}

/// How the settings are read: strictly (atm's own read), a field the vocabulary can't use refused with the message
/// naming it; or leniently (`atm db doctor`'s), such a field listed and read as absent, an entry that isn't one left
/// out, so that what the rest means is checked.
enum Reading {
    Strict,
    Lenient(Vec<MalformedSetting>),
}

impl Reading {
    /// `fields` of `place` can't be read: refused with `refusal` when strict; listed when lenient, and the check goes
    /// on without them.
    fn unreadable(
        &mut self,
        place: &SettingsPlace,
        fields: Vec<MalformedField>,
        refusal: impl FnOnce() -> Error,
    ) -> Result<()> {
        match self {
            Self::Strict => Err(refusal()),
            Self::Lenient(found) => {
                found.extend(fields.into_iter().map(|field| MalformedSetting {
                    place: place.clone(),
                    field,
                }));
                Ok(())
            }
        }
    }

    /// The fields listed: none for a strict read, which refuses instead.
    fn into_found(self) -> Vec<MalformedSetting> {
        match self {
            Self::Strict => Vec::new(),
            Self::Lenient(found) => found,
        }
    }
}

/// The fields `name` among a record's malformed fields (`malformed`): each element of a list the record left out, or
/// the field whole; the field as stored (`held`) when it holds `null`, which a record doesn't name.
fn named(malformed: Vec<MalformedField>, name: &'static str, held: &Value) -> Vec<MalformedField> {
    let named: Vec<MalformedField> = malformed
        .into_iter()
        .filter(|field| field.name() == name)
        .collect();
    if named.is_empty() {
        vec![MalformedField::new(name, held)]
    } else {
        named
    }
}

/// The record's field `name` when the file has it but not as text.
fn not_text<'r>(layout: &'r crate::json_record::Layout, name: &str) -> Option<&'r Value> {
    layout.refused(name).filter(|value| !value.is_string())
}

/// A vocabulary's entries as `meta` lists them, each with its kind when the vocabulary has kinds.
type Entries = Vec<(Term<String>, Option<Kind>)>;

/// The setting `key` when the settings have it but couldn't read it as what it should be (it is kept as the file has
/// it): what a check names.
fn refused<'i>(info: &'i ProjectInfo, key: &str) -> Option<&'i Value> {
    info.layout().refused(key)
}

/// The settings' own malformed fields named `key` ([`named`]), `held` the setting as stored.
fn setting_fields(info: &ProjectInfo, key: &'static str, held: &Value) -> Vec<MalformedField> {
    named(info.malformed_fields(), key, held)
}

/// The list `key` of the settings as stored, when an entry of it is none (isn't what it should be): the list is kept
/// as the file has it, so its malformed elements are named whole.
fn stored_list<'i>(info: &'i ProjectInfo, key: &str) -> &'i Value {
    refused(info, key).unwrap_or(&Value::Null)
}

/// The malformed elements of the settings' list `key`, at its first entry that is none: all of them the first time
/// (`named` says whether they were), none after.
fn list_elements(info: &ProjectInfo, key: &'static str, named: &mut bool) -> Vec<MalformedField> {
    if std::mem::replace(named, true) {
        Vec::new()
    } else {
        setting_fields(info, key, stored_list(info, key))
    }
}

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
/// defaults then). Checked entry by entry, so the first problem is the one reported. Read leniently,
/// an entry atm can't read is left out, and none when none is left.
fn terms(
    info: &ProjectInfo,
    list: VocabList,
    need_kind: bool,
    reading: &mut Reading,
) -> Result<Option<Entries>> {
    let key = list.meta_key();
    let not_a_list = || fail(format!("meta.{key} must be a non-empty list"));
    let Some(items) = list.of(info) else {
        if let Some(held) = refused(info, key) {
            reading.unreadable(
                &SettingsPlace::Settings,
                setting_fields(info, key, held),
                not_a_list,
            )?;
        }
        return Ok(None);
    };
    if items.is_empty() {
        return Err(not_a_list());
    }
    let no_id = || {
        fail(format!(
            "meta.{key}: every entry needs an \"id\" (a non-empty string)"
        ))
    };
    let mut elements_named = false;
    let mut seen: Vec<&str> = Vec::new();
    let mut found = Vec::new();
    for (at, item) in items.iter().enumerate() {
        let Some(item) = item else {
            let fields = list_elements(info, key, &mut elements_named);
            reading.unreadable(&SettingsPlace::Settings, fields, no_id)?;
            continue;
        };
        let place = |id: Option<&str>| SettingsPlace::Term {
            list,
            at: at + 1,
            id: id.map(String::from),
        };
        let Some(id) = item.id().filter(|id| !id.is_empty()) else {
            // An ID atm can't read (`null` is none)
            match item.layout().refused("id").filter(|held| !held.is_null()) {
                Some(held) => {
                    reading.unreadable(
                        &place(None),
                        named(item.malformed_fields(), "id", held),
                        no_id,
                    )?;
                    continue;
                }
                None => return Err(no_id()),
            }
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
                let held = item.layout().refused("kind");
                let no_kind = || {
                    let kinds: Vec<&str> = Kind::ALL.iter().map(|k| k.as_str()).collect();
                    fail(format!(
                        "meta.{key}: \"{id}\" has the kind {}; use one of {}",
                        held.map_or_else(|| "none".to_owned(), quoted_value),
                        kinds.join(", ")
                    ))
                };
                // A kind atm can't read (`null` is none)
                match held.filter(|held| !held.is_null()) {
                    Some(held) => {
                        reading.unreadable(
                            &place(Some(id)),
                            named(item.malformed_fields(), "kind", held),
                            no_kind,
                        )?;
                        continue;
                    }
                    None => return Err(no_kind()),
                }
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
    if found.is_empty() {
        // Read leniently, every entry was one atm can't read
        return Ok(None);
    }
    Ok(Some(found))
}

fn statuses(info: &ProjectInfo, reading: &mut Reading) -> Result<Vec<Status>> {
    let Some(found) = terms(info, VocabList::Status, true, reading)? else {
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
    reading: &mut Reading,
) -> Result<Vec<Term<Id>>> {
    let Some(found) = terms(info, list, false, reading)? else {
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
/// workflow couldn't read as what it should be (kept as the file has it) is one it isn't.
///
/// # Errors
/// When the workflow's type isn't one atm knows or one of its settings isn't what it must be.
pub(crate) fn check_workflow(info: &ProjectInfo) -> Result<()> {
    workflow_checked(info, &mut Reading::Strict)
}

/// [`check_workflow`], read as `reading` says: leniently, a workflow whose type atm can't read is none.
fn workflow_checked(info: &ProjectInfo, reading: &mut Reading) -> Result<()> {
    let type_error = || {
        fail(format!(
            "meta.workflow.type must be one of {}",
            WorkflowType::ALL.map(WorkflowType::as_str).join(", ")
        ))
    };
    let Some(workflow) = info.workflow.as_ref() else {
        // Set, but not an object: no workflow atm can follow (`null` is none)
        if let Some(set) = refused(info, "workflow").filter(|set| !set.is_null()) {
            reading.unreadable(
                &SettingsPlace::Settings,
                setting_fields(info, "workflow", set),
                type_error,
            )?;
        }
        return Ok(());
    };
    let layout = workflow.layout();
    if workflow.kind().is_none() {
        // A type atm can't read (`null` is none)
        return match layout.refused("type").filter(|held| !held.is_null()) {
            Some(held) => reading.unreadable(
                &SettingsPlace::Workflow,
                named(workflow.malformed_fields(), "type", held),
                type_error,
            ),
            None => Err(type_error()),
        };
    }
    // Each setting atm can read, and what it must be
    let checks = [
        (
            "base",
            workflow
                .base()
                .is_none_or(|base| valid_branch(base.as_str())),
            crate::project_info::BASE_BRANCH_RULE,
        ),
        ("verify", true, "true or false"),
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
        (
            "trailers",
            true,
            "\"forbid\" or {\"require\": [\"Co-Authored-By: ...\"]}",
        ),
        ("shared", true, "true or false"),
        ("branches", true, "\"shared\" or \"task\""),
    ];
    for (key, valid, expected) in checks {
        let refusal = || fail(format!("meta.workflow.{key} must be {expected}"));
        if let Some(held) = layout.refused(key) {
            reading.unreadable(
                &SettingsPlace::Workflow,
                named(workflow.malformed_fields(), key, held),
                refusal,
            )?;
        } else if !valid {
            return Err(refusal());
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
        .filter(|id| !id.trim().is_empty());
    match name.and_then(sprint_name_problem) {
        Some(problem) => fail(format!("meta.sprints: {problem}")),
        None => fail("meta.sprints: every sprint needs an \"id\", its name (a non-empty string)"),
    }
}

/// The sprints, read as `reading` says: leniently, a sprint's field atm can't read is none (a state, planned).
fn check_sprints(info: &ProjectInfo, reading: &mut Reading) -> Result<Vec<Sprint>> {
    let Some(sprints) = info.sprints.as_ref() else {
        if let Some(held) = refused(info, "sprints") {
            reading.unreadable(
                &SettingsPlace::Settings,
                setting_fields(info, "sprints", held),
                || fail("meta.sprints must be a list of sprints"),
            )?;
        }
        return Ok(Vec::new());
    };
    let mut elements_named = false;
    let mut seen: Vec<String> = Vec::new();
    let mut active: Vec<&str> = Vec::new();
    let mut checked = Vec::new();
    for (at, sprint) in sprints.iter().enumerate() {
        let Some(sprint) = sprint else {
            let fields = list_elements(info, "sprints", &mut elements_named);
            reading.unreadable(&SettingsPlace::Settings, fields, || {
                no_sprint(refused(info, "sprints"), at)
            })?;
            continue;
        };
        let name = sprint.id().as_str();
        let folded = name.to_lowercase();
        if seen.contains(&folded) {
            return Err(fail(format!(
                "meta.sprints: {} is listed twice",
                quoted(name)
            )));
        }
        seen.push(folded);
        let place = SettingsPlace::Sprint(sprint.id().clone());
        let fields = |key: &'static str, held: &Value| named(sprint.malformed_fields(), key, held);
        let layout = sprint.layout();
        if let Some(state) = layout.refused("state") {
            reading.unreadable(&place, fields("state", state), || {
                fail(format!(
                    "meta.sprints: {} has the state {}; use one of {}",
                    quoted(name),
                    quoted_value(state),
                    SPRINT_STATES.join(", ")
                ))
            })?;
        }
        if sprint.state() == SprintState::Active {
            active.push(name);
        }
        if let Some(due) = layout.refused("due") {
            reading.unreadable(&place, fields("due", due), || {
                fail(format!(
                    "meta.sprints: {} has the due date {}; use YYYY-MM-DD",
                    quoted(name),
                    quoted_value(due)
                ))
            })?;
        }
        for key in ["goal", "release", "start", "end"] {
            if let Some(held) = not_text(layout, key) {
                reading.unreadable(&place, fields(key, held), || {
                    fail(format!(
                        "meta.sprints: {}'s {key} must be a string",
                        quoted(name)
                    ))
                })?;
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

/// The releases, read as `reading` says: leniently, a release's field atm can't read is none (a state, planned).
fn check_releases(info: &ProjectInfo, reading: &mut Reading) -> Result<Vec<Release>> {
    let Some(releases) = info.releases.as_ref() else {
        if let Some(held) = refused(info, "releases") {
            reading.unreadable(
                &SettingsPlace::Settings,
                setting_fields(info, "releases", held),
                || fail("meta.releases must be a list of releases"),
            )?;
        }
        return Ok(Vec::new());
    };
    let mut elements_named = false;
    let mut seen: Vec<&str> = Vec::new();
    let mut checked = Vec::new();
    for release in releases {
        // An entry that isn't an object with an ID is no release
        let Some(release) = release else {
            let fields = list_elements(info, "releases", &mut elements_named);
            reading.unreadable(&SettingsPlace::Settings, fields, || {
                fail("meta.releases: every release needs an \"id\" of letters, digits, \".\", \"-\" and \"_\" (at most 64)")
            })?;
            continue;
        };
        let id = release.id().as_str();
        if seen.contains(&id) {
            return Err(fail(format!(
                "meta.releases: {} is listed twice",
                quoted(id)
            )));
        }
        seen.push(id);
        let place = SettingsPlace::Release(release.id().clone());
        let fields = |key: &'static str, held: &Value| named(release.malformed_fields(), key, held);
        let layout = release.layout();
        if let Some(state) = layout.refused("state") {
            reading.unreadable(&place, fields("state", state), || {
                fail(format!(
                    "meta.releases: {} has the state {}; use one of {}",
                    quoted(id),
                    quoted_value(state),
                    RELEASE_STATES.join(", ")
                ))
            })?;
        }
        if let Some(target) = layout.refused("target") {
            reading.unreadable(&place, fields("target", target), || {
                fail(format!(
                    "meta.releases: {} has the target {}; use YYYY-MM-DD",
                    quoted(id),
                    quoted_value(target)
                ))
            })?;
        }
        for key in ["name", "released_at"] {
            if let Some(held) = not_text(layout, key) {
                reading.unreadable(&place, fields(key, held), || {
                    fail(format!(
                        "meta.releases: {}'s {key} must be a string",
                        quoted(id)
                    ))
                })?;
            }
        }
        checked.push(release.clone());
    }
    Ok(checked)
}

/// The components, read as `reading` says: leniently, a component's field atm can't read is none.
fn check_components(info: &ProjectInfo, reading: &mut Reading) -> Result<Vec<Component>> {
    let Some(components) = info.components.as_ref() else {
        if let Some(held) = refused(info, "components") {
            reading.unreadable(
                &SettingsPlace::Settings,
                setting_fields(info, "components", held),
                || fail("meta.components must be a list of components"),
            )?;
        }
        return Ok(Vec::new());
    };
    let mut elements_named = false;
    let mut seen: Vec<&str> = Vec::new();
    let mut checked = Vec::new();
    for component in components {
        // An entry that isn't an object with an ID is no component
        let Some(component) = component else {
            let fields = list_elements(info, "components", &mut elements_named);
            reading.unreadable(&SettingsPlace::Settings, fields, || {
                fail("meta.components: every component needs an \"id\" of letters, digits, \".\", \"-\" and \"_\" (at most 64)")
            })?;
            continue;
        };
        let name = component.id().as_str();
        if seen.contains(&name) {
            return Err(fail(format!(
                "meta.components: {} is listed twice",
                quoted(name)
            )));
        }
        seen.push(name);
        let place = SettingsPlace::Component(component.id().clone());
        let fields =
            |key: &'static str, held: &Value| named(component.malformed_fields(), key, held);
        let layout = component.layout();
        let paths_error = || {
            fail(format!(
                "meta.components: {}'s paths must be a list of globs (strings)",
                quoted(name)
            ))
        };
        if let Some(held) = layout.refused("paths") {
            reading.unreadable(&place, fields("paths", held), paths_error)?;
        } else if component.paths().any(str::is_empty) {
            return Err(paths_error());
        }
        // A review mode atm doesn't know is refused as it is read
        if let Some(held) = layout.refused("review") {
            reading.unreadable(&place, fields("review", held), || {
                fail(format!(
                    "meta.components: {} has the review {}; use one of {}",
                    quoted(name),
                    quoted_value(held),
                    ReviewMode::names()
                ))
            })?;
        }
        if let Some(held) = not_text(layout, "label") {
            reading.unreadable(&place, fields("label", held), || {
                fail(format!(
                    "meta.components: {}'s label must be a string",
                    quoted(name)
                ))
            })?;
        }
        checked.push(component.clone());
    }
    Ok(checked)
}

/// One of the settings that name a choice (`sprint_names`, `review`): `given`, `default` without one (or, read
/// leniently, with one atm can't read).
fn check_setting<T: Copy>(
    info: &ProjectInfo,
    (key, given): (&'static str, Option<&String>),
    (parse, choices): (fn(&str) -> Option<T>, String),
    default: T,
    reading: &mut Reading,
) -> Result<T> {
    let not_a_choice = || fail(format!("meta.{key} must be one of {choices}"));
    match (given, refused(info, key)) {
        (Some(chosen), _) => parse(chosen).ok_or_else(not_a_choice),
        (None, Some(held)) => {
            reading.unreadable(
                &SettingsPlace::Settings,
                setting_fields(info, key, held),
                not_a_choice,
            )?;
            Ok(default)
        }
        (None, None) => Ok(default),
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
    /// the file as it is: the migrations and the merge driver.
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
                    narrow(&mut usable, &message);
                    problems.push(message);
                }
            }
        }
    }

    /// The vocabularies the settings `info` define, with the defaults for the rest.
    ///
    /// # Errors
    /// When the settings define something that can't work; the message names it.
    pub fn of_info(info: &ProjectInfo) -> Result<Vocabulary> {
        Vocabulary::read(info, &mut Reading::Strict)
    }

    /// The vocabularies the settings `info` define as `atm db doctor` checks them, and the fields it read as absent:
    /// a field the vocabulary can't use because atm can't read it (of the wrong type, or a list's entry that isn't
    /// one) is listed and read as absent (an entry left out), where [`Vocabulary::of_info`] refuses it; what the rest
    /// means is checked as `of_info` checks it, and refused with its message (a list empty, an ID listed twice, a
    /// status kind missing, a choice that isn't one, …). The fields listed are those found before such a refusal.
    pub fn of_info_lenient(info: &ProjectInfo) -> (Result<Vocabulary>, Vec<MalformedSetting>) {
        let mut reading = Reading::Lenient(Vec::new());
        let vocabulary = Vocabulary::read(info, &mut reading);
        (vocabulary, reading.into_found())
    }

    /// The vocabularies the settings `info` define, read as `reading` says.
    fn read(info: &ProjectInfo, reading: &mut Reading) -> Result<Vocabulary> {
        let collection = info.collection();
        // A collection whose statuses are fixed (the inbox's) reads none from meta, and needs no active one
        let statuses = if let Some(fixed) = collection.fixed_statuses() {
            fixed
        } else {
            let statuses = statuses(info, reading)?;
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
            reading,
        )?;
        let ids: Vec<&PriorityId> = priorities.iter().map(|p| &p.id).collect();
        // Without a default: P2 if the project has it, else the middle priority (as the dashboard does)
        let fallback = if ids.contains(&&DEFAULTS.default_priority) {
            DEFAULTS.default_priority.clone()
        } else {
            ids[(ids.len() - 1) / 2].clone()
        };
        let not_a_priority = |shown: String| {
            fail(format!(
                "meta.default_priority {shown} is not one of meta.priorities"
            ))
        };
        let default_priority = match (&info.default_priority, refused(info, "default_priority")) {
            (Some(p), _) => match ids.iter().find(|id| id.as_str() == p.as_str()) {
                Some(id) => (*id).clone(),
                None => return Err(not_a_priority(quoted(p))),
            },
            (None, Some(other)) => {
                reading.unreadable(
                    &SettingsPlace::Settings,
                    setting_fields(info, "default_priority", other),
                    || not_a_priority(quoted_value(other)),
                )?;
                fallback
            }
            (None, None) => fallback,
        };
        // meta.phases, from before sprints, isn't read: atm migrate turns it into sprints (SR-8.1, SR-8.3)
        workflow_checked(info, reading)?;
        Ok(Vocabulary {
            statuses,
            types: plain_terms(
                info,
                VocabList::Type,
                &DEFAULTS.types,
                TypeId::parse,
                reading,
            )?,
            priorities,
            default_priority,
            sprints: check_sprints(info, reading)?,
            releases: check_releases(info, reading)?,
            sprint_names: check_setting(
                info,
                ("sprint_names", info.sprint_names.as_ref()),
                (SprintNaming::parse, SprintNaming::names()),
                SprintNaming::People,
                reading,
            )?,
            review: check_setting(
                info,
                ("review", info.review.as_ref()),
                (ReviewMode::parse, ReviewMode::names()),
                // ATM-1097: an agent's work gets a code review unless the project says otherwise
                ReviewMode::Async,
                reading,
            )?,
            components: check_components(info, reading)?,
            collection,
        })
    }

    /// What applies to the tasks it is the vocabulary of: their collection's policy (ADR-019), which a rule asks
    /// rather than which collection it is.
    #[must_use]
    pub fn policy(&self) -> crate::collection::Policy {
        self.collection.policy()
    }

    /// The kind of a stored status, as [`Vocabulary::kind_of_status`] reads it; any value that isn't a status ID has
    /// none.
    #[must_use]
    pub fn kind_of(&self, status: Option<&Value>) -> Option<Kind> {
        self.kind_of_status(&StatusId::parse(status?.as_str()?).ok()?)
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
