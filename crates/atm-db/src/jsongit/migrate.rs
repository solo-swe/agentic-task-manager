//! `atm db migrate`, the JSON-in-git store's migrations of old layouts:
//! move a legacy `tasks.json` into the task folder and set the folder up (`.gitignore`, merge driver), clean up after
//! per-project dashboards (0.10.0-0.14.0: the dashboard now comes from the plugin, served by `atm service` for all
//! projects), and bring old task data up to date (finish times, phases to sprints, `with: user`, the inbox's own file
//! rewritten as the inbox collection's tasks: ADR-019, ATM-1170). Never commits.

mod inbox;
mod keys;

use std::path::Path;
use std::time::Duration;

use atm_common::{PathText, Processes};

use atm_common::archive::archive_hint;
use atm_common::home::write_text_atomic;
use atm_common::json_text::to_json;
use atm_common::{Error, Instant, Kind, Result, ServerRecord, Vocabulary};
use serde_json::{Map, Value, json};

use super::claims::{CLAIMS_SNAPSHOT, read_store, write_claims_snapshot};
use super::files::{archive_document, load_stored};
use super::lock::lock;
use super::paths::{DASHBOARD_FILE, Paths, legacy_files};
use super::phases::phases_to_sprints;
use super::setup::{ensure_merge_driver, in_git, is_tracked, rel, stage};
use super::stored::{as_text, kind_of, vocabulary_of};

pub use keys::{KeysReport, migrated_uuid, to_keys_format};

/// What the phase migration did, said once (it doesn't run again).
#[must_use]
pub fn describe_sprints_from_phases(sprints: &[Value]) -> Vec<String> {
    if sprints.is_empty() {
        return vec!["Moved the tasks' phases to their sprints (staged, not committed).".into()];
    }
    let ids = |state: &str| -> Vec<String> {
        sprints
            .iter()
            .filter(|s| s["state"] == state)
            .filter_map(|s| s["id"].as_str().map(String::from))
            .collect()
    };
    let (closed, planned) = (ids("closed"), ids("planned"));
    let count = if sprints.len() == 1 {
        "1 phase".to_string()
    } else {
        format!("{} phases", sprints.len())
    };
    let mut lines = vec![format!(
        "Phases are now sprints: turned {count} into sprints (staged, not committed)."
    )];
    if !closed.is_empty() {
        lines.push(format!(
            "Closed (all their tasks finished): {}.",
            closed.join(", ")
        ));
    }
    if !planned.is_empty() {
        lines.push(format!("Planned: {}.", planned.join(", ")));
        lines.push("None is active yet: plan one with /atm-plan-sprint.".into());
    }
    lines
}

/// The first task-keys migration (ADR-007 §6, [`to_keys_format`]) on the files, under the task folder's lock and the
/// claims store's: `tasks.json`, the archive and the claims store rewritten, the task files staged in git (not
/// committed). None when the file is in the keys format already (nothing written).
///
/// # Errors
/// When the files can't be read (the task file strictly) or written.
pub fn migrate_to_keys(paths: &Paths) -> Result<Option<KeysReport>> {
    let report = {
        let _locks = super::claims::locked_with_claims(paths)?;
        let mut document = load_stored(paths)?.document;
        let mut archived = archive_document(paths)?;
        let before = super::claims::load_store(paths)?;
        // A migration works on the stored object, as the file has it
        // The record is written as an object
        let mut stored = json!(before).as_object().cloned().unwrap_or_default();
        let Some(report) = to_keys_format(&mut document, &mut archived, &mut stored) else {
            return Ok(None);
        };
        let store: atm_common::CoordinationRecord =
            serde_json::from_value(Value::Object(stored)).unwrap_or_default();
        vocabulary_of(&document)?;
        write_json(&paths.tasks, &document)?;
        let archive = paths.archive();
        if archive.is_file() {
            write_json(&archive, &archived)?;
        }
        if store != before {
            super::claims::write_store(paths, &store)?;
        }
        report
    };
    if in_git(paths) {
        let archive = paths.archive();
        let mut files: Vec<&Path> = vec![&paths.tasks];
        if archive.is_file() {
            files.push(&archive);
        }
        stage(paths, &files);
    }
    Ok(Some(report))
}

