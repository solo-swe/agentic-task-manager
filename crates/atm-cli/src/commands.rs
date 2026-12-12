//! One module per top-level command (docs/porting-to-rust.md §2): each holds its clap subcommands, its handlers and
//! its area's text.

pub mod agents;
pub mod claim;
pub mod completion;
pub mod component;
pub mod db;
pub mod inbox;
pub mod label;
pub mod loop_;
pub mod maintenance;
pub mod meta;
pub mod project;
pub mod release;
pub mod review;
pub mod sprint;
pub mod task;
#[cfg(test)]
pub(crate) mod test_project;
pub mod vcs;
pub mod workspace;

use atm_common::TaskId;
use atm_common::json_text::to_json;

/// What every command gets: how to print its result, and whether to only say what it would do.
#[derive(Debug, Clone, Copy)]
pub struct Context {
    /// `--json`: print the result as JSON.
    pub json: bool,
    /// `--dry-run`: say what would be done, and do nothing.
    pub dry_run: bool,
}

impl Context {
    /// With `--dry-run`, say what would be done; whether it was a dry run, so the command stops there (ATM-682, audit
    /// C17: the one rule). Called once the command has checked and resolved what it was given, so a dry run refuses
    /// what the real run would, and only the change itself is left out.
    #[must_use]
    pub fn dry(self, what: &str) -> bool {
        if self.dry_run {
            println!("[dry-run] would {what}");
        }
        self.dry_run
    }
}

/// The folder a command runs in, the atm it runs in, and the project there, opened the first time the command asks for
/// it: a command that refuses what it was given, or only says what it would do, opens none, and one that asks again
/// gets the same project. A unit test gives it a runtime of memory parts and a project in it, and reads the project
/// back after the command.
pub struct WorkingFolder<'a> {
    path: &'a std::path::Path,
    /// The atm it runs in, loaded by `load` when first needed; a unit test's given
    runtime: std::cell::OnceCell<atm_lib::AtmRuntime>,
    /// What loads its runtime: where the process starts, the real one ([`crate::real_runtime`]); never called for a
    /// folder given its runtime (a unit test's: ATM-987)
    load: fn() -> atm_common::Result<atm_lib::AtmRuntime>,
    /// Where its project is, as its runtime opens it: the folder's, but a unit test's project in memory
    address: atm_common::ProjectAddress,
    project: Option<atm_lib::Project>,
    /// Who runs atm here, once asked: `ATM_AGENT`, the agent harness's session, git's user
    /// ([`atm_lib::actor::agent_identity`]); in a unit test, its project's actor
    runner: Option<atm_common::Actor>,
    /// What the command was given on its standard input, once asked
    input: std::cell::OnceCell<String>,
}

/// The most of a command's standard input read (a harness's hook's JSON; ATM-708).
pub const INPUT_BYTES: u64 = 1024 * 1024;

impl<'a> WorkingFolder<'a> {
    /// The folder at `path`, its runtime loaded by `load` when first asked for and its project not opened yet.
    #[must_use]
    pub fn loading(
        path: &'a std::path::Path,
        load: fn() -> atm_common::Result<atm_lib::AtmRuntime>,
    ) -> Self {
        Self {
            path,
            runtime: std::cell::OnceCell::new(),
            load,
            address: atm_common::ProjectAddress::of_folder(path),
            project: None,
            runner: None,
            input: std::cell::OnceCell::new(),
        }
    }

    /// The folder at `path`, in `runtime`, with `project` (one of the runtime's) as its project, run in by its actor.
    #[cfg(test)]
    pub fn with(
        path: &'a std::path::Path,
        runtime: atm_lib::AtmRuntime,
        project: atm_lib::Project,
    ) -> Self {
        Self {
            path,
            runtime: std::cell::OnceCell::from(runtime),
            load: tests::given_its_runtime,
            address: project
                .address()
                .unwrap_or_else(|| atm_common::ProjectAddress::of_folder(path)),
            runner: project.actor().cloned(),
            project: Some(project),
            input: std::cell::OnceCell::new(),
        }
    }

    /// The folder at `path`, in `runtime`, run in by `runner` (else whoever the runtime says runs atm), its project
    /// opened from the folder when first asked for.
    #[cfg(test)]
    pub fn in_runtime(
        path: &'a std::path::Path,
        runtime: atm_lib::AtmRuntime,
        runner: Option<atm_common::Actor>,
    ) -> Self {
        Self {
            path,
            runtime: std::cell::OnceCell::from(runtime),
            load: tests::given_its_runtime,
            address: atm_common::ProjectAddress::of_folder(path),
            project: None,
            runner,
            input: std::cell::OnceCell::new(),
        }
    }

