//! IDs and the names agents put into shell commands (docs/security-review.md F5): kept to characters a shell doesn't
//! treat specially.

use std::fmt;

/// A task's ID as the task file stores it: its UUID, or in a file from before task keys its legacy ID (`T-001`). Both
/// are short IDs ([`valid_task_id`]), which is what a task file may hold.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TaskId(String);

impl TaskId {
    /// `id` as a task's ID.
    ///
    /// # Errors
    /// `Invalid`: not a letter or digit, then up to 63 of letters, digits, `.`, `_` and `-`.
    pub fn parse(id: &str) -> crate::Result<Self> {
        if valid_task_id(id) {
            Ok(Self(id.to_string()))
        } else {
            Err(crate::Error::Invalid(format!(
                "{}: an ID is letters, digits, '.', '_' and '-', at most 64, not starting with '-'",
                crate::quote::quoted(id)
            )))
        }
    }

    /// A new task's UUID ([`new_task_uuid`]).
    #[must_use]
    pub fn new_uuid() -> Self {
        Self(new_task_uuid())
    }

    /// Whether it is a UUID, as a task in the keys format is stored by.
    #[must_use]
    pub fn is_uuid(&self) -> bool {
        valid_task_uuid(&self.0)
    }
}

/// A type's ID (`meta.types`, the default types): what a task's `type` names, a short ID ([`valid_short_id`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TypeId(String);

impl TypeId {
    /// `id` as a type's ID.
    ///
    /// # Errors
    /// `Invalid`: not a letter or digit, then up to 63 of letters, digits, `.`, `_` and `-`.
    pub fn parse(id: &str) -> crate::Result<Self> {
        if valid_short_id(id) {
            Ok(Self(id.to_string()))
        } else {
            Err(crate::Error::Invalid(format!(
                "{}: a type ID is letters, digits, '.', '-' and '_' (at most 64)",
                crate::quote::quoted(id)
            )))
        }
    }
}

/// A priority's ID (`meta.priorities`, the default priorities): what a task's `priority` names, a short ID
/// ([`valid_short_id`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PriorityId(String);

impl PriorityId {
    /// `id` as a priority's ID.
    ///
    /// # Errors
    /// `Invalid`: not a letter or digit, then up to 63 of letters, digits, `.`, `_` and `-`.
    pub fn parse(id: &str) -> crate::Result<Self> {
        if valid_short_id(id) {
            Ok(Self(id.to_string()))
        } else {
            Err(crate::Error::Invalid(format!(
                "{}: a priority ID is letters, digits, '.', '-' and '_' (at most 64)",
                crate::quote::quoted(id)
            )))
        }
    }
}

/// A label a task carries (`labels`, `meta.labels`): lowercase letters, digits, `-` and `_`, 1 to 32 characters
/// ([`crate::valid_label`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Label(String);

impl Label {
    /// `label` as a label.
    ///
    /// # Errors
    /// `Invalid`, saying what a label may be.
    pub fn parse(label: &str) -> crate::Result<Self> {
        if crate::valid_label(label) {
            Ok(Self(label.to_string()))
        } else {
            Err(crate::Error::Invalid(format!(
                "label {}: use lowercase letters, digits, - and _ (at most 32 characters)",
                crate::quote::quoted(label)
            )))
        }
    }
}

/// What a task was known by before (`aliases`): a key that moved at a merge (`ATM-12`), an ID from before task keys
/// (`T-012`), a key with an earlier prefix. A short ID ([`valid_short_id`]), matched in any case.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TaskAlias(String);

impl TaskAlias {
    /// `alias` as a task's alias.
    ///
    /// # Errors
    /// `Invalid`: not a short ID.
    pub fn parse(alias: &str) -> crate::Result<Self> {
        if valid_short_id(alias) {
            Ok(Self(alias.to_string()))
        } else {
            Err(crate::Error::Invalid(format!(
                "{}: an alias is a task's key or ID",
                crate::quote::quoted(alias)
            )))
        }
    }

    /// Whether `reference` names it: in any case, as a key is typed.
    #[must_use]
    pub fn is_named(&self, reference: &str) -> bool {
        self.0.eq_ignore_ascii_case(reference)
    }
}

/// A path in the project, from its root, never leaving it (not absolute, no `..` part): a file a task's work touches
/// (`files`), as written, so doctor can look it up under the root and components' paths can match it; and a file or
/// folder version control reads, lists or commits, as its repository names it (ATM-942).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProjectPath(String);

impl ProjectPath {
    /// `path` as a path in the project.
    ///
    /// # Errors
    /// `Invalid`: empty, absolute, or with a `..` part.
    pub fn parse(path: &str) -> crate::Result<Self> {
        let parts = || path.split(['/', '\\']);
        let absolute = path.starts_with(['/', '\\'])
            || path.as_bytes().get(1) == Some(&b':') && path.as_bytes()[0].is_ascii_alphabetic();
        if path.trim().is_empty() || absolute || parts().any(|part| part == "..") {
            Err(crate::Error::Invalid(format!(
                "file {}: a path in the project is from its root (not absolute, no '..')",
                crate::quote::quoted(path)
            )))
        } else {
            Ok(Self(path.to_string()))
        }
    }

    /// The path `rest` names inside this folder (a file of a submodule, from the project's root): a path in the
    /// project, as both are.
    #[must_use]
    pub fn join(&self, rest: &ProjectPath) -> ProjectPath {
        Self(format!(
            "{}/{}",
            self.0.trim_end_matches(['/', '\\']),
            rest.0
        ))
    }
}

/// An inbox item's ID as a task names the items it was made from (`from`): `IN-<n>` ([`crate::inbox::item_id`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemId(String);

impl ItemId {
    /// `id` as an inbox item's ID.
    ///
    /// # Errors
    /// `Invalid`: not `IN-` and a number from 1.
    pub fn parse(id: &str) -> crate::Result<Self> {
        if crate::inbox::item_number(id).is_some() {
            Ok(Self(id.to_string()))
        } else {
            Err(crate::Error::Invalid(format!(
                "{}: an inbox item's ID is IN-<number>",
                crate::quote::quoted(id)
            )))
        }
    }

    /// The ID of item number `number` (from 1): `IN-12`.
    #[must_use]
    pub fn numbered(number: u64) -> Self {
        Self(format!("{}{number}", crate::inbox::ITEM_PREFIX))
    }

    /// The number it names.
    #[must_use]
    pub fn number(&self) -> u64 {
        crate::inbox::item_number(&self.0).unwrap_or_default()
    }
}

/// A reply's ID in its item's thread, as an answer names the question it answers (`answers`): `r<n>`
/// ([`crate::inbox::reply_id`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ReplyId(String);

