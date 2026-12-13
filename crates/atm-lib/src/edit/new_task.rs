//! A new task as `atm task add` is given it: from its options, or an entry of a file of new tasks (`--json-file`), read
//! with serde. Each field is what the task will have, typed; what the project knows (its types, priorities, sprints,
//! releases, components) is checked as the task is added ([`super::add_new_tasks`]). An entry's field of the wrong
//! type, or a value that can't be one (a review mode that isn't one, a label or a file a task can't have), is refused,
//! saying which and why (`files 5: expected a text`); a field atm doesn't know (an old `phase`) is ignored.

use std::fmt;

use atm_common::quote::{quoted, quoted_value};
use atm_common::{
    Collaborator, ComponentId, Error, Label, PriorityId, ProjectPath, ReleaseId, ReviewMode,
    SprintId, TypeId,
};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// A review mode as given (`--review`, `atm task edit --review`, a new task's `review`).
///
/// # Errors
/// One that isn't a review mode (exit code 2).
pub fn review_mode(given: &str) -> atm_common::Result<ReviewMode> {
    ReviewMode::parse(given).ok_or_else(|| {
        Error::Invalid(format!(
            "review {}: use one of {}",
            quoted(given),
            ReviewMode::names()
        ))
    })
}

/// Who the work is done together with, as given (`--with`, a new task's `with`): `user` for now (SR-6.5).
///
/// # Errors
/// Anyone else (exit code 2).
pub fn collaborator(given: &str) -> atm_common::Result<Collaborator> {
    Collaborator::parse(given).ok_or_else(|| {
        Error::Invalid(format!(
            "with {}: use user (work done together with the user)",
            quoted(given)
        ))
    })
}

/// How a new task of a batch names another (a dependency, a related task). As text: a task of the project (its key,
/// ID, alias or UUID; an archived one too), another project's (`<project id>:<UUID>`), or a placeholder of the batch,
/// resolved once the batch's IDs are known. As another JSON value (`1`, `true`): only a placeholder of the batch,
/// which a file of new tasks may name its entries by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchReference {
    Text(String),
    /// A placeholder that isn't text, as its JSON (`1`, `true`, `null`).
    Other(String),
}

impl BatchReference {
    /// Its text, when it is text.
    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Other(_) => None,
        }
    }
}

impl fmt::Display for BatchReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) | Self::Other(text) => f.write_str(text),
        }
    }
}

impl From<&Value> for BatchReference {
    fn from(value: &Value) -> Self {
        match value {
            Value::String(text) => Self::Text(text.clone()),
            other => Self::Other(other.to_string()),
        }
    }
}

impl<'de> Deserialize<'de> for BatchReference {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self::from(&Value::deserialize(deserializer)?))
    }
}

/// The components a new task gets: those its files are in (`--components auto`), or the ones listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComponentChoice {
    Auto,
    Listed(Vec<ComponentId>),
}

impl Default for ComponentChoice {
    fn default() -> Self {
        Self::Listed(Vec::new())
    }
}

/// A new task, as given: none of it checked against the project yet. What isn't given is `None` or empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct NewTask {
    /// What the batch calls it (`id` in a file of new tasks): the others' dependencies and related tasks may name it
    /// so. It gets an ID of the project's.
    #[serde(rename = "id")]
    pub placeholder: Option<BatchReference>,
    /// Required, not empty.
    #[serde(deserialize_with = "name")]
    pub name: Option<String>,
    /// Required, one of the project's types.
    #[serde(rename = "type", deserialize_with = "task_type")]
    pub task_type: Option<TypeId>,
    #[serde(deserialize_with = "priority")]
    pub priority: Option<PriorityId>,
    #[serde(deserialize_with = "description")]
    pub description: Option<String>,
    #[serde(deserialize_with = "labels")]
    pub labels: Vec<Label>,
    /// The requirements it meets, as written (references to a document, or words).
    #[serde(deserialize_with = "requirements")]
    pub requirements: Vec<String>,
    /// The use cases it serves, as written.
    #[serde(deserialize_with = "use_cases")]
    pub use_cases: Vec<String>,
    #[serde(deserialize_with = "files")]
    pub files: Vec<ProjectPath>,
    #[serde(deserialize_with = "dependencies")]
    pub dependencies: Vec<BatchReference>,
    #[serde(deserialize_with = "related")]
    pub related: Vec<BatchReference>,
    #[serde(deserialize_with = "sprint")]
    pub sprint: Option<SprintId>,
    #[serde(deserialize_with = "release")]
    pub release: Option<ReleaseId>,
    #[serde(deserialize_with = "components")]
    pub components: ComponentChoice,
    /// How it is reviewed, one of the review modes.
    #[serde(deserialize_with = "review")]
    pub review: Option<ReviewMode>,
    /// Who it is done together with: `user`.
    #[serde(deserialize_with = "with")]
    pub with: Option<Collaborator>,
}

