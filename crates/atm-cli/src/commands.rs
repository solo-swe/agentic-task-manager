//! One module per top-level command (docs/porting-to-rust.md §2): each holds its clap subcommands, its handlers and
//! its area's text.

pub mod agents;
pub mod claim;
pub mod code;
pub mod completion;
pub mod component;
pub mod db;
pub mod inbox;
pub mod label;
pub mod loop_;
pub mod machine;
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
    /// what the real run would, and only the change itself is left out. `what` is printed as given, only cleaned: a
    /// caller whose words name a task as the store does labels them first ([`WorkingFolder::labeled`]).
    #[must_use]
    pub fn dry(self, what: &str) -> bool {
        if self.dry_run {
            println!("[dry-run] would {what}");
        }
        self.dry_run
    }
}

/// Refused, with the first problem its store found in its data (the file's, else the first task's by ID), when there
/// is one: what a command says of data it can't work on. Data that can't be read at all is left to the command's own
/// read, which says why.
///
/// # Errors
/// The first problem, saying to run `atm doctor`, which lists them all.
fn refused_for_problems(project: &atm_lib::Project) -> atm_common::Result<()> {
    let Ok(problems) = project.store().problems() else {
        return Ok(());
    };
    let of_a_task = || {
        problems
            .tasks
            .iter()
            .min_by(|a, b| a.0.cmp(b.0))
            .map(|(id, own)| format!("task {}: {}", atm_common::quote::quoted(id), own.join("; ")))
    };
    match problems.file.first().cloned().or_else(of_a_task) {
        Some(first) => Err(atm_common::Error::failed(format!(
            "{first}; run atm doctor"
        ))),
        None => Ok(()),
    }
}

/// The folder a command runs in, the atm it runs in, and the project there, opened the first time the command asks for
/// it: a command that refuses what it was given, or only says what it would do, opens none, and one that asks again
/// gets the same project. A unit test gives it a runtime of memory parts and a project in it, and reads the project
/// back after the command.
pub struct WorkingFolder<'a> {
    path: &'a std::path::Path,
    /// The atm it runs in, as it was loaded where the process started (a unit test's of memory parts); a configuration
    /// that couldn't be read is the error of every command that needs it (ATM-987)
    runtime: atm_common::Result<atm_lib::AtmRuntime>,
    /// Where its project is, as its runtime opens it: the folder's, but a unit test's project in memory
    address: atm_common::ProjectAddress,
    project: Option<atm_lib::Project>,
    /// The collection of its project the command works on (ADR-019): `tasks` unless it names another (`--collection`)
    collection: atm_common::Collection,
    /// Who runs atm here, once asked: `ATM_AGENT`, the agent harness's session, git's user
    /// ([`atm_lib::actor::agent_identity`]); in a unit test, its project's actor
    runner: Option<atm_common::Actor>,
    /// What the command was given on its standard input, once asked
    input: std::cell::OnceCell<String>,
}

/// The most of a command's standard input read (a harness's hook's JSON; ATM-708).
pub const INPUT_BYTES: u64 = 1024 * 1024;

impl<'a> WorkingFolder<'a> {
    /// The folder at `path` in `runtime`, its project not opened yet.
    #[must_use]
    pub fn new(
        path: &'a std::path::Path,
        runtime: atm_common::Result<atm_lib::AtmRuntime>,
    ) -> Self {
        Self {
            path,
            runtime,
            address: atm_common::ProjectAddress::of_folder(path),
            project: None,
            collection: atm_common::Collection::Tasks,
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
            runtime: Ok(runtime),
            address: project
                .address()
                .unwrap_or_else(|| atm_common::ProjectAddress::of_folder(path)),
            runner: project.actor().cloned(),
            collection: project.collection(),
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
            runtime: Ok(runtime),
            address: atm_common::ProjectAddress::of_folder(path),
            project: None,
            collection: atm_common::Collection::Tasks,
            runner,
            input: std::cell::OnceCell::new(),
        }
    }

    /// Where it is.
    #[must_use]
    pub fn path(&self) -> &'a std::path::Path {
        self.path
    }

    /// The atm it runs in.
    ///
    /// # Errors
    /// Its runtime couldn't be loaded (atm's configuration can't be read).
    pub fn runtime(&self) -> atm_common::Result<&atm_lib::AtmRuntime> {
        self.runtime.as_ref().map_err(Clone::clone)
    }

    /// The project at or above `folder`, opened in its runtime.
    ///
    /// # Errors
    /// atm's configuration can't be read; a folder that holds no project.
    pub fn open(&self, folder: &std::path::Path) -> atm_common::Result<atm_lib::Project> {
        self.runtime()?
            .open_project(&atm_common::ProjectAddress::of_folder(folder))
    }

    /// The command works on `collection` of its project (`--collection`): the project, once opened, is on it.
    ///
    /// # Errors
    /// Its project, already open, has no other collection (a copy of it on another working copy's tasks).
    pub fn on_collection(&mut self, collection: atm_common::Collection) -> atm_common::Result<()> {
        if let Some(project) = self.project.take() {
            self.project = Some(project.on_collection(collection)?);
        }
        self.collection = collection;
        Ok(())
    }

    /// Its project as it was opened, or opened now, on the collection the command works on.
    fn opened(&mut self) -> atm_common::Result<atm_lib::Project> {
        match self.project.take() {
            Some(project) => Ok(project),
            None => self
                .runtime()?
                .open_project(&self.address)?
                .on_collection(self.collection),
        }
    }

    /// Its project, opened now if it wasn't yet, refused when its data has problems (T-222: a command never works on
    /// data it can only read in part).
    ///
    /// # Errors
    /// A folder that holds no project; the first problem of its data, saying to run `atm doctor`.
    pub fn project(&mut self) -> atm_common::Result<&mut atm_lib::Project> {
        let project = self.project_with_problems()?;
        refused_for_problems(project)?;
        Ok(project)
    }

    /// Its project, opened now if it wasn't yet, its data read as far as it can be when it has problems: for the
    /// commands that show it as the dashboard does (T-377), what is wrong with it said by its store.
    ///
    /// # Errors
    /// A folder that holds no project.
    pub fn project_with_problems(&mut self) -> atm_common::Result<&mut atm_lib::Project> {
        let project = self.opened()?;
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
            address: if here {
                self.address.clone()
            } else {
                atm_common::ProjectAddress::of_folder(path)
            },
            project: None,
            collection: self.collection,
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
        let project = self.opened()?;
        refused_for_problems(&project)?;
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

    /// A text with every task UUID in it as its project's label for the task ([`atm_lib::Project::labeled`]), the
    /// project opened only for a text that names one; unchanged where it has no project.
    pub fn labeled(&mut self, text: &str) -> String {
        if atm_common::ids::first_task_uuid(text).is_none() {
            return text.to_string();
        }
        match self.project() {
            Ok(project) => project.labeled(text),
            Err(_) => text.to_string(),
        }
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

#[cfg(test)]
mod tests;