impl ReplyId {
    /// `id` as a reply's ID.
    ///
    /// # Errors
    /// `Invalid`: not `r` and a number from 1.
    pub fn parse(id: &str) -> crate::Result<Self> {
        if crate::inbox::reply_number(id).is_some() {
            Ok(Self(id.to_string()))
        } else {
            Err(crate::Error::Invalid(format!(
                "{}: a reply's ID is r<number>",
                crate::quote::quoted(id)
            )))
        }
    }

    /// The ID of reply number `number` (from 1) in its thread: `r3`.
    #[must_use]
    pub fn numbered(number: u64) -> Self {
        Self(format!("{}{number}", crate::inbox::REPLY_PREFIX))
    }

    /// The number it names.
    #[must_use]
    pub fn number(&self) -> u64 {
        crate::inbox::reply_number(&self.0).unwrap_or_default()
    }
}

/// A commit a task's work is in (`commit`, `--commit`): its SHA, short or full, as given; hexadecimal digits.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommitSha(String);

impl CommitSha {
    /// `sha` as a commit's SHA.
    ///
    /// # Errors
    /// `Invalid`: empty, longer than 64, or not hexadecimal digits.
    pub fn parse(sha: &str) -> crate::Result<Self> {
        if !sha.is_empty() && sha.len() <= 64 && sha.bytes().all(|b| b.is_ascii_hexdigit()) {
            Ok(Self(sha.to_string()))
        } else {
            Err(crate::Error::Invalid(format!(
                "commit {}: a commit is its SHA, hexadecimal digits",
                crate::quote::quoted(sha)
            )))
        }
    }

    /// The commit git named by its full ID.
    #[must_use]
    pub fn of(commit: &ObjectId) -> Self {
        Self(commit.as_str().to_string())
    }
}

/// `[A-Za-z0-9][A-Za-z0-9._-]{0,63}`: a letter or digit, then up to 63 of letters, digits, `.`, `_` and `-`.
#[must_use]
pub fn valid_short_id(value: &str) -> bool {
    let bytes = value.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 64
        && bytes[0].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// A release's ID (`meta.releases`): what sprints and tasks name it by, exactly as written (`1.0`, `Beta`), a short ID
/// ([`valid_short_id`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ReleaseId(String);

impl ReleaseId {
    /// `id` as a release's ID.
    ///
    /// # Errors
    /// `Invalid`: not a letter or digit, then up to 63 of letters, digits, `.`, `_` and `-`.
    pub fn parse(id: &str) -> crate::Result<Self> {
        if valid_short_id(id) {
            Ok(Self(id.to_string()))
        } else {
            Err(crate::Error::Invalid(format!(
                "{}: a release ID is letters, digits, '.', '-' and '_' (at most 64)",
                crate::quote::quoted(id)
            )))
        }
    }
}

/// A component's ID (`meta.components`): what tasks list it by, a short ID ([`valid_short_id`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ComponentId(String);

impl ComponentId {
    /// `id` as a component's ID.
    ///
    /// # Errors
    /// `Invalid`: not a letter or digit, then up to 63 of letters, digits, `.`, `_` and `-`.
    pub fn parse(id: &str) -> crate::Result<Self> {
        if valid_short_id(id) {
            Ok(Self(id.to_string()))
        } else {
            Err(crate::Error::Invalid(format!(
                "{}: a component ID is letters, digits, '.', '-' and '_' (at most 64)",
                crate::quote::quoted(id)
            )))
        }
    }
}

/// A status's ID (`meta.statuses`, the default statuses): what a task's `status` names, a short ID ([`valid_short_id`]),
/// as agents paste it into commands (ATM-665).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StatusId(String);

impl StatusId {
    /// `id` as a status's ID.
    ///
    /// # Errors
    /// `Invalid`: not a letter or digit, then up to 63 of letters, digits, `.`, `_` and `-`.
    pub fn parse(id: &str) -> crate::Result<Self> {
        if valid_short_id(id) {
            Ok(Self(id.to_string()))
        } else {
            Err(crate::Error::Invalid(format!(
                "{}: a status ID is letters, digits, '.', '-' and '_' (at most 64)",
                crate::quote::quoted(id)
            )))
        }
    }
}

/// A sprint's ID (`meta.sprints`), which is its name: what tasks name it by, compared in any case
/// ([`crate::vocabulary::sprint_name_problem`] says what a name may be).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SprintId(String);

impl SprintId {
    /// `name` as a sprint's ID.
    ///
    /// # Errors
    /// `Invalid`, saying why it isn't a sprint's name.
    pub fn parse(name: &str) -> crate::Result<Self> {
        match crate::vocabulary::sprint_name_problem(name) {
            None => Ok(Self(name.to_string())),
            Some(problem) => Err(crate::Error::Invalid(problem)),
        }
    }

    /// Whether `name` names it: a sprint's name is compared in any case.
    #[must_use]
    pub fn is_named(&self, name: &str) -> bool {
        self.0.to_lowercase() == name.to_lowercase()
    }
}

/// The ID a project gives itself in its task file (`meta.id`): what the dashboard keeps its views under and other
/// projects' tasks name it by (`<project id>:<UUID>`, [`ForeignReference`]). Any text but an empty one, as the file has
/// it. Not the workspace's [`crate::ProjectId`], which is made from it when there is one.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProjectUid(String);

impl ProjectUid {
    /// `id` as a project's own ID.
    ///
    /// # Errors
    /// `Invalid`: an empty text.
    pub fn parse(id: &str) -> crate::Result<Self> {
        if id.is_empty() {
            Err(crate::Error::Invalid("a project's ID isn't empty".into()))
        } else {
            Ok(Self(id.to_string()))
        }
    }
}

/// A project's short name, its tasks' key prefix (`meta.key`, ADR-007 §2): 3 to 6 ASCII letters and digits
/// ([`valid_project_key`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProjectKey(String);

impl ProjectKey {
    /// `key` as a project's short name.
    ///
    /// # Errors
    /// `Invalid`: not 3 to 6 letters and digits.
    pub fn parse(key: &str) -> crate::Result<Self> {
        if valid_project_key(key) {
            Ok(Self(key.to_string()))
        } else {
            Err(crate::Error::Invalid(format!(
                "{} isn't a project key: 3 to 6 letters and digits (ATM)",
                crate::quote::quoted(key)
            )))
        }
    }

    /// Whether `name` names it: a key is compared in any case, as a task's key is typed.
    #[must_use]
    pub fn is_named(&self, name: &str) -> bool {
        self.0.eq_ignore_ascii_case(name)
    }
}

/// What a person's reference to a registered project names (`KEY:IN-3`, `--project`, ATM-773): its key, or its own
/// ID. A text that can be a key is read as one, and may still be a project's ID: which of the two, only the projects
/// found tell ([`ProjectReference::names`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ProjectReference {
    Key(ProjectKey),
    Uid(ProjectUid),
}

