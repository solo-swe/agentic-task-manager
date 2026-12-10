//! A project's vocabularies (docs/v4/data-model.md §2–3): its statuses with their kinds, types and priorities, and the
//! lists and settings of `meta` every command checks before it does anything (sprints, releases, components, the
//! workflow), with the defaults of `crates/atm-common/schema/vocabularies.json` for what a project doesn't define.
//! As the Python atm's `common/model.py` `vocabulary()`: the same checks, in the same order, with the same messages.

use std::sync::LazyLock;

use serde::Serialize;
use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::ids::{valid_branch, valid_short_id};
use crate::py::{capitalize, py_repr, py_repr_opt, repr_str, strip};
use crate::{Component, Release, Sprint};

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

/// The workflows a project can follow: commits straight to the base branch, or through pull requests.
pub const WORKFLOW_TYPES: [&str; 2] = ["direct", "pull-request"];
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

fn one_of(value: &Value, choices: &[&str]) -> bool {
    value.as_str().is_some_and(|s| choices.contains(&s))
}

/// `YYYY-MM-DD`, digits and dashes only (not a check of the calendar).
/// Whether the value is a date, `YYYY-MM-DD`.
#[must_use]
pub fn is_date(value: &Value) -> bool {
    value.as_str().is_some_and(|s| {
        let bytes = s.as_bytes();
        bytes.len() == 10
            && bytes.iter().enumerate().all(|(i, b)| {
                if i == 4 || i == 7 {
                    *b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            })
    })
}

/// A vocabulary's entries as `meta` lists them, each with its kind when the vocabulary has kinds.
type Entries = Vec<(Term, Option<Kind>)>;

/// One of a workflow's settings: its key, the check its value passes, and what the error says it must be.
type WorkflowCheck = (&'static str, fn(&Value) -> bool, &'static str);

/// `meta[key]` as a list of terms, each with its kind when `need_kind`, or None when `meta` doesn't have it (the
/// defaults then). Checked entry by entry, as Python does, so the first problem is the one reported.
fn terms(meta: &Map<String, Value>, key: &str, need_kind: bool) -> Result<Option<Entries>> {
    let Some(value) = meta.get(key) else {
        return Ok(None);
    };
    let items = value
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or_else(|| fail(format!("meta.{key} must be a non-empty list")))?;
    let mut seen: Vec<&str> = Vec::new();
    let mut found = Vec::new();
    for item in items {
        let id = item
            .as_object()
            .and_then(|o| o.get("id"))
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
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
            .get("label")
            .and_then(Value::as_str)
            .filter(|l| !l.is_empty())
            .map_or_else(|| capitalize(&id.replace('_', " ")), String::from);
        let kind = if need_kind {
            let given = item.get("kind");
            let parsed = given
                .and_then(Value::as_str)
                .and_then(Kind::parse)
                .ok_or_else(|| {
                    let kinds: Vec<&str> = Kind::ALL.iter().map(|k| k.as_str()).collect();
                    fail(format!(
                        "meta.{key}: \"{id}\" has the kind {}; use one of {}",
                        py_repr_opt(given),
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

fn statuses(meta: &Map<String, Value>) -> Result<Vec<Status>> {
    let Some(found) = terms(meta, "statuses", true)? else {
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

fn plain_terms(meta: &Map<String, Value>, key: &str, defaults: &[Term]) -> Result<Vec<Term>> {
    Ok(terms(meta, key, false)?.map_or_else(
        || defaults.to_vec(),
        |found| found.into_iter().map(|(t, _)| t).collect(),
    ))
}

/// `meta.workflow`, when set (docs/v4/skills-and-workflows.md S-1.1): an error naming what's wrong.
///
/// # Errors
/// When the workflow's type isn't one atm knows or one of its settings isn't what it must be.
pub fn check_workflow(workflow: Option<&Value>) -> Result<()> {
    let Some(workflow) = workflow.filter(|w| !w.is_null()) else {
        return Ok(());
    };
    let Some(w) = workflow
        .as_object()
        .filter(|w| w.get("type").is_some_and(|t| one_of(t, &WORKFLOW_TYPES)))
    else {
        return Err(fail(format!(
            "meta.workflow.type must be one of {}",
            WORKFLOW_TYPES.join(", ")
        )));
    };
    let checks: [WorkflowCheck; 5] = [
        (
            "base",
            |v| v.as_str().is_some_and(valid_branch),
            "a branch name (letters, digits, `.`, `_`, `/`, `-`; not starting with `-`)",
        ),
        ("verify", Value::is_boolean, "true or false"),
        (
            "max_rounds",
            |v| v.as_u64().is_some_and(|n| n > 0),
            "a positive whole number",
        ),
        (
            "commit_template",
            |v| v.as_str().is_some_and(|s| !s.is_empty()),
            "a message template like \"feat({id}): {name}\"",
        ),
        (
            "trailers",
            |v| {
                v.as_str() == Some("forbid")
                    || v.get("require")
                        .and_then(Value::as_array)
                        .is_some_and(|r| r.iter().all(Value::is_string))
            },
            "\"forbid\" or {\"require\": [\"Co-Authored-By: ...\"]}",
        ),
    ];
    for (key, valid, expected) in checks {
        if w.get(key).is_some_and(|v| !valid(v)) {
            return Err(fail(format!("meta.workflow.{key} must be {expected}")));
        }
    }
    Ok(())
}

/// The project's workflow (`meta.workflow`) with its defaults filled in (verify, max rounds, the commit template,
/// first, as the Python atm merges them), or none when it has none.
///
/// # Errors
/// When the workflow is set but isn't one atm can follow.
pub fn workflow_of(meta: &Map<String, Value>) -> Result<Option<Map<String, Value>>> {
    let Some(workflow) = meta.get("workflow").filter(|w| !w.is_null()) else {
        return Ok(None);
    };
    check_workflow(Some(workflow))?;
    let mut filled = Map::new();
    filled.insert("verify".into(), Value::Bool(true));
    filled.insert("max_rounds".into(), Value::from(3));
    filled.insert(
        "commit_template".into(),
        Value::String("feat({id}): {name}".into()),
    );
    for (key, value) in workflow.as_object().into_iter().flatten() {
        filled.insert(key.clone(), value.clone());
    }
    Ok(Some(filled))
}

fn check_sprints(meta: &Map<String, Value>) -> Result<Vec<Sprint>> {
    let Some(value) = meta.get("sprints") else {
        return Ok(Vec::new());
    };
    let sprints = value
        .as_array()
        .ok_or_else(|| fail("meta.sprints must be a list of sprints"))?;
    let mut seen: Vec<String> = Vec::new();
    let mut active: Vec<&str> = Vec::new();
    let mut checked = Vec::new();
    for sprint in sprints {
        let (s, name) = sprint
            .as_object()
            .and_then(|s| {
                s.get("id")
                    .and_then(Value::as_str)
                    .filter(|id| !strip(id).is_empty())
                    .map(|id| (s, id))
            })
            .ok_or_else(|| {
                fail("meta.sprints: every sprint needs an \"id\", its name (a non-empty string)")
            })?;
        if let Some(problem) = sprint_name_problem(name) {
            return Err(fail(format!("meta.sprints: {problem}")));
        }
        let folded = name.to_lowercase();
        if seen.contains(&folded) {
            return Err(fail(format!(
                "meta.sprints: {} is listed twice",
                repr_str(name)
            )));
        }
        seen.push(folded);
        let state = s
            .get("state")
            .cloned()
            .unwrap_or_else(|| Value::String("planned".into()));
        if !one_of(&state, &SPRINT_STATES) {
            return Err(fail(format!(
                "meta.sprints: {} has the state {}; use one of {}",
                repr_str(name),
                py_repr(&state),
                SPRINT_STATES.join(", ")
            )));
        }
        if state == "active" {
            active.push(name);
        }
        if let Some(due) = s.get("due").filter(|d| !is_date(d)) {
            return Err(fail(format!(
                "meta.sprints: {} has the due date {}; use YYYY-MM-DD",
                repr_str(name),
                py_repr(due)
            )));
        }
        for key in ["goal", "release", "start", "end"] {
            if s.get(key).is_some_and(|v| !v.is_string()) {
                return Err(fail(format!(
                    "meta.sprints: {}'s {key} must be a string",
                    repr_str(name)
                )));
            }
        }
        checked.push(
            Sprint::checked(s.clone())
                .map_err(|e| fail(format!("meta.sprints: {}: {e}", repr_str(name))))?,
        );
    }
    if active.len() > 1 {
        return Err(fail(format!(
            "meta.sprints: only one sprint can be active, but {} are",
            active.join(" and ")
        )));
    }
    Ok(checked)
}

fn check_releases(meta: &Map<String, Value>) -> Result<Vec<Release>> {
    let Some(value) = meta.get("releases") else {
        return Ok(Vec::new());
    };
    let releases = value
        .as_array()
        .ok_or_else(|| fail("meta.releases must be a list of releases"))?;
    let mut seen: Vec<&str> = Vec::new();
    let mut checked = Vec::new();
    for release in releases {
        let (r, id) = release
            .as_object()
            .and_then(|r| r.get("id").and_then(Value::as_str).filter(|id| valid_short_id(id)).map(|id| (r, id)))
            .ok_or_else(|| {
                fail("meta.releases: every release needs an \"id\" of letters, digits, \".\", \"-\" and \"_\" (at most 64)")
            })?;
        if seen.contains(&id) {
            return Err(fail(format!(
                "meta.releases: {} is listed twice",
                repr_str(id)
            )));
        }
        seen.push(id);
        let state = r
            .get("state")
            .cloned()
            .unwrap_or_else(|| Value::String("planned".into()));
        if !one_of(&state, &RELEASE_STATES) {
            return Err(fail(format!(
                "meta.releases: {} has the state {}; use one of {}",
                repr_str(id),
                py_repr(&state),
                RELEASE_STATES.join(", ")
            )));
        }
        if let Some(target) = r.get("target").filter(|t| !is_date(t)) {
            return Err(fail(format!(
                "meta.releases: {} has the target {}; use YYYY-MM-DD",
                repr_str(id),
                py_repr(target)
            )));
        }
        for key in ["name", "released_at"] {
            if r.get(key).is_some_and(|v| !v.is_string()) {
                return Err(fail(format!(
                    "meta.releases: {}'s {key} must be a string",
                    repr_str(id)
                )));
            }
        }
        checked.push(
            Release::checked(r.clone())
                .map_err(|e| fail(format!("meta.releases: {}: {e}", repr_str(id))))?,
        );
    }
    Ok(checked)
}

fn check_components(meta: &Map<String, Value>) -> Result<Vec<Component>> {
    let Some(value) = meta.get("components") else {
        return Ok(Vec::new());
    };
    let components = value
        .as_array()
        .ok_or_else(|| fail("meta.components must be a list of components"))?;
    let mut seen: Vec<&str> = Vec::new();
    let mut checked = Vec::new();
    for component in components {
        let (c, name) = component
            .as_object()
            .and_then(|c| c.get("id").and_then(Value::as_str).filter(|id| valid_short_id(id)).map(|id| (c, id)))
            .ok_or_else(|| {
                fail("meta.components: every component needs an \"id\" of letters, digits, \".\", \"-\" and \"_\" (at most 64)")
            })?;
        if seen.contains(&name) {
            return Err(fail(format!(
                "meta.components: {} is listed twice",
                repr_str(name)
            )));
        }
        seen.push(name);
        let paths_ok = c.get("paths").is_none_or(|p| {
            p.as_array().is_some_and(|paths| {
                paths
                    .iter()
                    .all(|p| p.as_str().is_some_and(|s| !s.is_empty()))
            })
        });
        if !paths_ok {
            return Err(fail(format!(
                "meta.components: {}'s paths must be a list of globs (strings)",
                repr_str(name)
            )));
        }
        if let Some(review) = c.get("review").filter(|r| !one_of(r, &REVIEW_MODES)) {
            return Err(fail(format!(
                "meta.components: {} has the review {}; use one of {}",
                repr_str(name),
                py_repr(review),
                REVIEW_MODES.join(", ")
            )));
        }
        if c.get("label").is_some_and(|l| !l.is_string()) {
            return Err(fail(format!(
                "meta.components: {}'s label must be a string",
                repr_str(name)
            )));
        }
        checked.push(
            Component::checked(c.clone())
                .map_err(|e| fail(format!("meta.components: {}: {e}", repr_str(name))))?,
        );
    }
    Ok(checked)
}

fn check_setting(
    meta: &Map<String, Value>,
    key: &str,
    choices: &[&str],
    default: &str,
) -> Result<String> {
    let value = meta
        .get(key)
        .cloned()
        .unwrap_or_else(|| Value::String(default.into()));
    match value.as_str() {
        Some(s) if choices.contains(&s) => Ok(s.to_string()),
        _ => Err(fail(format!(
            "meta.{key} must be one of {}",
            choices.join(", ")
        ))),
    }
}

impl Vocabulary {
    /// The vocabularies of a task file's document (`meta`, or none when it isn't an object).
    ///
    /// # Errors
    /// When `meta` defines something that can't work; the message names it.
    pub fn of_stored(document: &Value) -> Result<Vocabulary> {
        let empty = Map::new();
        Vocabulary::of_meta(
            document
                .get("meta")
                .and_then(Value::as_object)
                .unwrap_or(&empty),
        )
    }

    /// The vocabularies of a project's record (its settings, or none).
    ///
    /// # Errors
    /// When the settings define something that can't work; the message names it.
    pub fn of_record(record: &crate::ProjectRecord) -> Result<Vocabulary> {
        let empty = Map::new();
        Vocabulary::of_meta(record.meta().unwrap_or(&empty))
    }

    /// The vocabularies of `meta` as far as they work, and what doesn't (the dashboard reads them so, T-377): each
    /// list or setting [`Vocabulary::of_meta`] refuses is left out, its default used instead. Returns (the
    /// vocabularies, the problems in their words, the meta without what was left out).
    ///
    /// # Panics
    /// Never: an empty `meta` is the defaults, which always work.
    #[must_use]
    pub fn tolerant(meta: Option<&Value>) -> (Vocabulary, Vec<String>, Map<String, Value>) {
        let mut usable = meta.and_then(Value::as_object).cloned().unwrap_or_default();
        let mut problems = Vec::new();
        loop {
            match Vocabulary::of_meta(&usable) {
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
                    match key.filter(|k| !k.is_empty() && usable.contains_key(k)) {
                        Some(key) => {
                            usable.shift_remove(&key);
                            if key == "priorities" {
                                // It names one of them
                                usable.shift_remove("default_priority");
                            }
                        }
                        None if usable.is_empty() => {
                            return (
                                Vocabulary::of_meta(&Map::new()).expect("the defaults work"),
                                problems,
                                usable,
                            );
                        }
                        // Nothing to narrow it to: the defaults
                        None => usable = Map::new(),
                    }
                }
            }
        }
    }

    /// The vocabularies `meta` defines, with the defaults for the rest.
    ///
    /// # Errors
    /// When `meta` defines something that can't work; the message names it.
    pub fn of_meta(meta: &Map<String, Value>) -> Result<Vocabulary> {
        let statuses = statuses(meta)?;
        for kind in [Kind::Todo, Kind::Active, Kind::Done] {
            if !statuses.iter().any(|s| s.kind == kind) {
                return Err(fail(format!(
                    "meta.statuses needs at least one status of the kind {}",
                    repr_str(kind.as_str())
                )));
            }
        }
        let priorities = plain_terms(meta, "priorities", &DEFAULTS.priorities)?;
        let ids: Vec<&str> = priorities.iter().map(|p| p.id.as_str()).collect();
        // Without a default: P2 if the project has it, else the middle priority (as the dashboard does)
        let fallback = if ids.contains(&DEFAULTS.default_priority.as_str()) {
            DEFAULTS.default_priority.clone()
        } else {
            ids[(ids.len() - 1) / 2].to_string()
        };
        let default_priority = match meta.get("default_priority") {
            None => fallback,
            Some(Value::String(p)) if ids.contains(&p.as_str()) => p.clone(),
            Some(other) => {
                return Err(fail(format!(
                    "meta.default_priority {} is not one of meta.priorities",
                    py_repr(other)
                )));
            }
        };
        // meta.phases, from before sprints, isn't read: atm migrate turns it into sprints (SR-8.1, SR-8.3)
        check_workflow(meta.get("workflow"))?;
        Ok(Vocabulary {
            statuses,
            types: plain_terms(meta, "types", &DEFAULTS.types)?,
            priorities,
            default_priority,
            sprints: check_sprints(meta)?,
            releases: check_releases(meta)?,
            sprint_names: check_setting(meta, "sprint_names", &SPRINT_NAMING, "people")?,
            review: check_setting(meta, "review", &REVIEW_MODES, "none")?,
            components: check_components(meta)?,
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
        match task.get("priority").and_then(Value::as_str) {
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