    /// Where it is.
    #[must_use]
    pub fn path(&self) -> &'a std::path::Path {
        self.path
    }

    /// The atm it runs in, loaded now if it wasn't yet.
    ///
    /// # Errors
    /// Its runtime can't be loaded (atm's configuration can't be read).
    pub fn runtime(&self) -> atm_common::Result<&atm_lib::AtmRuntime> {
        if let Some(runtime) = self.runtime.get() {
            return Ok(runtime);
        }
        let loaded = (self.load)()?;
        Ok(self.runtime.get_or_init(|| loaded))
    }

    /// The project at or above `folder`, opened in its runtime; with `tolerant`, a task file with problems is read as
    /// the dashboard does.
    ///
    /// # Errors
    /// atm's configuration can't be read; a folder that holds no project, or one whose task file can't be read.
    pub fn open(
        &self,
        folder: &std::path::Path,
        tolerant: bool,
    ) -> atm_common::Result<atm_lib::Project> {
        self.runtime()?
            .open_project(&atm_common::ProjectAddress::of_folder(folder), tolerant)
    }

    /// Its project, opened now if it wasn't yet.
    ///
    /// # Errors
    /// A folder that holds no project, or one whose task file can't be read.
    pub fn project(&mut self) -> atm_common::Result<&mut atm_lib::Project> {
        let project = match self.project.take() {
            Some(project) => project,
            None => self.runtime()?.open_project(&self.address, false)?,
        };
        Ok(self.project.insert(project))
    }

    /// Its project, opened now if it wasn't yet, reading a task file with problems as the dashboard does rather than
    /// refusing it.
    ///
    /// # Errors
    /// A folder that holds no project, or one whose task file can't be read at all.
    pub fn tolerant_project(&mut self) -> atm_common::Result<&mut atm_lib::Project> {
        let project = match self.project.take() {
            Some(project) => project,
            None => self.runtime()?.open_project(&self.address, true)?,
        };
        Ok(self.project.insert(project))
    }

    /// The user's workspaces: its runtime's (a unit test's own state folder, clock and environment).
    ///
    /// # Errors
    /// Its runtime can't be loaded (atm's configuration can't be read).
    pub fn workspaces(&self) -> atm_common::Result<atm_lib::Workspaces> {
        Ok(self.runtime()?.workspaces())
    }

    /// Who a command run here works as: `agent` when it names one (`--agent`), else whoever runs atm here, as its
    /// runtime's environment and git say.
    ///
    /// # Errors
    /// Its runtime can't be loaded (atm's configuration can't be read).
    pub fn actor(&mut self, agent: Option<&str>) -> atm_common::Result<atm_common::Actor> {
        if let Some(agent) = agent.filter(|a| !a.is_empty()) {
            return Ok(agent.into());
        }
        if let Some(runner) = &self.runner {
            return Ok(runner.clone());
        }
        let runner = atm_lib::actor::agent_identity(self.runtime()?, None, self.path);
        Ok(self.runner.insert(runner).clone())
    }

    /// The folder at `path`, in the same atm, given the same input, its project not opened yet: what a command does in
    /// another folder, or in this one afresh. Its project and who runs atm there are this folder's when it is this
    /// one, else asked again.
    #[must_use]
    pub fn elsewhere<'b>(&self, path: &'b std::path::Path) -> WorkingFolder<'b> {
        let here = path == self.path;
        WorkingFolder {
            path,
            runtime: self.runtime.clone(),
            load: self.load,
            address: if here {
                self.address.clone()
            } else {
                atm_common::ProjectAddress::of_folder(path)
            },
            project: None,
            runner: self.runner.clone().filter(|_| here),
            input: self.input.clone(),
        }
    }

    /// What the command was given on its standard input (a harness's hook's JSON), read the first time it is asked
    /// for: at most [`INPUT_BYTES`], none from a terminal.
    pub fn input(&self) -> &str {
        self.input
            .get_or_init(|| crate::standard_input::read(INPUT_BYTES))
    }

    /// The same, given `text` on its standard input.
    #[cfg(test)]
    #[must_use]
    pub fn given_input(self, text: &str) -> Self {
        Self {
            input: std::cell::OnceCell::from(text.to_string()),
            ..self
        }
    }

    /// Its project, opened now if it wasn't yet, worked on by [`Self::actor`].
    ///
    /// # Errors
    /// A folder that holds no project, or one whose task file can't be read.
    pub fn project_as(&mut self, agent: Option<&str>) -> atm_common::Result<&mut atm_lib::Project> {
        let project = match self.project.take() {
            Some(project) => project,
            None => self.runtime()?.open_project(&self.address, false)?,
        };
        let actor = self.actor(agent)?;
        Ok(self.project.insert(project.with_actor(Some(actor))))
    }

    /// The stored IDs of the tasks these references name in its project (ADR-007 §5, `Project::resolve_task`): in a
    /// keys-format project a key (`ATM-527`), an earlier prefix (`T-527`), an alias or a UUID; before task keys, the IDs
    /// as given. A project that can't be opened gives them back as given, for the command to report (or says why it
    /// can't be opened, for one that can't be a task's ID).
    ///
    /// # Errors
    /// A reference that names no task, or several, in a keys-format project.
    pub fn resolved(&mut self, references: &[String]) -> atm_common::Result<Vec<TaskId>> {
        match self.project() {
            Ok(project) => project.resolve_tasks(references),
            Err(e) => references
                .iter()
                .map(|r| TaskId::parse(r).map_err(|_| e.clone()))
                .collect(),
        }
    }

    /// [`Self::resolved`] for one.
    ///
    /// # Errors
    /// As [`Self::resolved`].
    pub fn resolved_one(&mut self, reference: &str) -> atm_common::Result<TaskId> {
        Ok(self.resolved(&[reference.to_string()])?.remove(0))
    }

    /// A text with every task UUID in it as its project's label for the task ([`labeled`]); unchanged where it has no
    /// project.
    pub fn labeled(&mut self, text: &str) -> String {
        if !has_uuid(text) {
            return text.to_string();
        }
        let Ok(project) = self.project() else {
            return text.to_string();
        };
        let archive: Vec<atm_common::Task> = project
            .store()
            .list_archived()
            .map(|a| a.into_iter().cloned().collect())
            .unwrap_or_default();
        uuid_labels(project, &archive, text).0
    }

    /// Its project's palette (its statuses and priorities, for their styles); the default without a project.
    pub fn palette(&mut self) -> crate::output::Palette {
        self.project()
            .ok()
            .and_then(|p| p.store().record().ok())
            .map(crate::output::Palette::of_record)
            .unwrap_or_default()
    }

    /// A line as people read it ([`Self::labeled`]), printed.
    pub fn say(&mut self, line: &str) {
        let line = self.labeled(line);
        crate::output::emit(&line);
    }
}