impl ProjectReference {
    /// The project `reference` names, trimmed: a key when it can be one, else a project's ID.
    ///
    /// # Errors
    /// `Invalid`: an empty text.
    pub fn parse(reference: &str) -> crate::Result<Self> {
        let reference = reference.trim();
        match ProjectKey::parse(reference) {
            Ok(key) => Ok(Self::Key(key)),
            Err(_) => ProjectUid::parse(reference).map(Self::Uid),
        }
    }

    /// Whether it names the project with the key `key` and the ID `uid`: a key in any case, or the ID exactly (a key
    /// given may be a project's ID too).
    #[must_use]
    pub fn names(&self, key: Option<&ProjectKey>, uid: Option<&ProjectUid>) -> bool {
        match self {
            Self::Key(given) => {
                key.is_some_and(|k| k.is_named(given.as_str()))
                    || uid.is_some_and(|u| u.as_str() == given.as_str())
            }
            Self::Uid(given) => uid == Some(given),
        }
    }

    /// Its text, as given.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Key(key) => key.as_str(),
            Self::Uid(uid) => uid.as_str(),
        }
    }

    /// Whether it and `other` are the same reference: their texts in any case, as a key is compared.
    #[must_use]
    pub fn is(&self, other: &Self) -> bool {
        self.as_str().eq_ignore_ascii_case(other.as_str())
    }
}

impl fmt::Display for ProjectReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

macro_rules! text_id {
    ($id:ident) => {
        impl $id {
            /// Its text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $id {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                // Padded, so a width or an alignment holds as for the text
                f.pad(&self.0)
            }
        }

        impl AsRef<str> for $id {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl PartialEq<str> for $id {
            fn eq(&self, other: &str) -> bool {
                self.0 == other
            }
        }

        impl PartialEq<&str> for $id {
            fn eq(&self, other: &&str) -> bool {
                self.0 == *other
            }
        }

        impl PartialEq<String> for $id {
            fn eq(&self, other: &String) -> bool {
                &self.0 == other
            }
        }

        impl serde::Serialize for $id {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(&self.0)
            }
        }

        // Its TypeScript type: its text
        impl specta::Type for $id {
            fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
                <String as specta::Type>::definition(types)
            }
        }

        impl<'de> serde::Deserialize<'de> for $id {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = <String as serde::Deserialize>::deserialize(deserializer)?;
                Self::parse(&text).map_err(serde::de::Error::custom)
            }
        }
    };
}

/// Written and read as its text: [`fmt::Display`] and [`std::str::FromStr`]-like `parse`, through serde too.
macro_rules! text_form {
    ($id:ident) => {
        impl serde::Serialize for $id {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        // Its TypeScript type: its text
        impl specta::Type for $id {
            fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
                <String as specta::Type>::definition(types)
            }
        }

        impl<'de> serde::Deserialize<'de> for $id {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = <String as serde::Deserialize>::deserialize(deserializer)?;
                Self::parse(&text).map_err(serde::de::Error::custom)
            }
        }
    };
}

text_id!(TaskId);
text_id!(TypeId);
text_id!(PriorityId);
text_id!(Label);
text_id!(TaskAlias);
text_id!(ProjectPath);
text_id!(ItemId);
text_id!(ReplyId);
text_id!(CommitSha);
text_id!(ReleaseId);
text_id!(ComponentId);
text_id!(StatusId);
text_id!(SprintId);
text_id!(ProjectUid);
text_id!(ProjectKey);

/// A task's key, as people read it (ADR-007 §1): its project's key, its collection's infix (none for the project's
/// tasks, `IN` for its inbox: ADR-019) and its number there, `ATM-527` or `ATM-IN-56` (no padding). Worked out, never
/// stored: a served task carries it beside its ID.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TaskKey {
    project: ProjectKey,
    collection: crate::Collection,
    number: u64,
}

impl TaskKey {
    /// The key of task `number` of the project whose key is `project`, in its `tasks` collection.
    #[must_use]
    pub fn new(project: &ProjectKey, number: u64) -> Self {
        Self::in_collection(project, crate::Collection::Tasks, number)
    }

    /// The key of task `number` of `collection`, in the project whose key is `project`.
    #[must_use]
    pub fn in_collection(project: &ProjectKey, collection: crate::Collection, number: u64) -> Self {
        Self {
            project: project.clone(),
            collection,
            number,
        }
    }

    /// `key` as a task's key: a project's key, `-`, its collection's infix and `-` for a collection that has one, and
    /// the number as atm writes it (no padding, from 1).
    ///
    /// # Errors
    /// `Invalid` for anything else.
    pub fn parse(key: &str) -> crate::Result<Self> {
        let parsed = key.rsplit_once('-').and_then(|(prefix, digits)| {
            let number: u64 = digits.parse().ok()?;
            // A project's key has no `-`, so one left in the prefix comes before a collection's infix
            let (project, collection) = match prefix.rsplit_once('-') {
                Some((project, infix)) => (project, crate::Collection::of_key_infix(infix)?),
                None => (prefix, crate::Collection::Tasks),
            };
            let project = ProjectKey::parse(project).ok()?;
            (number.to_string() == digits).then_some(Self {
                project,
                collection,
                number,
            })
        });
        parsed.ok_or_else(|| {
            crate::Error::Invalid(format!(
                "{} isn't a task's key: a project's key and a number (ATM-527, ATM-IN-56)",
                crate::quote::quoted(key)
            ))
        })
    }

    /// The project's key.
    #[must_use]
    pub fn project(&self) -> &ProjectKey {
        &self.project
    }

    /// The collection the task is in.
    #[must_use]
    pub fn collection(&self) -> crate::Collection {
        self.collection
    }

    /// The task's number in it.
    #[must_use]
    pub fn number(&self) -> u64 {
        self.number
    }
}

impl fmt::Display for TaskKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.collection.key_infix() {
            Some(infix) => f.pad(&format!("{}-{infix}-{}", self.project, self.number)),
            None => f.pad(&format!("{}-{}", self.project, self.number)),
        }
    }
}

text_form!(TaskKey);
text_form!(ProjectReference);

/// How a task is named where a record keeps it for people (an inbox item's `tasks`): its key, or its ID in a project
/// without keys.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TaskHandle {
    Key(TaskKey),
    Id(TaskId),
}

impl TaskHandle {
    /// `handle` as a task's key when it can be one, else as its ID.
    ///
    /// # Errors
    /// `Invalid` when it is neither.
    pub fn parse(handle: &str) -> crate::Result<Self> {
        TaskKey::parse(handle)
            .map(Self::Key)
            .or_else(|_| TaskId::parse(handle).map(Self::Id))
    }

    /// Whether `name` names it: in any case, as a task's key is typed.
    #[must_use]
    pub fn is_named(&self, name: &str) -> bool {
        self.to_string().eq_ignore_ascii_case(name)
    }
}

