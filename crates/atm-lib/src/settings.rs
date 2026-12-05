//! The project's settings in `meta` (the Python atm's `lib/settings.py` and `lib/code.py`'s workflow): the workflow
//! (direct or pull-request, docs/v4/skills-and-workflows.md §1) and the logo. Each change is one change of the store.

use std::path::{Component, Path, PathBuf};

use atm_common::vocabulary::{WORKFLOW_TYPES, workflow_of};
use atm_common::{Error, Result};
use atm_db::jsongit::logo::{Logo, find_logo, logo_file, normalize};
use atm_db::working::ChangeData;
use serde_json::{Map, Value, json};

use crate::project::Project;

fn meta_of(document: &Value) -> Map<String, Value> {
    document
        .get("meta")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

fn meta_mut(document: &mut Value) -> &mut Map<String, Value> {
    if !document.get("meta").is_some_and(Value::is_object) {
        document["meta"] = json!({});
    }
    document["meta"]
        .as_object_mut()
        .expect("made an object just above")
}

/// The `meta` keys `atm db init --meta-file` sets on a project that already has its task data (ATM-669, audit L5):
/// its name and description, its settings and its vocabularies. Every other key is kept by a command of its own, or by
/// atm itself, so the file never bypasses it.
const INIT_KEYS: [&str; 16] = [
    "project",
    "description",
    "repository",
    "repository_type",
    "logo",
    "lease_minutes",
    "statuses",
    "types",
    "priorities",
    "default_priority",
    "labels",
    "components",
    "workflow",
    "archive",
    "sprint_names",
    "review",
];

/// What changes a `meta` key `--meta-file` may not set on an existing project.
fn changed_by(key: &str) -> &'static str {
    match key {
        "key" | "key_history" => {
            "atm project key set <KEY> changes it, keeping the old key as its tasks' alias"
        }
        "sprints" | "phases" => "the atm sprint commands change the sprints",
        "releases" => "the atm release commands change the releases",
        "format" | "next_number" | "next_id" | "archived" | "created" => {
            "atm keeps it itself (atm db migrate, atm task add, atm db archive)"
        }
        _ => "it isn't a project setting atm knows",
    }
}

/// `atm db init --meta-file`: merge `new`'s keys into `meta` (project, description, vocabularies, ...), creating the
/// task data when there is none, so `/atm-create-tasks` never writes the file itself. The vocabularies are checked
/// before anything is written; `meta.id` is kept. On an existing project only [`INIT_KEYS`] change; another key the
/// file gives with a new value is refused, naming what changes it, and nothing is written (one with the value the
/// project has is left as it is). Returns (created, the keys set, sorted).
///
/// # Errors
/// Vocabularies that can't work, a key an existing project's file may not change, a store error.
pub fn init_meta(project: &mut Project, new: &Map<String, Value>) -> Result<(bool, Vec<String>)> {
    let new: Map<String, Value> = new
        .iter()
        .filter(|(k, _)| *k != "id")
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut keys: Vec<String> = new.keys().cloned().collect();
    keys.sort();
    // The project's short name, its tasks' key prefix (ADR-007 §2)
    if let Some(key) = new.get("key")
        && !key.as_str().is_some_and(atm_common::ids::valid_project_key)
    {
        return Err(Error::Invalid(format!(
            "meta.key {} isn't a project key: 3 to 6 letters and digits (ATM)",
            atm_common::py::py_repr(key)
        )));
    }
    if !project.store().exists() {
        let mut meta = Map::new();
        meta.insert(
            "created".into(),
            json!(&atm_common::time::format_iso(atm_common::time::now())[..10]),
        );
        meta.extend(new);
        // A new project starts with task keys (ADR-007): its key given, else from its name
        if !meta.contains_key("key") {
            let name = meta
                .get("project")
                .and_then(Value::as_str)
                .unwrap_or_default();
            meta.insert(
                "key".into(),
                json!(atm_db::jsongit::migrate::suggested_key(name, None)),
            );
        }
        meta.insert("format".into(), json!(atm_common::ids::KEYS_FORMAT));
        meta.insert("next_number".into(), json!(1));
        let document = json!({"meta": meta, "tasks": []});
        // Refused, naming the problem, before anything is written
        atm_common::Vocabulary::of_document(&document)?;
        project.store_mut().create(&document)?;
        return Ok((true, keys));
    }
    let mut set = project.change(|work: &mut ChangeData| {
        let meta = meta_mut(&mut work.document);
        let refused: Vec<String> = new
            .iter()
            .filter(|(key, value)| !INIT_KEYS.contains(&key.as_str()) && meta.get(*key) != Some(*value))
            .map(|(key, _)| format!("meta.{key}: {}", changed_by(key)))
            .collect();
        if !refused.is_empty() {
            return Err(Error::Invalid(format!(
                "this project has its task data: --meta-file sets its name, settings and vocabularies, not {}",
                refused.join("; ")
            )));
        }
        let mut set = Vec::new();
        for (key, value) in &new {
            if INIT_KEYS.contains(&key.as_str()) {
                meta.insert(key.clone(), value.clone());
                set.push(key.clone());
            }
        }
        atm_common::Vocabulary::of_document(&work.document)?;
        Ok(set)
    })?;
    set.sort();
    Ok((false, set))
}