/// The date the option `--<flag>` gives (`YYYY-MM-DD`).
///
/// # Errors
/// `Invalid`, naming the option, when it isn't one.
pub fn date_option(flag: &str, text: &str) -> atm_common::Result<atm_common::Date> {
    atm_common::Date::parse(text).ok_or_else(|| {
        atm_common::Error::Invalid(format!(
            "--{flag} {}: use a date, YYYY-MM-DD",
            atm_common::quote::quoted(text)
        ))
    })
}

/// What an option `--<flag>` of a date asks of a field: none keeps it, an empty one removes it, a date sets it.
///
/// # Errors
/// `Invalid`, naming the option, when it is neither empty nor a date.
pub fn date_change(
    flag: &str,
    given: Option<&str>,
) -> atm_common::Result<atm_common::FieldChange<atm_common::Date>> {
    atm_common::FieldChange::of_option(given, |text| date_option(flag, text))
}

/// `items` as a line shows them, each as its text, `separator` between.
pub fn joined<T: std::fmt::Display>(items: &[T], separator: &str) -> String {
    items
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(separator)
}

/// Print a JSON result, as atm prints JSON: exactly (not through the crate's `println!`, which drops control
/// characters; JSON escapes those it must, and a program reads it, not a terminal).
pub fn print_json<T: serde::Serialize + ?Sized>(value: &T) {
    crate::output::out(&(to_json(value) + "\n"));
}

/// A text with every task UUID in it replaced by the task's label (its key, `~` while provisional: ADR-007 §1), as
/// people know the task: for the lines atm prints. Text without one, or a project without task keys, unchanged.
///
/// One [`Labeler`] a process (ATM-679, audit C8): each printed line used to open the project and read its archive
/// again. It is opened again when the task file changed since it read it (the command wrote it: a key changed, a task
/// added), or when a line names a task it doesn't know. `open` opens the labeler of a folder (the process's: in the
/// runtime atm loads, `output::process`).
#[must_use]
pub fn labeled_with(
    cwd: &std::path::Path,
    text: &str,
    open: impl Fn(&std::path::Path) -> Labeler,
) -> String {
    if !has_uuid(text) {
        return text.to_string();
    }
    LABELER.with(|cell| relabeled(&mut cell.borrow_mut(), cwd, text, open))
}