impl fmt::Display for TaskHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Key(key) => key.fmt(f),
            Self::Id(id) => id.fmt(f),
        }
    }
}

text_form!(TaskHandle);

/// A task another task names where it may be another project's (ADR-007 §7): what it waits for (`dependencies`), what
/// it duplicates (`duplicate_of`). One of its project's by ID, or another project's ([`ForeignReference`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TaskReference {
    /// A task of the same project.
    Task(TaskId),
    /// Another project's task.
    Foreign(ForeignReference),
}

impl TaskReference {
    /// `reference` as a task: another project's when it is `<project id>:<UUID>`, else a task's ID.
    ///
    /// # Errors
    /// `Invalid` when it is neither.
    pub fn parse(reference: &str) -> crate::Result<Self> {
        match ForeignReference::parse(reference) {
            Some(other) => Ok(Self::Foreign(other)),
            None => TaskId::parse(reference).map(Self::Task),
        }
    }

    /// The task of this project it names, if it names one.
    #[must_use]
    pub fn task(&self) -> Option<&TaskId> {
        match self {
            Self::Task(id) => Some(id),
            Self::Foreign(_) => None,
        }
    }

    /// The other project's task it names, if it names one.
    #[must_use]
    pub fn foreign(&self) -> Option<&ForeignReference> {
        match self {
            Self::Task(_) => None,
            Self::Foreign(other) => Some(other),
        }
    }
}

impl fmt::Display for TaskReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Task(id) => fmt::Display::fmt(id, f),
            Self::Foreign(other) => f.pad(&other.to_string()),
        }
    }
}

impl PartialEq<TaskId> for TaskReference {
    fn eq(&self, other: &TaskId) -> bool {
        self.task() == Some(other)
    }
}

text_form!(TaskReference);

/// What a task was made from (`from`, docs/inbox-as-tasks-design.md §4.2): an item of the inbox as it is kept until
/// its move into a collection (`IN-<n>`), or a task, this project's or another's: an item of the `inbox` collection, a
/// task split into others. Read from both ends: what was made of a task are the tasks whose `from` names it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Source {
    /// An inbox item, by today's ID (`IN-12`).
    Item(ItemId),
    /// A task, by reference as a dependency names one.
    Task(TaskReference),
}

impl Source {
    /// `source` as an inbox item's ID when it is `IN-<n>`, else as a task's reference.
    ///
    /// # Errors
    /// `Invalid` when it is neither.
    pub fn parse(source: &str) -> crate::Result<Self> {
        ItemId::parse(source)
            .map(Self::Item)
            .or_else(|_| TaskReference::parse(source).map(Self::Task))
    }
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Item(item) => fmt::Display::fmt(item, f),
            Self::Task(task) => fmt::Display::fmt(task, f),
        }
    }
}

text_form!(Source);

/// Whether a task file may hold this task ID.
#[must_use]
pub fn valid_task_id(value: &str) -> bool {
    valid_short_id(value)
}

/// The task file's format (ADR-007 §6): `meta.format`, absent in a file from before task keys (format 1).
pub const LEGACY_FORMAT: u64 = 1;

/// The newest task-file format this atm reads and writes: tasks stored by UUID, shown by key (ADR-007).
pub const KEYS_FORMAT: u64 = 2;

/// The atm version that first wrote [`KEYS_FORMAT`], for the message an older atm can't give (it can only say "newer").
pub const KEYS_FORMAT_SINCE: &str = "0.38.0";

/// A new task's UUID: version 7 (its first bits the time, so they sort by creation), in its hyphenated lower-case form.
#[must_use]
pub fn new_task_uuid() -> String {
    uuid::Uuid::now_v7().hyphenated().to_string()
}

/// Whether a value is a task's UUID as atm writes it: hyphenated, lower case (`0193…-…`), any version.
#[must_use]
pub fn valid_task_uuid(value: &str) -> bool {
    value.len() == 36
        && uuid::Uuid::try_parse(value).is_ok_and(|u| u.hyphenated().to_string() == value)
}

/// A task UUID's length in text.
pub const TASK_UUID_LENGTH: usize = 36;

/// Where the first task UUID ([`valid_task_uuid`]) in `text` starts, if there is one.
#[must_use]
pub fn first_task_uuid(text: &str) -> Option<usize> {
    let last = text.len().checked_sub(TASK_UUID_LENGTH)?;
    (0..=last)
        .filter(|&i| text.is_char_boundary(i) && text.is_char_boundary(i + TASK_UUID_LENGTH))
        .find(|&i| valid_task_uuid(&text[i..i + TASK_UUID_LENGTH]))
}

/// Another project's task, as a task names it (ADR-007 §7): `<project id>:<UUID>`, the project by its `meta.id`, the
/// task by its UUID there.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ForeignReference {
    project: ProjectUid,
    /// A UUID ([`TaskId::is_uuid`]).
    task: TaskId,
}

impl ForeignReference {
    /// `reference` as another project's task. None when it isn't one: no `:`, no project before it, or no task UUID
    /// after it (a task of this project, then, or nothing).
    #[must_use]
    pub fn parse(reference: &str) -> Option<Self> {
        let (project, task) = reference.split_once(':')?;
        Self::of(
            &ProjectUid::parse(project).ok()?,
            &TaskId::parse(task).ok()?,
        )
    }

    /// The task `task` (its UUID) of the project whose `meta.id` is `project`. None when `task` isn't a UUID.
    #[must_use]
    pub fn of(project: &ProjectUid, task: &TaskId) -> Option<Self> {
        task.is_uuid().then(|| Self {
            project: project.clone(),
            task: task.clone(),
        })
    }

    /// The project's `meta.id`.
    #[must_use]
    pub fn project(&self) -> &ProjectUid {
        &self.project
    }

    /// The task's UUID in that project.
    #[must_use]
    pub fn task(&self) -> &TaskId {
        &self.task
    }
}

impl fmt::Display for ForeignReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.project, self.task)
    }
}