/// Eight random hexadecimal digits: a new project's `meta.id`.
fn random_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::hash::RandomState::new().build_hasher();
    hasher.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    hasher.write_u32(std::process::id());
    format!("{:08x}", hasher.finish() & 0xffff_ffff)
}

/// `atm db init`: give the project a `meta.id` if it has none (the dashboard keeps each project's saved view under
/// it). The new ID, if it gave one.
///
/// # Errors
/// A store error.
pub fn ensure_project_id(project: &mut Project) -> Result<Option<String>> {
    if !project.store().exists() {
        return Ok(None);
    }
    project.change(|work: &mut ChangeData| {
        let meta = meta_mut(&mut work.document);
        if meta
            .get("id")
            .and_then(Value::as_str)
            .is_some_and(|id| !id.is_empty())
        {
            return Ok(None);
        }
        let id = random_id();
        meta.insert("id".into(), json!(id));
        Ok(Some(id))
    })
}

/// What [`set_up_project`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSetup {
    /// The meta keys given: whether that made the task data, and the keys set (sorted); none when none were given.
    pub meta: Option<(bool, Vec<String>)>,
    /// The `meta.id` it gave the project, if it had none.
    pub project_id: Option<String>,
    /// The repository's web address it recorded, if it found one.
    pub repository: Option<String>,
    /// Whether the project is in a git repository.
    pub git: bool,
    /// Whether `.gitattributes` gained the merge driver's line (staged).
    pub gitattributes_added: bool,
}

/// `atm db init`'s work in the project at or above `cwd` (the CLI's, and the app's for a folder the user picked,
/// ATM-840): `meta`'s keys merged in as [`init_meta`] does (making the task data when there is none), a `meta.id`, the
/// repository's address, and atm's merge driver registered in git. Joining a workspace is the caller's.
///
/// # Errors
/// What [`init_meta`] refuses, a task folder that is a symlink or leads outside the project (I6), a project whose store
/// has no task files to maintain, a store or git error.
pub fn set_up_project(cwd: &Path, meta: Option<&Map<String, Value>>) -> Result<ProjectSetup> {
    let mut project = Project::open(cwd)?;
    let meta = match meta {
        Some(new) => {
            let done = init_meta(&mut project, new)?;
            // The task data as it is now
            project = Project::open(cwd)?;
            Some(done)
        }
        None => None,
    };
    let project_id = ensure_project_id(&mut project)?;
    let vcs = project.vcs();
    let repository = crate::code::ensure_repository(&mut project, vcs.as_ref())?;
    let setup = project
        .store_maintenance()
        .ok_or_else(|| Error::Invalid("this project's store has no task files to maintain".into()))?
        .set_up()?;
    Ok(ProjectSetup {
        meta,
        project_id,
        repository,
        git: setup.git,
        gitattributes_added: setup.gitattributes_added,
    })
}

