//! IDs and the names agents put into shell commands (docs/security-review.md F5): kept to characters a shell doesn't
//! treat specially, as the Python atm's `common/model.py` checks them.

use std::fmt;

/// A task's ID (`T-001`). Any text a caller asks for: [`valid_task_id`] says whether a task file may hold it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TaskId(String);

impl TaskId {
    /// The ID as given.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The ID's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TaskId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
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
                crate::py::repr_str(id)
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
                crate::py::repr_str(id)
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
                crate::py::repr_str(id)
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
                crate::py::repr_str(key)
            )))
        }
    }

    /// Whether `name` names it: a key is compared in any case, as a task's key is typed.
    #[must_use]
    pub fn is_named(&self, name: &str) -> bool {
        self.0.eq_ignore_ascii_case(name)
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

        impl<'de> serde::Deserialize<'de> for $id {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = <String as serde::Deserialize>::deserialize(deserializer)?;
                Self::parse(&text).map_err(serde::de::Error::custom)
            }
        }
    };
}

text_id!(ReleaseId);
text_id!(ComponentId);
text_id!(StatusId);
text_id!(SprintId);
text_id!(ProjectUid);
text_id!(ProjectKey);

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

/// A file's format: `meta.format`, or [`LEGACY_FORMAT`] when it has none. None when `meta.format` isn't a whole number
/// of at least 1.
#[must_use]
pub fn file_format(document: &serde_json::Value) -> Option<u64> {
    match document.get("meta").and_then(|m| m.get("format")) {
        None => Some(LEGACY_FORMAT),
        Some(v) => v.as_u64().filter(|n| *n >= 1),
    }
}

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

/// Another project's task, as a task names it (ADR-007 §7): `<project id>:<UUID>`, the project by its `meta.id`, the
/// task by its UUID there.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ForeignReference {
    project: ProjectUid,
    // A task's UUID, checked where it comes in: the task's ID stays text in the task model (ATM-932)
    task: String,
}

impl ForeignReference {
    /// `reference` as another project's task. None when it isn't one: no `:`, no project before it, or no task UUID
    /// after it (a task of this project, then, or nothing).
    #[must_use]
    pub fn parse(reference: &str) -> Option<Self> {
        let (project, task) = reference.split_once(':')?;
        Self::of(&ProjectUid::parse(project).ok()?, task)
    }

    /// The task `task` (its UUID) of the project whose `meta.id` is `project`. None when `task` isn't a UUID.
    #[must_use]
    pub fn of(project: &ProjectUid, task: &str) -> Option<Self> {
        valid_task_uuid(task).then(|| Self {
            project: project.clone(),
            task: task.to_string(),
        })
    }

    /// The project's `meta.id`.
    #[must_use]
    pub fn project(&self) -> &ProjectUid {
        &self.project
    }

    /// The task's UUID in that project.
    #[must_use]
    pub fn task(&self) -> &str {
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

    /// The ID's digits.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn the_format_is_meta_format_or_1_without_one() {
        use serde_json::json;
        assert_eq!(file_format(&json!({"tasks": []})), Some(LEGACY_FORMAT));
        assert_eq!(
            file_format(&json!({"meta": {"format": 2}})),
            Some(KEYS_FORMAT)
        );
        for bad in [json!(0), json!("2"), json!(1.5), json!(-1)] {
            assert_eq!(
                file_format(&json!({"meta": {"format": bad}})),
                None,
                "{bad}"
            );
        }
    }

    #[test]
    fn a_task_id_shows_as_its_text() {
        assert_eq!(TaskId::new("T-1").to_string(), "T-1");
        assert_eq!(TaskId::new("T-1").as_str(), "T-1");
    }

    /// `<project id>:<UUID>`: a project before the first `:`, a task UUID after it; anything else is no other
    /// project's task
    #[test]
    fn another_projects_task_is_its_project_id_and_the_tasks_uuid() {
        const UUID: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a01";
        let lfb = ProjectUid::parse("lfb-id").unwrap();
        let reference = ForeignReference::parse(&format!("lfb-id:{UUID}")).unwrap();
        assert_eq!((reference.project(), reference.task()), (&lfb, UUID));
        assert_eq!(reference.to_string(), format!("lfb-id:{UUID}"));
        assert_eq!(ForeignReference::of(&lfb, UUID), Some(reference));
        assert_eq!(ForeignReference::of(&lfb, "ATM-1"), None);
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