/// A project's short name, its tasks' key prefix (`meta.key`, ADR-007 §2): 3 to 6 ASCII letters and digits.
#[must_use]
pub fn valid_project_key(value: &str) -> bool {
    (3..=6).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// The project's key: the initials of its name when they make 3 to 6 letters and digits (Agentic Task Manager:
/// `ATM`), else the old prefix when it is one, else the name's first letters and digits, else `TASK`.
#[must_use]
pub fn suggested_key(name: &str, old_prefix: Option<&str>) -> String {
    let initials: String = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter_map(|w| w.chars().next())
        .collect::<String>()
        .to_ascii_uppercase();
    if valid_project_key(&initials) {
        return initials;
    }
    if let Some(prefix) = old_prefix.filter(|p| valid_project_key(p)) {
        return prefix.to_ascii_uppercase();
    }
    let letters: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(6)
        .collect::<String>()
        .to_ascii_uppercase();
    if valid_project_key(&letters) {
        letters
    } else {
        "TASK".into()
    }
}

/// A task's key, as people read it: the project's short name and the task's number, `ATM-527` (no padding).
#[must_use]
pub fn task_key(prefix: &str, number: u64) -> String {
    format!("{prefix}-{number}")
}

/// A branch name atm accepts (`meta.workflow.base`): `[A-Za-z0-9][A-Za-z0-9._/-]{0,199}`, without `..`.
#[must_use]
pub fn valid_branch(value: &str) -> bool {
    let bytes = value.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 200
        && bytes[0].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'/' | b'-'))
        && !value.contains("..")
}

/// A git branch: the one a working copy has checked out (a claim's, a completion's, a waiting task's; a detached
/// `HEAD`'s short SHA), the remote's default branch, or the project's base (`meta.workflow.base`, which doctor also
/// holds to atm's narrower [`valid_branch`]). Any name git takes as a branch's (`git check-ref-format --branch`), so a
/// branch checked out is never lost.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BranchName(String);

impl BranchName {
    /// `name` as a branch's.
    ///
    /// # Errors
    /// `Invalid`: a name git refuses for a branch.
    pub fn parse(name: &str) -> crate::Result<Self> {
        if git_ref_name(name) {
            Ok(Self(name.to_string()))
        } else {
            Err(crate::Error::Invalid(format!(
                "{}: not a branch's name",
                crate::quote::quoted(name)
            )))
        }
    }

    /// `main`: the base when nothing names another (no remote's default branch, no `meta.workflow.base`).
    #[must_use]
    pub fn main() -> Self {
        Self("main".to_string())
    }

    /// `atm/<KEY>`: the task's own branch, when the project works a branch per task (ADR-018 §5.2). A key is always a
    /// branch's name: letters, digits, `-` and a number.
    #[must_use]
    pub fn of_task(key: &TaskKey) -> Self {
        Self(format!("atm/{key}"))
    }
}

/// Whether git takes `name` for a branch's or a tag's (`git check-ref-format`, its rules for a ref's short name).
fn git_ref_name(name: &str) -> bool {
    let refused_byte = |b: u8| {
        b < 0x20 || b == 0x7f || matches!(b, b' ' | b'~' | b'^' | b':' | b'?' | b'*' | b'[' | b'\\')
    };
    // Git's own rule, which tells `a.LOCK` from `a.lock`
    let parts_fit = name.split('/').all(|part| {
        !part.is_empty() && !part.starts_with('.') && !part.as_bytes().ends_with(b".lock")
    });
    !(name.is_empty()
        || name == "@"
        || name.starts_with('-')
        || name.ends_with('.')
        || name.bytes().any(refused_byte)
        || name.contains("..")
        || name.contains("@{")
        || !parts_fit)
}

/// A git tag: a release's, the first one holding a task's commit (ATM-1165). Any name git takes as a tag's.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TagName(String);

impl TagName {
    /// `name` as a tag's.
    ///
    /// # Errors
    /// `Invalid`: a name git refuses for a tag.
    pub fn parse(name: &str) -> crate::Result<Self> {
        if git_ref_name(name) {
            Ok(Self(name.to_string()))
        } else {
            Err(crate::Error::Invalid(format!(
                "{}: not a tag's name",
                crate::quote::quoted(name)
            )))
        }
    }
}

/// A working copy's folder as atm records it in the coordination record (where a task was claimed, finished, waits or
/// is decided for): its path as atm writes one, compared as written.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorktreePath(String);

impl WorktreePath {
    /// `path` as a working copy's folder.
    ///
    /// # Errors
    /// `Invalid`: empty, or with a NUL or a line break.
    pub fn parse(path: &str) -> crate::Result<Self> {
        if path.is_empty() || path.contains(['\0', '\n', '\r']) {
            Err(crate::Error::Invalid(format!(
                "{}: not a working copy's folder",
                crate::quote::quoted(path)
            )))
        } else {
            Ok(Self(path.to_string()))
        }
    }

    /// The folder `path` names, as atm writes a path ([`crate::PathText`]).
    ///
    /// # Errors
    /// As [`WorktreePath::parse`].
    pub fn of(path: &std::path::Path) -> crate::Result<Self> {
        Self::parse(&crate::PathText::shown(path))
    }
}

text_id!(BranchName);
text_id!(TagName);
text_id!(WorktreePath);

/// Whether `text` is a git object's full ID: SHA-1's 40 hexadecimal digits, or SHA-256's 64. Anything shorter could
/// name another object later, and a name (`HEAD`, a branch) moves.
#[must_use]
pub fn is_object_id(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A git object's full ID as git writes it, in lower case: what a page names a revision by (a review round's side; the
/// REST routes' and the app's `at`; ATM-671, audit H6). Never a name or an expression git would work out: a name moves,
/// and `:/<regex>` searches every commit's message.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ObjectId(String);

impl ObjectId {
    /// `text`, when it is a full object ID in lower case.
    ///
    /// # Errors
    /// `Invalid` for anything else.
    pub fn parse(text: &str) -> crate::Result<Self> {
        if is_object_id(text) && !text.bytes().any(|b| b.is_ascii_uppercase()) {
            Ok(Self(text.to_string()))
        } else {
            Err(crate::Error::Invalid(format!(
                "at={text}: a revision is a full object ID"
            )))
        }
    }

    /// Whether it is git's all-zero ID, which names no object: what blame gives a line not committed yet.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.0.bytes().all(|b| b == b'0')
    }
}

text_id!(ObjectId);

/// Hashed and compared as its text, so a map keyed by objects is looked up by a revision's text.
impl std::borrow::Borrow<str> for ObjectId {
    fn borrow(&self) -> &str {
        &self.0
    }
}

/// The longest path the document viewer takes, in characters.
pub const DOCUMENT_PATH_MAX: usize = 512;

/// A file of the project the document viewer may show (docs/documents-design.md §4b), in the working copy and at a
/// revision alike: relative to the project's root, `/`-separated, normalized (no `..`, `.` or empty segment), no NUL
/// or backslash, at most 512 characters. Hidden files are shown (ATM-598: a review's `.github/workflows/ci.yml` or
/// `.gitignore`, then the viewer's too, CR-3); never git's own folder and atm's (`.git`, `.agentic-task-manager`),
/// environment files (`.env`, `.env.local`, … but not `.env.example`, `.env.sample` or `.env.template`) or key files.
/// What git ignores is refused by the reads themselves.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DocumentPath(String);