/// `atm project workflow`: the project's workflow with its defaults, or none when none is set.
///
/// # Errors
/// A task file that can't be read, a workflow atm can't follow.
pub fn get_workflow(project: &Project) -> Result<Option<Map<String, Value>>> {
    workflow_of(&meta_of(project.store().document()?))
}

/// What `atm project workflow set` changes besides the type; what isn't given stays as it is.
#[derive(Debug, Clone, Default)]
pub struct WorkflowChange {
    /// The branch PRs target, or that direct pushes go to.
    pub base: Option<String>,
    /// Run the project's verify before pushing.
    pub verify: Option<bool>,
    /// CI fix rounds before `/atm-push` stops.
    pub max_rounds: Option<i64>,
    /// The commit message's template.
    pub commit_template: Option<String>,
    /// `forbid`, `require` (with `trailer`) or `none` (removes the rule).
    pub trailers: Option<String>,
    /// The trailer lines `require` asks for.
    pub trailer: Vec<String>,
}

/// `atm project workflow set`: its type, and what is given of the rest. Returns the workflow with its defaults.
///
/// # Errors
/// An unknown type, `--trailers require` without lines, a workflow atm can't follow.
pub fn set_workflow(
    project: &mut Project,
    workflow_type: Option<&str>,
    change: &WorkflowChange,
) -> Result<Map<String, Value>> {
    let Some(workflow_type) = workflow_type.filter(|t| WORKFLOW_TYPES.contains(t)) else {
        return Err(Error::Invalid(format!(
            "atm project workflow set needs a type: {}",
            WORKFLOW_TYPES.join(" or ")
        )));
    };
    let mut changes = Map::new();
    changes.insert("type".into(), json!(workflow_type));
    if let Some(base) = &change.base {
        changes.insert("base".into(), json!(base));
    }
    if let Some(verify) = change.verify {
        changes.insert("verify".into(), json!(verify));
    }
    if let Some(rounds) = change.max_rounds {
        changes.insert("max_rounds".into(), json!(rounds));
    }
    if let Some(template) = &change.commit_template {
        changes.insert("commit_template".into(), json!(template));
    }
    match change.trailers.as_deref() {
        Some("forbid") => {
            changes.insert("trailers".into(), json!("forbid"));
        }
        Some("require") => {
            if change.trailer.is_empty() {
                return Err(Error::Invalid(
                    "--trailers require needs at least one --trailer LINE".into(),
                ));
            }
            changes.insert("trailers".into(), json!({"require": change.trailer}));
        }
        _ => {}
    }
    let remove_trailers = change.trailers.as_deref() == Some("none");
    project.change(|work: &mut ChangeData| {
        let meta = meta_mut(&mut work.document);
        let mut workflow = meta
            .get("workflow")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for (key, value) in &changes {
            workflow.insert(key.clone(), value.clone());
        }
        if remove_trailers {
            workflow.shift_remove("trailers");
        }
        meta.insert("workflow".into(), Value::Object(workflow));
        // Checked before anything is written
        Ok(workflow_of(meta)?.unwrap_or_default())
    })
}

/// The project's root, where its logo is looked for; none for a store without a working copy.
fn root_of(project: &Project) -> Option<PathBuf> {
    project.store().working_copy().map(Path::to_path_buf)
}

/// `atm project logo`: the logo the project has (set or found), and what `meta.logo` says.
///
/// # Errors
/// A task file that can't be read.
pub fn get_logo(project: &Project) -> Result<(Option<Logo>, Value)> {
    let meta = meta_of(project.store().document()?);
    let found = root_of(project).and_then(|root| find_logo(&root, &meta));
    Ok((found, meta.get("logo").cloned().unwrap_or(Value::Null)))
}