/// `text` labeled by the labeler `shared` keeps (with the folder it is of): one opened by `open` when it keeps none, one
/// of another folder, or one whose task file changed since; opened again when `text` names a task it doesn't know.
fn relabeled(
    shared: &mut Option<(std::path::PathBuf, Labeler)>,
    cwd: &std::path::Path,
    text: &str,
    open: impl Fn(&std::path::Path) -> Labeler,
) -> String {
    if shared
        .as_ref()
        .is_some_and(|(dir, labeler)| dir != cwd || labeler.stale())
    {
        *shared = None;
    }
    let (_, labeler) = shared.get_or_insert_with(|| (cwd.to_path_buf(), open(cwd)));
    let (out, missed) = labeler.labels(text);
    if !missed {
        return out;
    }
    let fresh = open(cwd);
    let out = fresh.text(text);
    *shared = Some((cwd.to_path_buf(), fresh));
    out
}

thread_local! {
    /// The process's labeler, and the folder it is of ([`labeled`])
    static LABELER: std::cell::RefCell<Option<(std::path::PathBuf, Labeler)>> =
        const { std::cell::RefCell::new(None) };
}

fn is_uuid(s: &str) -> bool {
    atm_common::ids::valid_task_uuid(s)
}

fn has_uuid(s: &str) -> bool {
    s.as_bytes()
        .windows(36)
        .any(|w| std::str::from_utf8(w).is_ok_and(is_uuid))
}

/// [`labeled`] for many texts of one project: the project opened once.
pub struct Labeler {
    project: Option<(atm_lib::Project, Vec<atm_common::Task>)>,
    /// The task file's size and time when it was read: a later write (a key changed, a task added) makes it stale
    read: Option<(u64, std::time::SystemTime)>,
}

/// The task file's size and modification time, of the project `project` is.
fn task_file_stamp(project: &atm_lib::Project) -> Option<(u64, std::time::SystemTime)> {
    let file = project
        .root()?
        .join(atm_common::TASK_DIR)
        .join("tasks.json");
    let meta = std::fs::metadata(file).ok()?;
    Some((meta.len(), meta.modified().ok()?))
}

impl Labeler {
    /// The labeler of the project in `folder`, opened in its runtime (one that can't be opened leaves texts as they
    /// are).
    #[must_use]
    pub fn open(folder: &WorkingFolder) -> Self {
        let project = folder.open(folder.path(), false).ok().map(|project| {
            let archive: Vec<atm_common::Task> = project
                .store()
                .list_archived()
                .map(|a| a.into_iter().cloned().collect())
                .unwrap_or_default();
            (project, archive)
        });
        let read = project.as_ref().and_then(|(p, _)| task_file_stamp(p));
        Labeler { project, read }
    }

    /// Whether the task file changed since it was read (or it can't be told).
    fn stale(&self) -> bool {
        match &self.project {
            Some((project, _)) => self.read.is_none() || task_file_stamp(project) != self.read,
            None => true,
        }
    }

    /// A text with its task UUIDs as labels.
    #[must_use]
    pub fn text(&self, text: &str) -> String {
        self.labels(text).0
    }

    /// A text with its task UUIDs as labels, and whether a UUID in it named no task this labeler knows (one the
    /// command added since it was opened, or none at all).
    fn labels(&self, text: &str) -> (String, bool) {
        if !has_uuid(text) {
            return (text.to_string(), false);
        }
        let Some((project, archive)) = &self.project else {
            return (text.to_string(), true);
        };
        uuid_labels(project, archive, text)
    }
}

/// A text with the task UUIDs in it as `project`'s labels for them (`archive` its archived tasks), and whether one
/// named no task there.
fn uuid_labels(
    project: &atm_lib::Project,
    archive: &[atm_common::Task],
    text: &str,
) -> (String, bool) {
    let Ok(record) = project.store().record() else {
        return (text.to_string(), true);
    };
    let mut out = String::new();
    let mut missed = false;
    let mut rest = text;
    while rest.len() >= 36 {
        let found = (0..=rest.len() - 36)
            .filter(|&i| rest.is_char_boundary(i) && rest.is_char_boundary(i + 36))
            .find(|&i| is_uuid(&rest[i..i + 36]));
        let Some(i) = found else {
            break;
        };
        out.push_str(&rest[..i]);
        let uuid = &rest[i..i + 36];
        if let Ok(f) = atm_common::keys::resolve(record, archive, uuid) {
            out.push_str(&project.task_label(f.task));
        } else {
            missed = true;
            out.push_str(uuid);
        }
        rest = &rest[i + 36..];
    }
    out.push_str(rest);
    (out, missed)
}

#[cfg(test)]
mod tests;