/// What the task-keys migration did, in words.
#[must_use]
pub fn describe_keys_migration(report: &KeysReport) -> Vec<String> {
    let mut lines = vec![format!(
        "Task keys: {} tasks ({} archived) are stored by UUID now and shown as {}-<number>, keeping their numbers{} \
         (staged, not committed).",
        report.tasks,
        report.archived,
        report.key,
        report
            .old_prefix
            .as_ref()
            .map(|p| format!("; {p}-<number> still finds each"))
            .unwrap_or_default()
    )];
    for (old, number) in &report.renumbered {
        lines.push(format!(
            "  {old} is {}-{number} (its old ID still finds it)",
            report.key
        ));
    }
    lines
}

/// Runtime files in the task folder that must not be committed (the dashboard and server files are from before
/// 0.15.0; they stay listed so leftovers stay out of git).
const IGNORED: [&str; 6] = [
    "tasks-dashboard.html",
    ".server.json",
    ".server.log",
    "claims.json",
    "claims-store.json",
    ".lock/",
];
const OLD_SERVER_RECORD: &str = ".server.json";
const OLD_SERVER_LOG: &str = ".server.log";
/// Recorded in `meta.migrations` once `interactive` labels became `with: user`.
const WITH_USER_MIGRATION: &str = "interactive-label";

fn failed(path: &Path, e: &std::io::Error) -> Error {
    Error::failed(format!("{}: {e}", path.shown()))
}

fn write_json(path: &Path, value: &Value) -> Result<()> {
    write_text_atomic(path, &(to_json(value) + "\n")).map_err(|e| failed(path, &e))
}

/// Whether the file is owned by `user`, the user running atm.
#[cfg(unix)]
fn owned_by(path: &Path, user: Option<u32>) -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path).is_ok_and(|meta| user == Some(meta.uid()))
}

/// Without user IDs (Windows), no file counts as the user's: an old server is never contacted there.
#[cfg(not(unix))]
fn owned_by(_path: &Path, _user: Option<u32>) -> bool {
    false
}

/// Whether an old server record is one atm wrote here: owned by the user running atm and not tracked by git (atm
/// always kept it out of git). A record that came with the repository is only deleted: atm never contacts its port or
/// signals its pid (docs/security-review.md F14).
fn written_by_atm(paths: &Paths, path: &Path, processes: &dyn Processes) -> bool {
    owned_by(path, processes.user()) && !is_tracked(paths, path)
}

/// How long the old server on a recorded port has to say who it is.
const WHOAMI_WAIT: Duration = Duration::from_secs(1);

/// Per-project dashboards (0.10.0-0.14.0): delete the project's copy of the dashboard, stop its server if one still
/// runs (only when whoami confirms it serves this folder: a SIGTERM), and remove the server's record and log. What was
/// done (`{dashboard, server}`), or none when there was nothing left.
fn clean_up_old_dashboard(paths: &Paths, processes: &dyn Processes) -> Result<Option<Value>> {
    let task_dir = &paths.dir;
    let copy = task_dir.join(DASHBOARD_FILE);
    let removed = copy.is_file();
    if removed {
        std::fs::remove_file(&copy).map_err(|e| failed(&copy, &e))?;
    }
    let mut stopped = None;
    let record_path = task_dir.join(OLD_SERVER_RECORD);
    let record = if written_by_atm(paths, &record_path, processes) {
        std::fs::read_to_string(&record_path).ok()
    } else {
        None
    };
    let recorded = record
        .as_deref()
        .and_then(ServerRecord::parse)
        .map(|record| record.server);
    if let Some(recorded) = recorded
        && let Some(info) = processes.whoami(recorded.port, WHOAMI_WAIT)
    {
        let folder = task_dir.shown();
        if info.folder.as_deref() == Some(folder.as_str())
            && info.pid == recorded.pid
            && processes.signal(recorded.pid, false)
        {
            stopped = Some(recorded.pid);
        }
    }
    let mut had_files = false;
    for name in [OLD_SERVER_RECORD, OLD_SERVER_LOG] {
        let p = task_dir.join(name);
        if std::fs::symlink_metadata(&p).is_ok() {
            std::fs::remove_file(&p).map_err(|e| failed(&p, &e))?;
            had_files = true;
        }
    }
    if !(removed || stopped.is_some() || had_files) {
        return Ok(None);
    }
    Ok(Some(json!({"dashboard": removed, "server": stopped})))
}

/// The field a finished task's finish time goes in, by its status's kind.
fn finish_field(vocab: &Vocabulary, task: &Value) -> Option<&'static str> {
    match kind_of(vocab, task.get("status"))? {
        Kind::Done => Some("completed_at"),
        Kind::Skipped => Some("skipped_at"),
        _ => None,
    }
}