/// `path` relative to `base`, as Python's `relpath` gives it (both absolute; no links read).
fn relative_to(path: &Path, base: &Path) -> String {
    let (path, base): (Vec<Component>, Vec<Component>) =
        (path.components().collect(), base.components().collect());
    let common = path.iter().zip(&base).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> = vec!["..".into(); base.len() - common];
    parts.extend(
        path[common..]
            .iter()
            .map(|c| c.as_os_str().to_string_lossy().into_owned()),
    );
    if parts.is_empty() {
        ".".into()
    } else {
        parts.join("/")
    }
}

/// `atm project logo set`: `meta.logo` becomes the image at `path` (absolute, or relative to `cwd`, where atm runs),
/// kept relative to the project's working copy. Returns the path kept.
///
/// # Errors
/// An image the dashboard can't be given (not an SVG, PNG, WebP or ICO, outside the project, missing, too large).
pub fn set_logo(project: &mut Project, path: &str, cwd: &Path) -> Result<String> {
    let relative = match root_of(project) {
        Some(root) => {
            // atm-common's `canonical`: on Windows without `\\?\`, so it compares with the paths under it
            let real_root = atm_common::pathtext::canonical(&root).unwrap_or(root);
            let relative = relative_to(&normalize(&cwd.join(path)), &real_root);
            logo_file(&real_root, &relative)?;
            relative
        }
        None => path.to_string(),
    };
    project.change(|work: &mut ChangeData| {
        meta_mut(&mut work.document).insert("logo".into(), json!(relative));
        Ok(())
    })?;
    Ok(relative)
}

/// `atm project logo unset`: remove `meta.logo`. Returns whether one was set.
///
/// # Errors
/// A store error.
pub fn unset_logo(project: &mut Project) -> Result<bool> {
    project.change(|work: &mut ChangeData| {
        Ok(meta_mut(&mut work.document).shift_remove("logo").is_some())
    })
}

/// One of a project's vocabularies (T-500).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VocabList {
    /// `meta.statuses`: a task's `status`.
    Status,
    /// `meta.types`: a task's `type`.
    Type,
    /// `meta.priorities`: a task's `priority`, and `meta.default_priority`.
    Priority,
}

impl VocabList {
    /// The list in `meta`.
    #[must_use]
    pub const fn meta_key(self) -> &'static str {
        match self {
            Self::Status => "statuses",
            Self::Type => "types",
            Self::Priority => "priorities",
        }
    }

    /// The task field that names an entry.
    #[must_use]
    pub const fn task_field(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Type => "type",
            Self::Priority => "priority",
        }
    }
}

/// What renaming a vocabulary entry changed: its ID and label after, and how many tasks follow it.
#[derive(Debug, Clone, PartialEq)]
pub struct RenamedTerm {
    /// Its ID before.
    pub from: String,
    /// Its ID now (the same when only its label changed).
    pub to: String,
    /// Its label now.
    pub label: Value,
    /// The tasks in tasks.json that use it.
    pub tasks: usize,
    /// The archived tasks that use it.
    pub archived: usize,
}

/// The tasks in `list` whose `field` is `from` get `to`; how many.
fn rename_field(list: Option<&mut Vec<Value>>, field: &str, from: &str, to: &str) -> usize {
    let mut n = 0;
    for task in list.into_iter().flatten().filter_map(Value::as_object_mut) {
        if task.get(field).and_then(Value::as_str) == Some(from) {
            task.insert(field.into(), json!(to));
            n += 1;
        }
    }
    n
}

/// What [`set_project_key`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeySet {
    /// The key before (none for a project without one).
    pub from: Option<String>,
    /// The key now.
    pub to: String,
    /// The earlier keys, oldest first, that still find tasks (`meta.key_history`).
    pub history: Vec<String>,
}