impl DocumentPath {
    /// `path`, when the viewer may show the file there.
    ///
    /// # Errors
    /// `Invalid` for a path that isn't one; `Refused` for one of git's or atm's, an environment file or a key file.
    pub fn parse(path: &str) -> crate::Result<Self> {
        if path.is_empty() || path.chars().count() > DOCUMENT_PATH_MAX {
            return Err(crate::Error::Invalid(
                "a file path, relative to the project, of at most 512 characters".into(),
            ));
        }
        if path.contains('\0') || path.contains('\\') || path.starts_with('/') {
            return Err(crate::Error::Invalid(format!(
                "{path}: a relative path with / between its parts"
            )));
        }
        let segments: Vec<&str> = path.split('/').collect();
        if segments.iter().any(|s| matches!(*s, "" | "." | "..")) {
            return Err(crate::Error::Invalid(format!(
                "{path}: a path inside the project, without . or .. parts"
            )));
        }
        let refused = |what: &str| {
            Err(crate::Error::Refused(format!(
                "{path}: {what} aren't shown"
            )))
        };
        let name = segments.last().copied().unwrap_or_default();
        if crate::secrets::key_file(name) {
            return refused("key files");
        }
        // In any case (ATM-671, audit H2: macOS's and Windows' file systems find `.GIT/config` as `.git/config`), and as
        // Windows also reads a name with dots or spaces after it (`.git.`, `.git `)
        let own_folder = |s: &str| {
            let name = s.trim_end_matches(['.', ' ']).to_ascii_lowercase();
            name == ".git" || name == ".agentic-task-manager"
        };
        if segments.iter().any(|s| own_folder(s)) {
            return refused("git's and atm's own folders");
        }
        if crate::secrets::env_file(name) {
            return refused("environment files");
        }
        Ok(Self(path.to_string()))
    }
}

text_id!(DocumentPath);