/// A field's text: none for null, else a text (`<field> <value>: expected a text`).
fn text<'de, D: Deserializer<'de>>(
    deserializer: D,
    field: &str,
) -> Result<Option<String>, D::Error> {
    match Value::deserialize(deserializer)? {
        Value::Null => Ok(None),
        Value::String(text) => Ok(Some(text)),
        other => Err(D::Error::custom(format!(
            "{field} {}: expected a text",
            quoted_value(&other)
        ))),
    }
}

/// A field's list's elements: none given for null or another empty value (`""`, `[]`, `false`), else a list
/// (`<field> <value>: expected a list`).
fn elements<'de, D: Deserializer<'de>>(
    deserializer: D,
    field: &str,
) -> Result<Vec<Value>, D::Error> {
    match Value::deserialize(deserializer)? {
        Value::Array(items) => Ok(items),
        Value::Null | Value::Bool(false) => Ok(Vec::new()),
        Value::String(text) if text.is_empty() => Ok(Vec::new()),
        other => Err(D::Error::custom(format!(
            "{field} {}: expected a list",
            quoted_value(&other)
        ))),
    }
}

/// A field's list of texts (`<field> <element>: expected a text`).
fn texts<'de, D: Deserializer<'de>>(deserializer: D, field: &str) -> Result<Vec<String>, D::Error> {
    elements(deserializer, field)?
        .into_iter()
        .map(|element| match element {
            Value::String(text) => Ok(text),
            other => Err(D::Error::custom(format!(
                "{field} {}: expected a text",
                quoted_value(&other)
            ))),
        })
        .collect()
}

/// A field's list of tasks named (dependencies, related tasks): any JSON value each.
fn references<'de, D: Deserializer<'de>>(
    deserializer: D,
    field: &str,
) -> Result<Vec<BatchReference>, D::Error> {
    Ok(elements(deserializer, field)?
        .iter()
        .map(BatchReference::from)
        .collect())
}

/// A field's value, as `parse` reads it: none for null or an empty text.
fn id<'de, D: Deserializer<'de>, T>(
    deserializer: D,
    field: &str,
    parse: fn(&str) -> atm_common::Result<T>,
) -> Result<Option<T>, D::Error> {
    match text(deserializer, field)? {
        Some(text) if !text.is_empty() => parse(&text).map(Some).map_err(D::Error::custom),
        _ => Ok(None),
    }
}

/// A field's list of values, each as `parse` reads it.
fn each<'de, D: Deserializer<'de>, T>(
    deserializer: D,
    field: &str,
    parse: fn(&str) -> atm_common::Result<T>,
) -> Result<Vec<T>, D::Error> {
    texts(deserializer, field)?
        .iter()
        .map(|text| parse(text).map_err(D::Error::custom))
        .collect()
}

macro_rules! field {
    ($name:ident, $field:literal, $read:ident -> $t:ty) => {
        fn $name<'de, D: Deserializer<'de>>(deserializer: D) -> Result<$t, D::Error> {
            $read(deserializer, $field)
        }
    };
    ($name:ident, $field:literal, $read:ident($parse:path) -> $t:ty) => {
        fn $name<'de, D: Deserializer<'de>>(deserializer: D) -> Result<$t, D::Error> {
            $read(deserializer, $field, $parse)
        }
    };
}

field!(name, "name", text -> Option<String>);
field!(task_type, "type", id(TypeId::parse) -> Option<TypeId>);
field!(priority, "priority", id(PriorityId::parse) -> Option<PriorityId>);
field!(description, "description", text -> Option<String>);
field!(review, "review", id(review_mode) -> Option<ReviewMode>);
field!(with, "with", id(collaborator) -> Option<Collaborator>);
field!(labels, "labels", each(Label::parse) -> Vec<Label>);
field!(requirements, "requirements", texts -> Vec<String>);
field!(use_cases, "use_cases", texts -> Vec<String>);
field!(files, "files", each(ProjectPath::parse) -> Vec<ProjectPath>);
field!(dependencies, "dependencies", references -> Vec<BatchReference>);
field!(related, "related", references -> Vec<BatchReference>);
field!(sprint, "sprint", id(SprintId::parse) -> Option<SprintId>);
field!(release, "release", id(ReleaseId::parse) -> Option<ReleaseId>);

/// `"auto"`, or a list of component IDs.
fn components<'de, D: Deserializer<'de>>(deserializer: D) -> Result<ComponentChoice, D::Error> {
    let value = Value::deserialize(deserializer)?;
    if value == "auto" {
        return Ok(ComponentChoice::Auto);
    }
    let ids = elements(value, "components")
        .map_err(D::Error::custom)?
        .iter()
        .map(|element| match element.as_str() {
            Some(id) => ComponentId::parse(id).map_err(D::Error::custom),
            None => Err(D::Error::custom(format!(
                "components {}: expected a text",
                quoted_value(element)
            ))),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ComponentChoice::Listed(ids))
}