/// `atm project key set` (ADR-007 §6): the project's short name, its tasks' key prefix, becomes `key` (3 to 6
/// letters and digits). In a keys-format file the old key moves onto `meta.key_history`, so its keys still find their
/// tasks; numbers and references don't change, only how keys read. A key going back to one in the history leaves it.
/// A legacy file just records it, for its migration to use.
///
/// # Errors
/// A key that isn't 3 to 6 letters and digits; the same key it has.
pub fn set_project_key(project: &mut Project, key: &str) -> Result<KeySet> {
    let key = atm_common::py::strip(key).to_string();
    if !atm_common::ids::valid_project_key(&key) {
        return Err(Error::Invalid(format!(
            "{} isn't a project key: 3 to 6 letters and digits (ATM)",
            atm_common::py::repr_str(&key)
        )));
    }
    project.change(|work: &mut ChangeData| {
        let keyed = atm_common::keys::keys_format(&work.document);
        if !work.document.get("meta").is_some_and(Value::is_object) {
            work.document["meta"] = json!({});
        }
        let Some(meta) = work.document["meta"].as_object_mut() else {
            return Err(Error::failed("meta isn't an object"));
        };
        let from = meta.get("key").and_then(Value::as_str).map(String::from);
        if from.as_deref() == Some(key.as_str()) {
            return Err(Error::Invalid(format!(
                "the project's key is {key} already"
            )));
        }
        let mut history: Vec<String> = meta
            .get("key_history")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|h| !h.eq_ignore_ascii_case(&key))
            .map(String::from)
            .collect();
        if keyed
            && let Some(old) = &from
            && !old.eq_ignore_ascii_case(&key)
            && !history.iter().any(|h| h.eq_ignore_ascii_case(old))
        {
            history.push(old.clone());
        }
        meta.insert("key".into(), json!(key));
        if history.is_empty() {
            meta.shift_remove("key_history");
        } else {
            meta.insert("key_history".into(), json!(history));
        }
        Ok(KeySet {
            from: from.clone(),
            to: key.clone(),
            history: history.clone(),
        })
    })
}

/// `atm project vocab rename` (T-500): an entry of the statuses, types or priorities gets the ID `new` (and, given, the
/// label `label`); every task using it follows, in tasks.json and the archive, and `meta.default_priority`. A project on
/// the defaults gets the list written into `meta`, the entry renamed in it. A task's `updated_at` stays.
///
/// # Errors
/// An unknown entry, an ID another entry has, nothing to change, a list the vocabulary check refuses.
pub fn rename_term(
    project: &mut Project,
    list: VocabList,
    from: &str,
    new: Option<&str>,
    label: Option<&str>,
) -> Result<RenamedTerm> {
    let to = new.map_or(from, atm_common::py::strip).to_string();
    if to.is_empty() {
        return Err(Error::Invalid("the new ID is empty".into()));
    }
    if to == from && label.is_none() {
        return Err(Error::Invalid(format!(
            "nothing to change: give a new ID or --label for {from}"
        )));
    }
    project.change(|work: &mut ChangeData| {
        let vocab = atm_common::Vocabulary::of_document(&work.document)?;
        // The list as it is in effect: meta's, else the defaults, as objects
        let entries: Vec<Map<String, Value>> = match list {
            VocabList::Status => vocab
                .statuses
                .iter()
                .map(|s| {
                    let mut m = Map::new();
                    m.insert("id".into(), json!(s.id));
                    m.insert("label".into(), s.label.clone());
                    m.insert("kind".into(), json!(s.kind.as_str()));
                    m
                })
                .collect(),
            VocabList::Type | VocabList::Priority => {
                let terms = if list == VocabList::Type {
                    &vocab.types
                } else {
                    &vocab.priorities
                };
                terms
                    .iter()
                    .map(|t| {
                        let mut m = Map::new();
                        m.insert("id".into(), json!(t.id));
                        m.insert("label".into(), t.label.clone());
                        m
                    })
                    .collect()
            }
        };
        let ids: Vec<&str> = entries
            .iter()
            .filter_map(|e| e.get("id").and_then(Value::as_str))
            .collect();
        let Some(at) = ids.iter().position(|id| *id == from) else {
            return Err(Error::Invalid(format!(
                "no {} {from}; the {}: {}",
                list.task_field(),
                list.meta_key(),
                ids.join(", ")
            )));
        };
        if to != from && ids.contains(&to.as_str()) {
            return Err(Error::Invalid(format!(
                "there is already a {} {to}",
                list.task_field()
            )));
        }
        let mut entries = entries;
        entries[at].insert("id".into(), json!(to));
        if let Some(label) = label {
            entries[at].insert("label".into(), json!(label));
        }
        let renamed_label = entries[at].get("label").cloned().unwrap_or(Value::Null);
        let meta = meta_mut(&mut work.document);
        let written = renamed_in_place(meta.get(list.meta_key()), from, &to, label)
            .unwrap_or_else(|| Value::Array(entries.into_iter().map(Value::Object).collect()));
        meta.insert(list.meta_key().into(), written);
        if list == VocabList::Priority && vocab.default_priority == from {
            meta.insert("default_priority".into(), json!(to));
        }
        let field = list.task_field();
        let (tasks, archived) =
            crate::lookup::in_both(work, |list| rename_field(list, field, from, &to))?;
        atm_common::Vocabulary::of_document(&work.document)?;
        Ok(RenamedTerm {
            from: from.to_string(),
            to: to.clone(),
            label: renamed_label,
            tasks,
            archived,
        })
    })
}