#[cfg(test)]
mod document_path_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// A task's commit is hexadecimal digits, short or full, and nothing else: a ref, an option or a range read from a
    /// task (a store's item, a pulled change) never reads as one, so it never reaches git (ATM-1089)
    #[test]
    fn a_tasks_commit_is_only_hexadecimal_digits() {
        for good in ["abc1234", "ABCDEF0", &"a".repeat(40), &"0".repeat(64)] {
            assert_eq!(CommitSha::parse(good).unwrap().as_str(), good);
        }
        for bad in [
            "",
            "HEAD",
            "main",
            "--output=x",
            "abc..def",
            "abc 123",
            "g123",
            &"a".repeat(65),
        ] {
            assert!(CommitSha::parse(bad).is_err(), "{bad:?}");
        }
    }

    /// The initials, else the old prefix, else the name's first letters and digits, else TASK
    #[test]
    fn a_suggested_key_is_the_initials_or_the_old_prefix_or_the_names_letters_or_task() {
        for (name, prefix, key) in [
            ("Agentic Task Manager", Some("T"), "ATM"),
            ("Fig", Some("FIG"), "FIG"),
            // Initials too short, the prefix too
            ("Notes", Some("NT"), "NOTES"),
            ("A b", Some("T"), "TASK"),
            ("Learn Forever Blog", None, "LFB"),
            ("x", Some("abc"), "ABC"),
        ] {
            assert_eq!(suggested_key(name, prefix), key, "{name} {prefix:?}");
        }
    }

    /// The first task UUID in a text, wherever it is; none in a text too short, with only an upper-case or unhyphenated
    /// one, or with one cut short; multi-byte characters around it are stepped over
    #[test]
    fn the_first_task_uuid_in_a_text_is_found_where_it_starts() {
        const ONE: &str = "0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";
        const TWO: &str = "0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5c";
        for (text, at) in [
            (ONE.to_string(), Some(0)),
            (format!("Started {ONE}"), Some(8)),
            (format!("{ONE}, {TWO}"), Some(0)),
            (format!("ü → {ONE}."), Some(7)),
            (format!("{TWO}{ONE}"), Some(0)),
            (String::new(), None),
            ("no task here".to_string(), None),
            (ONE.to_uppercase(), None),
            (ONE.replace('-', ""), None),
            (ONE[..35].to_string(), None),
            (format!("ü{}", &ONE[1..]), None),
        ] {
            assert_eq!(first_task_uuid(&text), at, "{text:?}");
        }
    }

    /// Any name git takes for a branch, wider than atm's own rule for the base; each that git refuses is no branch's
    #[test]
    fn a_branch_is_any_name_git_takes_for_one() {
        for name in [
            "main",
            "dev/v4",
            "feature/ATM-941",
            "0123456",
            "a#b",
            "ünï",
            "a.LOCK",
            "x@y",
        ] {
            assert_eq!(BranchName::parse(name).unwrap().as_str(), name, "{name}");
        }
        assert!(!valid_branch("a#b"), "wider than atm's rule for the base");
        for name in [
            "", "@", "-x", "a.", "a b", "a~1", "a^", "a:b", "a?", "a*", "a[b", "a\\b", "a\tb",
            "a\u{7f}", "a..b", "a@{1}", "/a", "a/", "a//b", ".a", "a/.b", "a.lock", "a.lock/b",
        ] {
            let error = BranchName::parse(name).unwrap_err();
            assert!(
                error.to_string().ends_with("not a branch's name"),
                "{name:?}: {error}"
            );
        }
        assert_eq!(BranchName::main().as_str(), "main");
        let key = TaskKey::parse("ATM-1132").unwrap();
        assert_eq!(BranchName::of_task(&key).as_str(), "atm/ATM-1132");
        assert!(BranchName::parse(BranchName::of_task(&key).as_str()).is_ok());
    }

    /// A tag's name is held to git's rule, as a branch's is
    #[test]
    fn a_tag_is_any_name_git_takes_for_one() {
        for name in ["v0.52.0", "release/1.0", "1.0-rc.1"] {
            assert_eq!(TagName::parse(name).unwrap().as_str(), name);
        }
        for name in ["", "-v1", "v1^0", "v1~2", "a..b", "a b"] {
            let error = TagName::parse(name).unwrap_err();
            assert!(error.to_string().ends_with("not a tag's name"), "{name:?}");
        }
    }

    /// A working copy's folder as atm writes it: any path but an empty one or one a line can't hold
    #[test]
    fn a_worktrees_folder_is_any_path_on_one_line() {
        for path in [
            "/w",
            "C:\\work\\atm",
            "relative/wt",
            "/a folder/with spaces",
        ] {
            assert_eq!(WorktreePath::parse(path).unwrap().as_str(), path, "{path}");
        }
        for path in ["", "/a\nb", "/a\rb", "/a\0b"] {
            assert!(WorktreePath::parse(path).is_err(), "{path:?}");
        }
        let folder = std::path::Path::new("/work/here");
        assert_eq!(
            WorktreePath::of(folder).unwrap().as_str(),
            crate::PathText::shown(folder)
        );
    }

    #[test]
    fn a_project_reference_is_a_key_when_it_can_be_one_else_a_projects_id() {
        let key = |k: &str| ProjectKey::parse(k).unwrap();
        let uid = |u: &str| ProjectUid::parse(u).unwrap();
        assert_eq!(
            ProjectReference::parse(" atm ").unwrap(),
            ProjectReference::Key(key("atm"))
        );
        assert_eq!(
            ProjectReference::parse("0193-a").unwrap(),
            ProjectReference::Uid(uid("0193-a"))
        );
        assert!(ProjectReference::parse("  ").is_err());
        let by_key = ProjectReference::parse("atm").unwrap();
        assert!(by_key.names(Some(&key("ATM")), None), "a key in any case");
        assert!(by_key.names(None, Some(&uid("atm"))), "or an ID like a key");
        assert!(!by_key.names(Some(&key("LFB")), Some(&uid("ATM"))));
        let by_id = ProjectReference::parse("0193-a").unwrap();
        assert!(by_id.names(None, Some(&uid("0193-a"))));
        assert!(!by_id.names(None, Some(&uid("0193-A"))), "an ID exactly");
        assert_eq!(by_id.to_string(), "0193-a");
    }

    #[test]
    fn a_project_reference_is_another_with_the_same_text_in_any_case() {
        let reference = |r: &str| ProjectReference::parse(r).unwrap();
        assert!(reference("LFB").is(&reference("lfb")));
        assert!(reference("0193-a").is(&reference("0193-A")));
        assert!(!reference("LFB").is(&reference("ATM")));
    }

    /// A task's key where it can be one, else its ID, written back as it was read, and named in any case
    #[test]
    fn a_task_handle_is_a_key_when_it_can_be_one_else_an_id() {
        let handle = |h: &str| TaskHandle::parse(h).unwrap();
        assert_eq!(
            handle("ATM-7"),
            TaskHandle::Key(TaskKey::parse("ATM-7").unwrap())
        );
        for id in ["T-1", "atm-007", "0193-a"] {
            assert_eq!(
                handle(id),
                TaskHandle::Id(TaskId::parse(id).unwrap()),
                "{id}"
            );
        }
        for text in ["ATM-7", "atm-7", "T-1"] {
            assert_eq!(handle(text).to_string(), text);
            assert_eq!(serde_json::to_value(handle(text)).unwrap(), text);
        }
        assert!(TaskHandle::parse("").is_err());
        assert!(handle("ATM-7").is_named("atm-7"));
        assert!(handle("T-1").is_named("t-1"));
        assert!(!handle("ATM-7").is_named("ATM-8"));
    }

    #[test]
    fn an_object_id_is_40_or_64_hexadecimal_digits_in_either_case() {
        let (sha1, sha256) = (
            "0123456789abcdef".repeat(3)[..40].to_string(),
            "a".repeat(64),
        );
        for ok in [sha1.clone(), sha256, sha1.to_uppercase()] {
            assert!(is_object_id(&ok), "{ok}");
        }
        for bad in [
            "HEAD".to_string(),
            "abc1234".into(),
            sha1[..39].to_string(),
            format!("{sha1}0"),
            "g".repeat(40),
            "é".repeat(20),
            String::new(),
        ] {
            assert!(!is_object_id(&bad), "{bad}");
        }
    }

    /// A page names a revision by its full ID as git writes it; a name, a short ID, an expression or an ID in upper
    /// case is refused with why
    #[test]
    fn a_revision_a_page_names_is_a_full_object_id_in_lower_case() {
        for id in [
            "0123456789abcdef".repeat(3)[..40].to_string(),
            "f".repeat(64),
        ] {
            assert_eq!(ObjectId::parse(&id).unwrap().as_str(), id);
            assert_eq!(ObjectId::parse(&id).unwrap().to_string(), id);
        }
        for name in [
            "HEAD",
            "main",
            "abc1234",
            "HEAD~1",
            ":/fix",
            &"A".repeat(40),
            "",
        ] {
            assert_eq!(
                ObjectId::parse(name),
                Err(crate::Error::Invalid(format!(
                    "at={name}: a revision is a full object ID"
                ))),
                "{name}"
            );
        }
    }

    /// ATM-942: a map of objects is looked up by a revision's text, and the commit git named is a task's commit whole
    #[test]
    fn an_object_is_found_by_its_text_and_is_a_tasks_commit_whole() {
        let id = ObjectId::parse(&"ab".repeat(20)).unwrap();
        let objects = std::collections::HashMap::from([(id.clone(), "a tree")]);
        assert_eq!(objects.get("ab".repeat(20).as_str()), Some(&"a tree"));
        assert_eq!(objects.get("abab"), None, "only the whole ID");
        assert_eq!(CommitSha::of(&id).as_str(), id.as_str());
    }

    #[test]
    fn task_ids_are_letters_digits_dot_underscore_dash() {
        for ok in ["T-001", "a", "T.1_x", &"a".repeat(64)] {
            assert!(valid_task_id(ok), "{ok}");
        }
        for bad in [
            "",
            "-T",
            ".T",
            "_T",
            "T/1",
            "T 1",
            "T;1",
            "é",
            &"a".repeat(65),
            "$(x)",
        ] {
            assert!(!valid_task_id(bad), "{bad}");
        }
    }

    #[test]
    fn a_release_id_is_a_short_id() {
        for bad in ["", "1 0", "a/b", &"x".repeat(65)] {
            assert!(
                ReleaseId::parse(bad)
                    .unwrap_err()
                    .to_string()
                    .ends_with(": a release ID is letters, digits, '.', '-' and '_' (at most 64)"),
                "{bad}"
            );
        }
        for ok in [&"x".repeat(64), "v1.0_rc-1"] {
            assert_eq!(ReleaseId::parse(ok).unwrap().as_str(), ok);
        }
    }

    #[test]
    fn branches_may_have_slashes_but_no_double_dot() {
        assert!(valid_branch("dev/0.32.0"));
        assert!(valid_branch(&"a".repeat(200)), "at the limit");
        assert!(!valid_branch(""));
        assert!(!valid_branch("/x"));
        assert!(!valid_branch("a;b"));
        assert!(!valid_branch("a..b"));
        assert!(!valid_branch("-x"));
        assert!(!valid_branch("a b"));
        assert!(!valid_branch(&"a".repeat(201)));
    }

    #[test]
    fn task_uuids_are_version_7_hyphenated_lower_case_and_sort_by_creation() {
        let first = new_task_uuid();
        let second = new_task_uuid();
        assert!(valid_task_uuid(&first) && valid_task_uuid(&second));
        assert_eq!(&first[14..15], "7", "version 7");
        assert!(first < second, "{first} sorts before {second}");
        let upper = first.to_uppercase();
        for bad in [
            upper.as_str(),
            &first.replace('-', ""),
            "T-1",
            "",
            &format!("{{{first}}}"),
        ] {
            assert!(!valid_task_uuid(bad), "{bad}");
        }
    }

    #[test]
    fn a_project_key_is_3_to_6_letters_and_digits() {
        for ok in ["ATM", "TaskMa", "lfb", "A1B"] {
            assert!(valid_project_key(ok), "{ok}");
        }
        for bad in ["AT", "TaskMan", "AT-M", "", "ÄTM", "A M"] {
            assert!(!valid_project_key(bad), "{bad}");
        }
        assert_eq!(task_key("ATM", 527), "ATM-527");
        assert_eq!(task_key("ATM", 1), "ATM-1", "no padding");
    }

    #[test]
    fn a_task_id_shows_as_its_text_and_is_a_short_id() {
        assert_eq!(TaskId::parse("T-1").unwrap().to_string(), "T-1");
        assert_eq!(TaskId::parse("T-1").unwrap().as_str(), "T-1");
        assert!(TaskId::new_uuid().is_uuid());
        assert!(!TaskId::parse("T-1").unwrap().is_uuid());
        for bad in ["", "T 1", "-T", "a:b"] {
            assert_eq!(
                TaskId::parse(bad).unwrap_err().to_string(),
                format!(
                    "{}: an ID is letters, digits, '.', '_' and '-', at most 64, not starting with '-'",
                    crate::quote::quoted(bad)
                )
            );
        }
    }

    #[test]
    fn a_task_key_is_a_project_key_and_a_number_as_atm_writes_it() {
        let key = TaskKey::parse("ATM-527").unwrap();
        assert_eq!((key.project().as_str(), key.number()), ("ATM", 527));
        assert_eq!(key.to_string(), "ATM-527");
        assert_eq!(
            TaskKey::new(&ProjectKey::parse("ATM").unwrap(), 1).to_string(),
            "ATM-1"
        );
        for bad in ["ATM-05", "ATM-", "T-1", "ATM-x", "ATM", ""] {
            assert!(TaskKey::parse(bad).is_err(), "{bad}");
        }
    }

    /// ADR-019: a collection with an infix puts it between the project's key and the number
    #[test]
    fn an_inbox_tasks_key_has_its_collections_infix() {
        let key = TaskKey::parse("ATM-IN-56").unwrap();
        assert_eq!(
            (key.project().as_str(), key.collection(), key.number()),
            ("ATM", crate::Collection::Inbox, 56)
        );
        assert_eq!(key.to_string(), "ATM-IN-56");
        assert_eq!(
            TaskKey::parse("atm-in-3").unwrap().collection(),
            crate::Collection::Inbox
        );
        assert_eq!(
            TaskKey::parse("ATM-527").unwrap().collection(),
            crate::Collection::Tasks
        );
        let atm = ProjectKey::parse("ATM").unwrap();
        assert_eq!(
            TaskKey::in_collection(&atm, crate::Collection::Inbox, 1).to_string(),
            "ATM-IN-1"
        );
        for bad in ["ATM-XX-5", "ATM-IN-", "IN-5", "ATM-IN-05", "A-B-IN-5"] {
            assert!(TaskKey::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_texts_a_task_names_by_their_rules() {
        assert!(Label::parse("ui-2").is_ok());
        assert_eq!(
            Label::parse("UI").unwrap_err().to_string(),
            "label 'UI': use lowercase letters, digits, - and _ (at most 32 characters)"
        );
        for ok in ["src/a.rs", "a", "docs/x y.md", "./a"] {
            assert!(ProjectPath::parse(ok).is_ok(), "{ok}");
        }
        for bad in ["", " ", "/etc/passwd", "../x", "a/../../b", "C:/x", "\\x"] {
            assert!(ProjectPath::parse(bad).is_err(), "{bad}");
        }
        let path = |p: &str| ProjectPath::parse(p).unwrap();
        assert_eq!(
            path("lib").join(&path("inner/a.md")),
            path("lib/inner/a.md")
        );
        assert_eq!(path("c").join(&path("x")), path("c/x"));
        assert_eq!(path("lib/").join(&path("a.md")), path("lib/a.md"));
        assert!(ItemId::parse("IN-3").is_ok());
        assert!(ItemId::parse("IN-0").is_err());
        assert!(CommitSha::parse("abc1234").is_ok());
        for bad in ["", "HEAD", &"a".repeat(65)] {
            assert!(CommitSha::parse(bad).is_err(), "{bad}");
        }
        assert!(TaskAlias::parse("T-001").unwrap().is_named("t-001"));
        assert!(TypeId::parse("feature").is_ok() && TypeId::parse("a b").is_err());
        assert!(PriorityId::parse("P1").is_ok() && PriorityId::parse("").is_err());
    }

    /// `<project id>:<UUID>`: a project before the first `:`, a task UUID after it; anything else is no other
    /// project's task
    #[test]
    fn another_projects_task_is_its_project_id_and_the_tasks_uuid() {
        const UUID: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a01";
        let lfb = ProjectUid::parse("lfb-id").unwrap();
        let uuid = TaskId::parse(UUID).unwrap();
        let reference = ForeignReference::parse(&format!("lfb-id:{UUID}")).unwrap();
        assert_eq!((reference.project(), reference.task()), (&lfb, &uuid));
        assert_eq!(reference.to_string(), format!("lfb-id:{UUID}"));
        assert_eq!(ForeignReference::of(&lfb, &uuid), Some(reference.clone()));
        assert_eq!(
            ForeignReference::of(&lfb, &TaskId::parse("ATM-1").unwrap()),
            None
        );
        assert_eq!(
            TaskReference::parse(&format!("lfb-id:{UUID}")).unwrap(),
            TaskReference::Foreign(reference)
        );
        assert_eq!(
            TaskReference::parse("T-1").unwrap(),
            TaskReference::Task(TaskId::parse("T-1").unwrap())
        );
        assert!(TaskReference::parse("lfb-id:ATM-1").is_err());
        // A reference is its task's ID only when it names one of this project's
        let t1 = TaskId::parse("T-1").unwrap();
        assert_eq!(TaskReference::parse("T-1").unwrap(), t1);
        assert_ne!(TaskReference::parse("T-2").unwrap(), t1);
        assert_ne!(
            TaskReference::parse(&format!("lfb-id:{UUID}")).unwrap(),
            uuid
        );
        for not_one in [
            String::new(),
            UUID.to_string(),
            format!(":{UUID}"),
            "lfb-id:ATM-1".into(),
            "lfb-id:".into(),
            format!("lfb-id:{}", UUID.to_uppercase()),
            "ATM-1".into(),
        ] {
            assert_eq!(ForeignReference::parse(&not_one), None, "{not_one}");
        }
    }
}