/// Whether a stored field holds text, not empty: a time, a `with`, a sprint.
fn is_text(value: Option<&Value>) -> bool {
    value
        .and_then(Value::as_str)
        .is_some_and(|text| !text.is_empty())
}

/// Give the finished tasks without a finish time their `updated_at`; how many it filled in.
fn fill_finish_times(vocab: &Vocabulary, tasks: &mut [Value]) -> usize {
    let mut filled = 0;
    for task in tasks.iter_mut().filter(|t| t.is_object()) {
        let Some(field) = finish_field(vocab, task) else {
            continue;
        };
        if is_text(task.get(field)) {
            continue;
        }
        let Some(updated) = task.get("updated_at").filter(|u| is_text(Some(u))).cloned() else {
            continue;
        };
        task[field] = updated;
        filled += 1;
    }
    filled
}

fn tasks_mut(document: &mut Value) -> &mut Vec<Value> {
    if !document["tasks"].is_array() {
        document["tasks"] = json!([]);
    }
    document["tasks"]
        .as_array_mut()
        .expect("made a list just above")
}

/// Finished tasks without a finish time get their `updated_at`, which is what the dashboard showed for them anyway,
/// so a later edit (which moves `updated_at`) doesn't move them in time. In `tasks.json` and the archive; once per
/// task. How many tasks were filled in.
fn backfill_finish_times(paths: &Paths) -> Result<usize> {
    let precheck = || -> Result<bool> {
        let loaded = load_stored(paths)?;
        let vocab = &loaded.vocabulary;
        let mut tasks = loaded.document["tasks"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut archived = archive_document(paths)?["tasks"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        Ok(fill_finish_times(vocab, &mut tasks) + fill_finish_times(vocab, &mut archived) > 0)
    };
    // An unreadable file: the command the skill runs next reports the problem
    if !precheck().unwrap_or(false) {
        return Ok(0);
    }
    let _lock = lock(&paths.dir, None)?;
    let loaded = load_stored(paths)?;
    let vocab = loaded.vocabulary;
    let mut document = loaded.document;
    let mut filled = fill_finish_times(&vocab, tasks_mut(&mut document));
    if filled > 0 {
        write_json(&paths.tasks, &document)?;
    }
    let archive = paths.archive();
    if archive.is_file() {
        let mut archived = archive_document(paths)?;
        let more = fill_finish_times(&vocab, tasks_mut(&mut archived));
        if more > 0 {
            write_json(&archive, &archived)?;
            filled += more;
        }
    }
    Ok(filled)
}

fn has_phases(document: &Value, archive: &Value) -> bool {
    document
        .get("meta")
        .and_then(|m| m.get("phases"))
        .and_then(Value::as_array)
        .is_some_and(|phases| !phases.is_empty())
        || [document, archive].iter().any(|d| {
            d["tasks"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|t| t.get("phase").is_some())
        })
}

/// [`phases_to_sprints`] on the files under the lock at `now`, staging them in git (not committing). The sprints it
/// added, or none when there was nothing to convert.
fn migrate_phases(paths: &Paths, now: Instant) -> Result<Option<Vec<Value>>> {
    let precheck = || -> Result<bool> {
        Ok(has_phases(
            &load_stored(paths)?.document,
            &archive_document(paths)?,
        ))
    };
    if !precheck().unwrap_or(false) {
        return Ok(None);
    }
    let archive = paths.archive();
    let written = {
        let _lock = lock(&paths.dir, None)?;
        let loaded = load_stored(paths)?;
        let mut document = loaded.document;
        let mut archived = archive_document(paths)?;
        let added = phases_to_sprints(
            &mut document,
            tasks_mut(&mut archived),
            &loaded.vocabulary,
            now,
        );
        if let Some(meta) = archived.get_mut("meta").and_then(Value::as_object_mut) {
            meta.shift_remove("phases");
        }
        vocabulary_of(&document)?;
        write_json(&paths.tasks, &document)?;
        let mut written = vec![paths.tasks.clone()];
        if archive.is_file() {
            write_json(&archive, &archived)?;
            written.push(archive.clone());
        }
        (written, added)
    };
    if in_git(paths) {
        let files: Vec<&Path> = written.0.iter().map(std::path::PathBuf::as_path).collect();
        stage(paths, &files);
    }
    Ok(Some(written.1))
}

/// What a merge renumbered (ADR-009: a clash moved a task to the next free number, `meta.renumbered`), said once:
/// taken out of `tasks.json`, the list given back. None when nothing moved.
fn take_renumbered(paths: &Paths) -> Result<Vec<Value>> {
    let listed = |document: &Value| {
        document
            .pointer("/meta/renumbered")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    // A file that can't be read: nothing to say here (the command the skill runs next reports the problem)
    if load_stored(paths).map_or(true, |loaded| listed(&loaded.document).is_empty()) {
        return Ok(Vec::new());
    }
    let moved = {
        let _lock = lock(&paths.dir, None)?;
        let mut document = load_stored(paths)?.document;
        let moved = listed(&document);
        if let Some(meta) = document.get_mut("meta").and_then(Value::as_object_mut) {
            meta.shift_remove("renumbered");
        }
        write_json(&paths.tasks, &document)?;
        moved
    };
    if in_git(paths) {
        stage(paths, &[&paths.tasks]);
    }
    Ok(moved)
}

/// How many tasks of the list carry `key_final` (ADR-007's provisional keys, gone with ADR-009).
fn with_key_final(tasks: &[Value]) -> usize {
    tasks
        .iter()
        .filter(|t| t.get("key_final").is_some())
        .count()
}

/// ADR-009: keys are plain from creation, so `key_final` leaves every task of `tasks.json` and the archive, once (a file
/// without it is left as it is). How many tasks it was dropped from.
fn drop_key_final(paths: &Paths) -> Result<usize> {
    let count = |document: &Value| {
        with_key_final(document["tasks"].as_array().map_or(&[][..], Vec::as_slice))
    };
    let precheck = || -> Result<usize> {
        Ok(count(&load_stored(paths)?.document) + count(&archive_document(paths)?))
    };
    if precheck().unwrap_or(0) == 0 {
        return Ok(0);
    }
    let archive = paths.archive();
    let (written, dropped) = {
        let _lock = lock(&paths.dir, None)?;
        let mut document = load_stored(paths)?.document;
        let mut archived = archive_document(paths)?;
        let dropped = count(&document) + count(&archived);
        let strip = |tasks: &mut [Value]| {
            for task in tasks.iter_mut().filter_map(Value::as_object_mut) {
                task.shift_remove("key_final");
            }
        };
        if let Some(tasks) = document["tasks"].as_array_mut() {
            strip(tasks);
        }
        strip(tasks_mut(&mut archived));
        write_json(&paths.tasks, &document)?;
        let mut written = vec![paths.tasks.clone()];
        if archive.is_file() {
            write_json(&archive, &archived)?;
            written.push(archive.clone());
        }
        (written, dropped)
    };
    if in_git(paths) {
        let files: Vec<&Path> = written.iter().map(std::path::PathBuf::as_path).collect();
        stage(paths, &files);
    }
    Ok(dropped)
}

/// The unfinished tasks labeled `interactive` without a `with`, unless the migration ran already.
fn interactive_tasks(document: &Value, vocab: &Vocabulary) -> Vec<usize> {
    let done = document
        .get("meta")
        .and_then(|m| m.get("migrations"))
        .and_then(Value::as_array)
        .is_some_and(|m| m.iter().any(|x| x == WITH_USER_MIGRATION));
    if done {
        return Vec::new();
    }
    document["tasks"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter(|(_, t)| {
            t.is_object()
                && t.get("labels")
                    .and_then(Value::as_array)
                    .is_some_and(|l| l.iter().any(|x| x == "interactive"))
                && !is_text(t.get("with"))
                && !matches!(
                    kind_of(vocab, t.get("status")),
                    Some(Kind::Done | Kind::Skipped)
                )
        })
        .map(|(i, _)| i)
        .collect()
}

/// Tasks labeled `interactive` (work done with the user, T-240) get `with: user` (SR-6.5), once: the change is
/// recorded in `meta.migrations`, so a `with` taken off later isn't put back. The label stays. Only unfinished tasks
/// in `tasks.json`; nothing is written when none has the label. How many tasks it changed.
fn migrate_interactive(paths: &Paths) -> Result<usize> {
    let precheck = || -> Result<bool> {
        let loaded = load_stored(paths)?;
        Ok(!interactive_tasks(&loaded.document, &loaded.vocabulary).is_empty())
    };
    if !precheck().unwrap_or(false) {
        return Ok(0);
    }
    let count = {
        let _lock = lock(&paths.dir, None)?;
        let loaded = load_stored(paths)?;
        let mut document = loaded.document;
        let found = interactive_tasks(&document, &loaded.vocabulary);
        for &i in &found {
            document["tasks"][i]["with"] = json!("user");
        }
        if !document.get("meta").is_some_and(Value::is_object) {
            document["meta"] = json!({});
        }
        let mut migrations = document["meta"]
            .get("migrations")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        migrations.push(json!(WITH_USER_MIGRATION));
        document["meta"]["migrations"] = Value::Array(migrations);
        write_json(&paths.tasks, &document)?;
        found.len()
    };
    if in_git(paths) {
        stage(paths, &[&paths.tasks]);
    }
    Ok(count)
}

/// The migration that moves the `interactive` label to `with: user` (ATM-721), recorded in `meta.migrations`.
const LABEL_MOVED_MIGRATION: &str = "interactive-label-moved";

/// Move the label `interactive` to `with: user` on `tasks` (ATM-721, decision 1: `with: user` alone says the work was
/// done with the user): each task with the label loses it, and gets `with: user` unless it has a `with`. How many.
fn move_interactive_label(tasks: &mut [Value]) -> usize {
    let mut moved = 0;
    for task in tasks.iter_mut().filter_map(Value::as_object_mut) {
        let Some(Value::Array(labels)) = task.get_mut("labels") else {
            continue;
        };
        let before = labels.len();
        labels.retain(|l| l != "interactive");
        if labels.len() == before {
            continue;
        }
        if labels.is_empty() {
            task.shift_remove("labels");
        }
        if !is_text(task.get("with")) {
            task.insert("with".into(), json!("user"));
        }
        moved += 1;
    }
    moved
}

/// Whether the label move ran already (`meta.migrations`).
fn label_moved(document: &Value) -> bool {
    document
        .pointer("/meta/migrations")
        .and_then(Value::as_array)
        .is_some_and(|m| m.iter().any(|x| x == LABEL_MOVED_MIGRATION))
}

/// [`move_interactive_label`] on `tasks.json` and the archive, finished tasks too, once: the change is recorded in
/// `meta.migrations`, so the label put back later stays. Nothing is written when no task has the label. How many tasks.
fn migrate_interactive_label(paths: &Paths) -> Result<usize> {
    let has_label = |document: &Value| {
        document["tasks"].as_array().into_iter().flatten().any(|t| {
            t.get("labels")
                .and_then(Value::as_array)
                .is_some_and(|l| l.iter().any(|x| x == "interactive"))
        })
    };
    let precheck = || -> Result<bool> {
        let document = load_stored(paths)?.document;
        Ok(!label_moved(&document)
            && (has_label(&document) || has_label(&archive_document(paths)?)))
    };
    if !precheck().unwrap_or(false) {
        return Ok(0);
    }
    let archive = paths.archive();
    let (written, moved) = {
        let _lock = lock(&paths.dir, None)?;
        let mut document = load_stored(paths)?.document;
        let mut archived = archive_document(paths)?;
        let mut moved = move_interactive_label(tasks_mut(&mut document));
        let in_archive = move_interactive_label(tasks_mut(&mut archived));
        moved += in_archive;
        if !document.get("meta").is_some_and(Value::is_object) {
            document["meta"] = json!({});
        }
        let mut migrations = document["meta"]
            .get("migrations")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        migrations.push(json!(LABEL_MOVED_MIGRATION));
        document["meta"]["migrations"] = Value::Array(migrations);
        write_json(&paths.tasks, &document)?;
        let mut written = vec![paths.tasks.clone()];
        if in_archive > 0 && archive.is_file() {
            write_json(&archive, &archived)?;
            written.push(archive.clone());
        }
        (written, moved)
    };
    if in_git(paths) {
        let files: Vec<&Path> = written.iter().map(std::path::PathBuf::as_path).collect();
        stage(paths, &files);
    }
    Ok(moved)
}

/// The task folder's own files, each made or brought up to date: its `.gitignore`, its config file, git's merge driver
/// and the claims snapshot. What changed goes in `result`.
fn set_up_folder(paths: &Paths, result: &mut Map<String, Value>) -> Result<()> {
    if ensure_gitignore(&paths.dir)? {
        result.insert("gitignore_updated".into(), json!(true));
        if in_git(paths) {
            stage(paths, &[&paths.dir.join(".gitignore")]);
        }
    }
    if ensure_project_config(&paths.dir)? {
        let staged = in_git(paths);
        if staged {
            stage(paths, &[&paths.dir.join(crate::open::CONFIG_FILE)]);
        }
        result.insert("config_created".into(), json!({"staged": staged}));
    }
    let readme = crate::readme::ensure_readme(&paths.dir)?;
    if readme != crate::readme::ReadmeState::Current {
        let staged = in_git(paths);
        if staged {
            stage(paths, &[&paths.dir.join(crate::readme::README_FILE)]);
        }
        result.insert("readme".into(), json!({"was": readme, "staged": staged}));
    }
    result.insert(
        "merge_driver_updated".into(),
        json!(ensure_merge_driver(paths)?),
    );
    if !paths.dir.join(CLAIMS_SNAPSHOT).exists() {
        // So the dashboard finds the file from the start instead of logging a 404 on every refresh
        write_claims_snapshot(paths, &read_store(paths))?;
    }
    Ok(())
}

/// Give the project its config file (ADR-013 §5) when it has none, saying the defaults, so its configuration has a
/// place everyone working on it sees. One that is there is left as it is. Whether it was written.
fn ensure_project_config(task_dir: &Path) -> Result<bool> {
    let p = task_dir.join(crate::open::CONFIG_FILE);
    if std::fs::symlink_metadata(&p).is_ok() {
        return Ok(false);
    }
    write_text_atomic(&p, &default_config_text()).map_err(|e| failed(&p, &e))?;
    Ok(true)
}

/// The config file a project gets when it has none (`atm db migrate`): the defaults, said, this store among them.
#[must_use]
pub fn default_config_text() -> String {
    use atm_common::project_config::{REVIEWS_KEY, STORE_KEY, VCS_KEY};
    format!(
        "# This project's atm configuration (ADR-013): the same for everyone working on it.\n\
         # Where its tasks are kept, its version control, and where its reviews are kept.\n\
         {STORE_KEY} = {}\n\
         {VCS_KEY} = git\n\
         {REVIEWS_KEY} = folder\n",
        super::JsonGitStore::KEY
    )
}

/// Add any missing runtime entries to the folder's `.gitignore`, keeping the user's lines. Whether it changed.
fn ensure_gitignore(task_dir: &Path) -> Result<bool> {
    let p = task_dir.join(".gitignore");
    let mut text = std::fs::read_to_string(&p).unwrap_or_default();
    let missing: Vec<&str> = IGNORED
        .into_iter()
        .filter(|entry| !text.lines().any(|l| l == *entry))
        .collect();
    if missing.is_empty() {
        return Ok(false);
    }
    if text.is_empty() {
        text = "# atm runtime files (managed by atm)\n".into();
    } else if !text.ends_with('\n') {
        text.push('\n');
    }
    for entry in missing {
        text.push_str(entry);
        text.push('\n');
    }
    std::fs::write(&p, text).map_err(|e| failed(&p, &e))?;
    Ok(true)
}

/// Move a legacy `tasks.json` into the task folder (staged with `git mv` when git tracks it), set the folder up, and
/// bring the task data up to date. What it did: `{moved, removed_dashboard, warning, gitignore_updated, config_created,
/// readme, merge_driver_updated, cleaned_up, finish_times_filled, sprints_from_phases, with_user_from_label,
/// key_final_dropped, renumbered[, suggest]}`.
///
/// # Errors
/// When a file can't be moved, read or written.
pub fn migrate(
    paths: &Paths,
    now: Instant,
    processes: &dyn Processes,
) -> Result<Map<String, Value>> {
    let root = &paths.root;
    let mut result: Map<String, Value> = json!({
        "moved": null,
        "removed_dashboard": null,
        "warning": null,
        "gitignore_updated": false,
        "config_created": false,
        "readme": null,
        "merge_driver_updated": false,
        "cleaned_up": null,
        "finish_times_filled": 0,
        "sprints_from_phases": null,
        "with_user_from_label": 0,
        "interactive_label_moved": 0,
        "key_final_dropped": 0,
        "renumbered": [],
        "inbox_rewritten": null,
    })
    .as_object()
    .cloned()
    .unwrap_or_default();
    let legacy = legacy_files(root);
    if let Some(legacy) = &legacy {
        let (old, new) = (rel(root, &legacy.tasks), rel(root, &paths.tasks));
        if paths.tasks.is_file() {
            result.insert(
                "warning".into(),
                json!(format!(
                    "both {old} and {new} exist; using {new}. Remove the old file when you no longer need it."
                )),
            );
        } else {
            std::fs::create_dir_all(&paths.dir).map_err(|e| failed(&paths.dir, &e))?;
            let tracked = is_tracked(paths, &legacy.tasks);
            if tracked {
                if paths.git.ask(&["mv", "--", &old, &new], root).is_none() {
                    return Err(Error::failed(format!("git mv {old} failed")));
                }
            } else {
                std::fs::rename(&legacy.tasks, &paths.tasks)
                    .map_err(|e| failed(&legacy.tasks, &e))?;
            }
            result.insert(
                "moved".into(),
                json!({"from": old, "to": new, "git": tracked}),
            );
            if let Some(dashboard) = &legacy.dashboard {
                if is_tracked(paths, dashboard) {
                    let _ = paths
                        .git
                        .ask(&["rm", "--cached", "-q", "--", &rel(root, dashboard)], root);
                }
                std::fs::remove_file(dashboard).map_err(|e| failed(dashboard, &e))?;
                result.insert("removed_dashboard".into(), json!(rel(root, dashboard)));
            }
        }
    }
    if !paths.tasks.is_file() {
        return Ok(result);
    }
    set_up_folder(paths, &mut result)?;
    result.insert(
        "cleaned_up".into(),
        clean_up_old_dashboard(paths, processes)?.unwrap_or(Value::Null),
    );
    result.insert(
        "finish_times_filled".into(),
        json!(backfill_finish_times(paths)?),
    );
    result.insert(
        "sprints_from_phases".into(),
        migrate_phases(paths, now)?.map_or(Value::Null, Value::Array),
    );
    result.insert(
        "with_user_from_label".into(),
        json!(migrate_interactive(paths)?),
    );
    result.insert(
        "interactive_label_moved".into(),
        json!(migrate_interactive_label(paths)?),
    );
    result.insert("key_final_dropped".into(), json!(drop_key_final(paths)?));
    result.insert("renumbered".into(), Value::Array(take_renumbered(paths)?));
    result.insert("inbox_rewritten".into(), json!(migrate_inbox(paths)?));
    // An unreadable file: the command the skill runs next reports the problem
    let hint = super::files::load_tasks(paths).ok().and_then(|loaded| {
        let size = atm_common::ByteCount::of_file(&paths.tasks);
        archive_hint(&loaded.record, &loaded.vocabulary, size, now)
    });
    if let Some(hint) = hint {
        result.insert("suggest".into(), json!({"archive": hint}));
    }
    Ok(result)
}

/// The inbox's own files rewritten as the inbox collection's task files ([`inbox::rewrite_inbox`], ATM-1170), staged
/// in git: how many items they held, none when neither was in the inbox's own shape.
fn migrate_inbox(paths: &Paths) -> Result<Option<usize>> {
    let rewritten = {
        let _lock = lock(&paths.dir, None)?;
        inbox::rewrite_inbox(paths)?
    };
    let Some((files, count)) = rewritten else {
        return Ok(None);
    };
    if in_git(paths) {
        let files: Vec<&Path> = files.iter().map(std::path::PathBuf::as_path).collect();
        stage(paths, &files);
    }
    Ok(Some(count))
}

/// "1 task" or "N tasks".
fn some_tasks(n: u64) -> String {
    if n == 1 {
        "1 task".to_string()
    } else {
        format!("{n} tasks")
    }
}

/// The line for the config file a migration wrote, if it wrote one.
fn describe_config_created(r: &Map<String, Value>, paths: &Paths) -> Option<String> {
    let created = r.get("config_created").and_then(Value::as_object)?;
    let file = paths.dir.join(crate::open::CONFIG_FILE);
    let staged = if created.get("staged") == Some(&Value::Bool(true)) {
        " (staged, not committed)"
    } else {
        ""
    };
    Some(format!(
        "Wrote {}, this project's atm configuration: its store and version control, the defaults{staged}.",
        rel(&paths.root, &file)
    ))
}

/// The line for the README a migration wrote or brought up to date, if it did (ATM-972).
fn describe_readme(r: &Map<String, Value>, paths: &Paths) -> Option<String> {
    let readme = r.get("readme").and_then(Value::as_object)?;
    let file = rel(&paths.root, &paths.dir.join(crate::readme::README_FILE));
    let staged = if readme.get("staged") == Some(&Value::Bool(true)) {
        " (staged, not committed)"
    } else {
        ""
    };
    let done = if readme.get("was").and_then(Value::as_str) == Some("missing") {
        format!("Wrote {file}")
    } else {
        format!("Brought {file} up to date")
    };
    Some(format!(
        "{done}, which tells agents to use atm through its skills{staged}."
    ))
}

/// What a migration did, in words, a line each ("Nothing to migrate." when nothing).
#[must_use]
pub fn describe_migration(r: &Map<String, Value>, paths: &Paths) -> Vec<String> {
    let mut lines = Vec::new();
    let text = |key: &str| r.get(key).and_then(Value::as_str).map(String::from);
    let shown = |value: Option<&Value>| value.map_or_else(String::new, as_text);
    if let Some(warning) = text("warning") {
        lines.push(format!("warning: {warning}"));
    }
    if let Some(moved) = r.get("moved").and_then(Value::as_object) {
        let mut line = format!(
            "Moved {} to {}",
            shown(moved.get("from")),
            shown(moved.get("to"))
        );
        if moved.get("git") == Some(&Value::Bool(true)) {
            line.push_str(" (staged with git mv, not committed)");
        }
        if let Some(dashboard) = text("removed_dashboard") {
            line += "; removed ";
            line += &dashboard;
            line += " (the dashboard now comes with atm: /atm-serve)";
        }
        lines.push(line + ".");
    } else if !paths.tasks.is_file() {
        lines.push("No tasks.json found. Run /atm-create-tasks to create one.".into());
    }
    lines.extend(describe_config_created(r, paths));
    lines.extend(describe_readme(r, paths));
    if let Some(cleaned) = r.get("cleaned_up").and_then(Value::as_object) {
        let mut line = "Removed this project's old dashboard files".to_string();
        if let Some(pid) = cleaned.get("server").filter(|s| !s.is_null()) {
            line += " and stopped its old dashboard server (pid ";
            line += &as_text(pid);
            line += ")";
        }
        lines.push(line + ": one dashboard for all your projects now comes with atm (/atm-serve).");
    }
    let count = |key: &str| r.get(key).and_then(Value::as_u64).unwrap_or(0);
    let filled = count("finish_times_filled");
    if filled > 0 {
        let tasks = if filled == 1 {
            "1 finished task".to_string()
        } else {
            format!("{filled} finished tasks")
        };
        lines.push(format!(
            "Filled in the finish time of {tasks} that had none, from the last update (completed_at/skipped_at)."
        ));
    }
    if let Some(sprints) = r.get("sprints_from_phases").and_then(Value::as_array) {
        lines.extend(describe_sprints_from_phases(sprints));
    }
    let together = count("with_user_from_label");
    if together > 0 {
        let tasks = some_tasks(together);
        lines.push(format!(
            "Gave {tasks} labeled interactive `with: user` (done together with you; unattended loops skip them)."
        ));
    }
    let relabeled = count("interactive_label_moved");
    if relabeled > 0 {
        let tasks = some_tasks(relabeled);
        lines.push(format!(
            "Moved the label interactive to `with: user` on {tasks}, finished ones too: `with: user` alone says the work was done with you."
        ));
    }
    let plain = count("key_final_dropped");
    if plain > 0 {
        let tasks = some_tasks(plain);
        lines.push(format!(
            "Task keys are plain now (ADR-009): dropped key_final from {tasks} (staged, not committed)."
        ));
    }
    if let Some(items) = r.get("inbox_rewritten").and_then(Value::as_u64) {
        let items = if items == 1 {
            "1 item".to_string()
        } else {
            format!("{items} items")
        };
        lines.push(format!(
            "The inbox is the inbox collection's tasks now: rewrote inbox.json and its archive, {items}, numbers \
             kept (staged, not committed)."
        ));
    }
    for moved in r
        .get("renumbered")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let (from, to) = (shown(moved.get("from")), shown(moved.get("to")));
        lines.push(format!(
            "{from} is now {to} (both branches made {from}); {from} still finds it."
        ));
    }
    if lines.is_empty() {
        lines.push("Nothing to migrate.".into());
    }
    if let Some(hint) = r.get("suggest").and_then(|s| s.get("archive")) {
        lines.push(shown(hint.get("text")));
    }
    lines
}

#[cfg(test)]
mod tests;