/// The project's own list `stored`, entry `from` renamed `to` (and labeled `label`) in place: every other key of it,
/// and every other entry, kept as they are (ATM-669, audit L5: rebuilt from `id`, `label` and `kind`, an entry lost the
/// rest). None when the project has no such list of its own, or `from` isn't in it (the defaults are in effect).
fn renamed_in_place(
    stored: Option<&Value>,
    from: &str,
    to: &str,
    label: Option<&str>,
) -> Option<Value> {
    let entry_id = |e: &Value| {
        e.as_str()
            .or_else(|| e.get("id").and_then(Value::as_str))
            .map(String::from)
    };
    let mut items = stored?.as_array()?.clone();
    let entry = items
        .iter_mut()
        .find(|e| entry_id(e).as_deref() == Some(from))?;
    match entry {
        Value::Object(m) => {
            m.insert("id".into(), json!(to));
            if let Some(label) = label {
                m.insert("label".into(), json!(label));
            }
        }
        _ => *entry = label.map_or_else(|| json!(to), |l| json!({"id": to, "label": l})),
    }
    Some(Value::Array(items))
}

#[cfg(test)]
mod tests {
    use super::{relative_to, renamed_in_place};
    use serde_json::json;

    #[test]
    fn a_renamed_entry_keeps_its_other_keys_and_so_do_the_others() {
        let stored = json!([
            { "id": "todo", "label": "To Do", "kind": "todo", "color": "#999" },
            { "id": "doing", "label": "Doing", "kind": "active", "hint": "work" },
            "plain",
        ]);
        assert_eq!(
            renamed_in_place(Some(&stored), "doing", "wip", Some("WIP")),
            Some(json!([
                { "id": "todo", "label": "To Do", "kind": "todo", "color": "#999" },
                { "id": "wip", "label": "WIP", "kind": "active", "hint": "work" },
                "plain",
            ]))
        );
        // A plain entry stays plain, or takes the label given
        assert_eq!(
            renamed_in_place(Some(&stored), "plain", "simple", None).unwrap()[2],
            json!("simple")
        );
        assert_eq!(
            renamed_in_place(Some(&stored), "plain", "simple", Some("Simple")).unwrap()[2],
            json!({ "id": "simple", "label": "Simple" })
        );
        // Not the project's own, or not in it: the defaults are in effect
        assert_eq!(renamed_in_place(None, "doing", "wip", None), None);
        assert_eq!(renamed_in_place(Some(&stored), "gone", "wip", None), None);
    }
    use std::path::Path;

    #[test]
    fn a_path_is_made_relative_as_relpath_does() {
        assert_eq!(
            relative_to(Path::new("/p/assets/logo.svg"), Path::new("/p")),
            "assets/logo.svg"
        );
        assert_eq!(
            relative_to(Path::new("/q/logo.svg"), Path::new("/p")),
            "../q/logo.svg"
        );
        assert_eq!(relative_to(Path::new("/p"), Path::new("/p")), ".");
    }
}
