//! The single maintenance commands: `atm doctor`,
//! and `atm service`, the CLI's side of the dashboard server: one per user, a detached process serving every
//! registered project (docs/multi-project-api.md). The CLI starts, stops, checks and refreshes it as a process (its
//! record in the user's atm folder, its pid); the server itself is atm-api's, run as `atm _serve <home> <port>`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use atm_api::dashboard_page::PAGE;
use atm_common::dashboard::{SCAN_PORTS, SERVER_LOG, home_id, page_tags, parse_version};
use atm_common::home::{STATE_DIR_KEY, legacy_folder_of};

use atm_common::{
    Clock, CommandLine, Error, PathText, ProcessIdentity, Processes, Result, ServerIdentity,
    ServerRecord,
};
use atm_lib::AtmRuntime;
use atm_lib::check::check_project;
use atm_lib::login_item::{LoginItem, LoginItemAction, lasting_program};
use atm_lib::runtime::{ServerRecordStore, ServerStartLock};
use serde::Serialize;

use super::{Context, WorkingFolder, print_json};

/// How long one `atm service` waits for another's start lock.
const SERVER_LOCK_WAIT: Duration = Duration::from_secs(15);
const STOP_WAIT: Duration = Duration::from_secs(5);
const KILL_WAIT: Duration = Duration::from_secs(2);
const START_WAIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(50);
const REAP_WAIT: Duration = Duration::from_secs(2);

/// `atm doctor [--files]`: the errors and warnings in the task data; exit code 1 when there are errors.
///
/// # Errors
/// When there is no task data at all.
pub fn doctor(files: bool, ctx: Context, folder: &mut WorkingFolder) -> Result<u8> {
    let result = check_project(folder.project_with_problems()?, files)?;
    // Messages name tasks as people know them, by key (ATM-557), in --json too (they are text, not data); before
    // grouping, so the lines of keys are packed by the keys' width
    let mut label = |messages: &[String]| -> Vec<String> {
        messages.iter().map(|m| folder.labeled(m)).collect()
    };
    let (errors, warnings) = (&label(&result.errors), &label(&result.warnings));
    if ctx.json {
        print_json(&DoctorAnswer { errors, warnings });
    } else {
        for e in errors {
            say!(folder, "{} {e}", crate::output::error_prefix());
        }
        for line in warning_lines(warnings, crate::output::width()) {
            say!(folder, "{line}");
        }
        if errors.is_empty() {
            let count = result
                .count
                .map_or_else(|| "None".to_string(), |c| c.to_string());
            let more = if warnings.is_empty() {
                String::new()
            } else {
                format!(", {} warnings", warnings.len())
            };
            say!(folder, "tasks.json is fine ({count} tasks{more})");
        }
    }
    Ok(u8::from(!errors.is_empty()))
}

/// The task IDs a line of grouped warnings holds, in a pipe.
const IDS_PER_LINE: usize = 16;

/// `doctor`'s warnings (docs/cli-output-design.md §4): those about one task each that say the same thing grouped,
/// the message once with the number of tasks, then their IDs; the rest one per line, in the order they came.
#[must_use]
pub fn warning_lines(warnings: &[String], width: Option<usize>) -> Vec<String> {
    // `T-235: its files match …`: the task and what is said of it
    let split = |w: &str| {
        w.split_once(": ")
            .filter(|(id, _)| is_task_reference(id))
            .map(|(id, said)| (id.to_string(), said.to_string()))
    };
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    // A group (by its place in `groups`), or a warning on its own
    let mut order: Vec<std::result::Result<usize, String>> = Vec::new();
    for w in warnings {
        match split(w) {
            Some((id, said)) => {
                if let Some(g) = groups.iter().position(|(s, _)| *s == said) {
                    groups[g].1.push(id);
                } else {
                    groups.push((said, vec![id]));
                    order.push(Ok(groups.len() - 1));
                }
            }
            None => order.push(Err(w.clone())),
        }
    }
    let prefix = crate::output::warning_prefix();
    let mut lines = Vec::new();
    for item in order {
        match item {
            Err(w) => lines.push(format!("{prefix} {w}")),
            Ok(g) => {
                let (said, ids) = &groups[g];
                if let [id] = ids.as_slice() {
                    lines.push(format!("{prefix} {id}: {said}"));
                    continue;
                }
                lines.push(format!("{prefix} {said}: {} tasks", ids.len()));
                let per_line = width.map_or(IDS_PER_LINE, |w| {
                    let widest = ids.iter().map(|i| i.chars().count()).max().unwrap_or(1);
                    (w.saturating_sub(2) / (widest + 1)).max(1)
                });
                for chunk in ids.chunks(per_line) {
                    lines.push(format!("  {}", chunk.join(" ")));
                }
            }
        }
    }
    lines
}

/// Whether a warning's first word names a task: an ID or key (`T-235`, `ATM-12`, `~ATM-13`) or a UUID.
fn is_task_reference(word: &str) -> bool {
    if atm_common::ids::valid_task_uuid(word) {
        return true;
    }
    let word = word.strip_prefix('~').unwrap_or(word);
    word.rsplit_once('-').is_some_and(|(prefix, number)| {
        prefix.starts_with(|c: char| c.is_ascii_alphabetic())
            && prefix
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
            && !number.is_empty()
            && number.chars().all(|c| c.is_ascii_digit())
    })
}

/// What `atm service` is asked to do.
#[derive(Debug, Clone)]
pub struct ServiceArgs {
    /// `start`, `stop`, `status`, `install` or `uninstall`.
    pub action: String,
    /// Also open the dashboard in the browser.
    pub open: bool,
    /// Show the overview of all projects.
    pub all: bool,
    /// The port to try first.
    pub port: u16,
    /// The project to show.
    pub dir: Option<String>,
    /// Only restart if the dashboard is older.
    pub refresh: bool,
}

/// The dashboard's address: the project's page (`/projects/<id>`, T-429), or the overview.
fn server_url(port: u16, project: Option<&str>) -> String {
    match project {
        Some(project) => format!("http://localhost:{port}/projects/{project}"),
        None => format!("http://localhost:{port}/"),
    }
}

/// Whether whoami's answer is the server `record` names, of this atm folder: the same pid, and `home` this folder's
/// (T-501: a record moved from `~/.agentic-task-manager` names a server an older atm runs for that folder).
fn answers_for(info: &ServerIdentity, record: &ServerRecord, home: &Path) -> bool {
    info.pid == record.server.pid && info.home.as_deref() == Some(home_id(home).as_str())
}

/// What a field of a server's says where atm shows it: `None` when it doesn't say.
fn shown<T: std::fmt::Display>(field: Option<T>) -> String {
    field.map_or_else(|| "None".into(), |value| value.to_string())
}

/// Wait on `clock` until `done` says so, looking every [`POLL`], at most `wait`: whether it was done.
fn wait_until(clock: &dyn Clock, wait: Duration, mut done: impl FnMut() -> bool) -> bool {
    let mut left = wait;
    loop {
        if done() {
            return true;
        }
        if left.is_zero() {
            return false;
        }
        let span = left.min(POLL);
        clock.pause(span);
        left -= span;
    }
}

/// atm's own program, which it runs again as the server.
fn own_program() -> Result<PathBuf> {
    std::env::current_exe().map_err(|e| Error::failed(format!("can't find atm's own binary: {e}")))
}

/// Only one `atm service` at a time looks for a running server and starts one: the server record store's start lock
/// (ATM-673, audit C7; the OS's lock on a file of the state folder), waited for on `clock` while another holds it.
fn take_start_lock(records: &dyn ServerRecordStore, clock: &dyn Clock) -> Result<ServerStartLock> {
    let mut attempt = Ok(None);
    wait_until(clock, SERVER_LOCK_WAIT, || {
        attempt = records.try_start_lock();
        !matches!(attempt, Ok(None))
    });
    attempt?.ok_or_else(|| {
        Error::failed("another `atm service` has been starting the server for too long; try again")
    })
}

/// The user's dashboard server as this atm finds, starts and stops it: its record, as the runtime keeps it; its state
/// folder, which the server is started for and identifies itself by, with its log and lock; among the machine's
/// processes, waiting on a clock. A unit test gives it a runtime of memory parts.
pub struct DashboardService<'a> {
    /// The state folder, as the configuration names it: the one place atm-cli takes it from (ATM-959), to start the
    /// server for it and know its servers by it
    home: PathBuf,
    /// The folder an older atm may still serve from (`legacy_folder_of`): its servers are reported, never stopped
    legacy: Option<PathBuf>,
    runtime: &'a AtmRuntime,
    processes: &'a dyn Processes,
    clock: &'a dyn Clock,
}

impl<'a> DashboardService<'a> {
    /// The service of `runtime`'s state folder, among its processes, on its clock.
    #[must_use]
    pub fn of(runtime: &'a AtmRuntime) -> Self {
        let home = runtime.config().state_dir().to_path_buf();
        Self {
            legacy: legacy_folder_of(&home, &**runtime.environment()),
            home,
            runtime,
            processes: &**runtime.processes(),
            clock: &**runtime.clock(),
        }
    }

    /// The server's record; none when there is none, or it isn't one.
    fn read_record(&self) -> Option<ServerRecord> {
        self.runtime.server_record().record()
    }

    /// Ask the server on `port` who it is.
    fn ask(&self, port: u16) -> Option<ServerIdentity> {
        self.processes.whoami(port, Duration::from_secs(1))
    }

    /// The record of the user's running server, or none. A stale record is removed, and so is one naming another atm
    /// folder's server.
    fn live_server(&self) -> Option<ServerRecord> {
        let record = self.read_record()?;
        let info = self.ask(record.server.port);
        if info.is_some_and(|i| answers_for(&i, &record, &self.home)) {
            return Some(record);
        }
        self.runtime.server_record().remove();
        None
    }

    /// Start the server process (this binary, as `atm _serve <home> <port>`, detached, its output in the server's log)
    /// and wait for its record, until it answers or ends.
    fn start_server(&self, port: u16) -> Result<ServerRecord> {
        let home = &self.home;
        let log_path = home.join(SERVER_LOG);
        let arguments = [
            "_serve".into(),
            home.as_os_str().to_owned(),
            port.to_string().into(),
        ];
        let line = CommandLine::of(&own_program()?, arguments);
        let pid = self
            .processes
            .start_detached(&line, home, Some(&log_path))
            .map_err(|e| Error::failed(format!("can't start the dashboard server: {e}")))?;
        let mut record = None;
        wait_until(self.clock, START_WAIT, || {
            record = self
                .read_record()
                .filter(|r| r.server.pid == pid && self.ask(r.server.port).is_some());
            record.is_some() || self.processes.started(pid).is_none()
        });
        record.ok_or_else(|| {
            Error::failed(format!(
                "the dashboard server did not start; see {}",
                log_path.shown()
            ))
        })
    }

    /// The running server's record, starting the server if none runs: (record, started). Under the server lock, so
    /// two at once start one server, and the second gets the first's.
    fn ensure_server(&self, port: u16) -> Result<(ServerRecord, bool)> {
        let _lock = take_start_lock(self.runtime.server_record(), self.clock)?;
        if let Some(record) = self.live_server() {
            return Ok((record, false));
        }
        Ok((self.start_server(port)?, true))
    }
}

/// What a service command did (ATM-679, audit C11): its lines for people, and the same as one JSON object for
/// `--json`.
struct ServiceReport<T> {
    lines: Vec<String>,
    answer: T,
}

impl<T: Serialize> ServiceReport<T> {
    fn print(&self, json: bool) {
        if json {
            print_json(&self.answer);
        } else {
            for line in &self.lines {
                println!("{line}");
            }
        }
    }
}

/// Start (or reuse) the server; the URL to show: the project's (at or above `cwd`, opened through `folder`'s runtime),
/// or the overview's. `--json`: `{url, started, listed, migrated}`.
fn serve_start(
    folder: &WorkingFolder,
    cwd: &Path,
    port: u16,
    overview: bool,
) -> Result<(String, ServiceReport<ServiceStart>)> {
    let mut project = None;
    let mut lines = Vec::new();
    let mut migrated = Vec::new();
    let mut listed = None;
    if !overview {
        // A store of task files is migrated first, and opened again after, as the migration may have moved the task
        // file; one that keeps none (sidedb, ATM-1213) has nothing to migrate
        if let Some(maintenance) = folder.open(cwd)?.store_maintenance() {
            let migration = maintenance.migrate()?;
            for line in &migration.lines {
                if line != "Nothing to migrate." {
                    lines.push(line.clone());
                    migrated.push(line.clone());
                }
            }
            if !migration.tasks_exists {
                return Err(Error::failed(
                    "no tasks.json to serve. Run /atm-create-tasks first.",
                ));
            }
        }
        let (id, shown) = folder.open(cwd)?.join_default_workspace()?;
        listed = Some(shown);
        if shown {
            project = Some(id);
        } else {
            lines.push(
                "This project isn't listed on the dashboard (meta.dashboard.listed is false)."
                    .into(),
            );
        }
    }
    let (record, started) = DashboardService::of(folder.runtime()?).ensure_server(port)?;
    let url = server_url(record.server.port, project.as_deref());
    lines.push(format!(
        "Dashboard server {}: {url}",
        if started {
            "started"
        } else {
            "already running"
        }
    ));
    let answer = ServiceStart {
        url: url.clone(),
        started,
        listed,
        migrated,
    };
    Ok((url, ServiceReport { lines, answer }))
}

/// `atm service start --json`: the URL shown, whether this call started the server, whether the project is listed
/// on the dashboard (none for the overview), and what the migration did.
#[derive(Serialize)]
struct ServiceStart {
    url: String,
    started: bool,
    listed: Option<bool>,
    migrated: Vec<String>,
}

/// `atm service stop --json`: the servers stopped, and the pid of a record whose server was gone (removed).
#[derive(Serialize)]
struct ServiceStop {
    stopped: Vec<StoppedServer>,
    stale_record: Option<u32>,
}

/// A server `atm service stop` stopped: whether the record named it.
#[derive(Serialize)]
struct StoppedServer {
    pid: u32,
    port: u16,
    recorded: bool,
}

/// `atm service --refresh --json`: whether the server was restarted, and its dashboard's version and URL then.
#[derive(Serialize)]
struct ServiceRefresh<'a> {
    restarted: bool,
    version: Option<&'a String>,
    url: &'a Option<String>,
}

/// `atm doctor --json`.
#[derive(Serialize)]
struct DoctorAnswer<'a> {
    errors: &'a [String],
    warnings: &'a [String],
}

/// How many checks in a row must miss a process before it counts as gone: a busy machine can make one look miss it.
const GONE_CHECKS: u32 = 3;

/// How long before a server's record says it started its process may have started: the server writes the record once
/// it listens, a few seconds at most after its start on a busy machine.
const RECORD_SLACK: Duration = Duration::from_secs(30);

/// Whether a process that started at `started` is the one `record` names: the record's server, started when it says
/// (ATM-673, audit C14: its pid alone may be a later process's)
fn started_as_recorded(started: atm_common::Instant, record: &ServerRecord) -> bool {
    record
        .started_at
        .is_some_and(|at| (at - RECORD_SLACK..=at + RECORD_SLACK).contains(&started))
}

impl DashboardService<'_> {
    /// Whether `server` ends within `wait`, sending it a SIGKILL again with `kill` each time it is still seen. One that
    /// ended is given a moment more to be reaped by its parent, so that whoever started it sees it gone too; one nobody
    /// reaps (a container without an init) counts as gone then.
    fn wait_gone(&self, server: ProcessIdentity, wait: Duration, kill: bool) -> bool {
        let processes = self.processes;
        let mut left = wait;
        let mut missed = 0;
        while missed < GONE_CHECKS {
            // The process found, by its start time too (ATM-673, audit C14): a later process given its pid isn't it,
            // and is never sent a SIGKILL
            if server.alive(processes) {
                missed = 0;
                if left.is_zero() {
                    return false;
                }
                if kill {
                    let _ = server.signal(processes, true);
                }
            } else {
                missed += 1;
            }
            self.clock.pause(POLL);
            left = left.saturating_sub(POLL);
        }
        // Gone once it isn't there, or its pid is a later process's
        wait_until(self.clock, REAP_WAIT, || {
            !processes.exists(server.pid)
                || ProcessIdentity::find(processes, server.pid).is_some_and(|now| now != server)
        });
        true
    }

    /// Stop a server of the user's (whose pid whoami confirmed): SIGTERM, then SIGKILL if it outlives the wait. Only a
    /// process known to be the server (ATM-673): the one its `record` names, started when the record says (atm wrote
    /// it, in a folder only its owner reads); or, found by asking the ports (no record), an atm server, `atm _serve`
    /// (audit C6: anyone may answer whoami on a local port, naming any pid). Its record goes only once it is gone, and
    /// only if it is that server's: a server still running is never forgotten.
    fn stop_server(&self, pid: u32, record: Option<&ServerRecord>) -> Result<()> {
        let processes = self.processes;
        let forget = || self.runtime.server_record().forget(pid);
        let Some(server) = ProcessIdentity::find(processes, pid) else {
            // Gone already
            forget();
            return Ok(());
        };
        let known = match record {
            Some(record) => started_as_recorded(server.started, record),
            None => processes
                .command_line(pid)
                .is_some_and(|line| line.is_atm_server()),
        };
        if !known {
            let why = if record.is_some() {
                "isn't the server its record names (it started at another time)"
            } else {
                "answered as a dashboard server but isn't one (not `atm _serve`)"
            };
            return Err(Error::failed(format!(
                "pid {pid} {why}: it is left running"
            )));
        }
        // Where there is no SIGTERM to send (Windows), straight to ending it, rather than waiting out STOP_WAIT for
        // nothing
        let asked = server.signal(processes, false);
        if !asked || !self.wait_gone(server, STOP_WAIT, false) {
            let _ = server.signal(processes, true);
            if !self.wait_gone(server, KILL_WAIT, true) {
                return Err(Error::failed(format!(
                    "the dashboard server (pid {pid}) didn't stop; its record is kept"
                )));
            }
        }
        forget();
        Ok(())
    }

    /// The atm servers answering on the usual ports (from `first_port`), asked all at once: a port nothing listens on
    /// can take the whole timeout to answer (Windows: ATM-482), so one after the other they would add up to seconds.
    fn servers_on(&self, first_port: u16) -> Vec<ServerIdentity> {
        let processes = self.processes;
        std::thread::scope(|scope| {
            let asks: Vec<_> = (first_port..first_port.saturating_add(SCAN_PORTS))
                .map(|port| scope.spawn(move || processes.whoami(port, Duration::from_millis(500))))
                .collect();
            asks.into_iter()
                .filter_map(|ask| ask.join().ok().flatten())
                .collect()
        })
    }
}

/// The servers of this atm folder among `servers` that the record doesn't name: a server whose record was lost or
/// overwritten. A server of another folder isn't this folder's to stop.
fn unrecorded_servers(
    home: &Path,
    servers: &[ServerIdentity],
    recorded: Option<u32>,
) -> Vec<ServerIdentity> {
    let mine = home_id(home);
    servers
        .iter()
        .filter(|info| info.home.as_deref() == Some(mine.as_str()) && Some(info.pid) != recorded)
        .cloned()
        .collect()
}

/// The servers among `servers` an older atm runs for its `legacy` folder (`~/.agentic-task-manager`), after this state
/// folder took its content (T-501): reported, never stopped. None without one (a state folder set with
/// `ATM_STATE_DIR`, `legacy_folder_of`), and servers of any other folder aren't this atm's business.
fn older_atms_servers(legacy: Option<&Path>, servers: &[ServerIdentity]) -> Vec<ServerIdentity> {
    let theirs = legacy.map(home_id);
    servers
        .iter()
        .filter(|info| theirs.is_some() && info.home == theirs)
        .cloned()
        .collect()
}

impl DashboardService<'_> {
    /// Stop the server, and any atm server the record doesn't name. `--json`: `{stopped: [{pid, port, recorded}],
    /// stale_record}` (the pid of a record whose server was gone, removed).
    fn serve_stop(&self, port: u16) -> Result<ServiceReport<ServiceStop>> {
        let home = &self.home;
        let record = self.read_record();
        let live = record.as_ref().is_some_and(|r| {
            self.ask(r.server.port)
                .is_some_and(|i| answers_for(&i, r, home))
        });
        let recorded = record.as_ref().filter(|_| live).map(|r| r.server.pid);
        let strays = unrecorded_servers(home, &self.servers_on(port), recorded);
        let mut lines = Vec::new();
        let mut stopped = Vec::new();
        let mut stale = None;
        match &record {
            None if strays.is_empty() => lines.push("Dashboard server is not running.".into()),
            None => {}
            Some(record) if !live => {
                self.runtime.server_record().remove();
                stale = Some(record.server.pid);
                if strays.is_empty() {
                    lines.push(format!(
                        "Dashboard server is not running (removed a stale record for pid {}).",
                        record.server.pid
                    ));
                }
            }
            Some(record) => {
                let ServerIdentity { pid, port, .. } = record.server;
                self.stop_server(pid, Some(record))?;
                lines.push(format!("Dashboard server stopped (pid {pid})."));
                stopped.push(StoppedServer {
                    pid,
                    port,
                    recorded: true,
                });
            }
        }
        let failed = self.stop_strays(&strays, &mut lines, &mut stopped);
        let said = ServiceReport {
            lines,
            answer: ServiceStop {
                stopped,
                stale_record: stale,
            },
        };
        failed.map_or(Ok(said), Err)
    }

    /// Stop the servers the record doesn't name: each one that is an atm server; any other answering as one is only
    /// reported (ATM-673, audit C6), and the others are still stopped. The last refusal, if any.
    fn stop_strays(
        &self,
        strays: &[ServerIdentity],
        lines: &mut Vec<String>,
        stopped: &mut Vec<StoppedServer>,
    ) -> Option<Error> {
        let mut failed = None;
        for info in strays {
            let ServerIdentity { pid, port, .. } = *info;
            match self.stop_server(pid, None) {
                Ok(()) => {
                    lines.push(format!(
                    "Stopped a dashboard server the record didn't name (pid {pid}, port {port})."
                ));
                    stopped.push(StoppedServer {
                        pid,
                        port,
                        recorded: false,
                    });
                }
                Err(e) => {
                    eprintln!("atm: port {port}: {e}");
                    failed = Some(e);
                }
            }
        }
        failed
    }
}

fn real_path(path: &str) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path))
}

/// Whether the server runs an older dashboard than this atm's: an older version, or the same version but another
/// build of this atm's own dashboard (it was rebuilt since the server started). A newer server is left alone, so a
/// session still on an older atm never downgrades it; so is another install of the same version (its record names
/// another `plugin_root`), so installs don't restart the server in turn.
fn outdated(record: &ServerRecord) -> bool {
    let (mine, mine_build) = page_tags(PAGE);
    let theirs = record.server.version.as_deref().unwrap_or_default();
    let (a, b) = (parse_version(&mine), parse_version(theirs));
    if a != b {
        return a > b;
    }
    if let Some(theirs_root) = record.plugin_root.as_deref().filter(|r| !r.is_empty()) {
        let own = own_program().map(|p| p.shown()).unwrap_or_default();
        if real_path(theirs_root) != real_path(&own) {
            return false;
        }
    }
    !mine_build.is_empty() && mine_build != record.server.build.as_deref().unwrap_or_default()
}

impl DashboardService<'_> {
    /// Restart the user's server on the same port if it runs an older dashboard than this atm's. Cheap when there is
    /// nothing to do: one read of the record, and no request unless it is outdated. Never starts a server that isn't
    /// running. The new record, if it restarted one.
    ///
    /// # Errors
    /// The server lock, or a server that wouldn't stop or start.
    pub fn refresh(&self) -> Result<Option<ServerRecord>> {
        let Some(record) = self.read_record() else {
            return Ok(None);
        };
        if !outdated(&record) {
            return Ok(None);
        }
        let _lock = take_start_lock(self.runtime.server_record(), self.clock)?;
        let Some(live) = self.live_server() else {
            return Ok(None);
        };
        self.stop_server(live.server.pid, Some(&live))?;
        self.start_server(live.server.port).map(Some)
    }
}

/// A server the record doesn't name, as `atm service status --json` lists it.
#[derive(Serialize)]
struct ListedServer<'a> {
    pid: u32,
    port: u16,
    version: &'a Option<String>,
}

fn listed(server: &ServerIdentity) -> ListedServer<'_> {
    ListedServer {
        pid: server.pid,
        port: server.port,
        version: &server.version,
    }
}

/// `atm service status --json`: whether the server runs, its record's fields, its URL (none when it doesn't run), and
/// the servers the record doesn't name and those of an older atm.
#[derive(Serialize)]
struct ServiceStatus<'a> {
    running: bool,
    #[serde(flatten)]
    record: Option<&'a ServerRecord>,
    url: Option<String>,
    /// The SSH command that opens it from another machine (ATM-1030), this machine's name left for the user to write
    tunnel: Option<String>,
    /// Whether atm's login item starts it at login (ATM-1046); none on a system where atm has none
    starts_at_login: Option<bool>,
    unrecorded: Vec<ListedServer<'a>>,
    older_atms: Vec<ListedServer<'a>>,
}

/// The SSH command another machine runs to open the dashboard on `port` (ATM-1030; the README's section): its port
/// forwarded to this server's on `127.0.0.1`, any local port, as the server takes any. This machine's name is the
/// user's to write: the one it is known by over SSH, which atm can't know.
fn tunnel_command(port: u16) -> String {
    format!("ssh -N -L {port}:127.0.0.1:{port} <this machine>")
}

/// What `atm service install` did, `--json`.
#[derive(Serialize)]
struct LoginItemInstall {
    action: LoginItemAction,
    file: String,
    link: Option<String>,
}

/// What `atm service uninstall` did, `--json`.
#[derive(Serialize)]
struct LoginItemUninstall {
    removed: bool,
    file: String,
}

fn login_item_installed(item: &LoginItem, action: LoginItemAction, as_json: bool) {
    if as_json {
        print_json(&LoginItemInstall {
            action,
            file: item.file.shown(),
            link: item.link.as_deref().map(PathText::shown),
        });
        return;
    }
    let done = match action {
        LoginItemAction::Installed => "now starts at login",
        LoginItemAction::Updated => "now starts at login (its login item rewritten for this atm)",
        LoginItemAction::Unchanged => "already starts at login",
    };
    println!(
        "atm service {done}: {}. From your next login on; `atm service start` starts it now.",
        item.file.shown()
    );
}

fn login_item_uninstalled(item: &LoginItem, removed: bool, as_json: bool) {
    if as_json {
        print_json(&LoginItemUninstall {
            removed,
            file: item.file.shown(),
        });
    } else if removed {
        println!(
            "atm service no longer starts at login: {} removed. A server running now runs on; `atm service stop` stops it.",
            item.file.shown()
        );
    } else {
        println!("atm service wasn't starting at login: nothing to remove.");
    }
}

/// Whether atm's login item is installed on this system: none where atm has none (Windows), or no home folder.
fn starts_at_login(runtime: &AtmRuntime) -> Option<bool> {
    LoginItem::on(std::env::consts::OS, &**runtime.environment())
        .ok()
        .map(|item| item.installed())
}

impl DashboardService<'_> {
    fn serve_status(&self, as_json: bool, port: u16) {
        let home = &self.home;
        let record = self.live_server();
        let servers = self.servers_on(port);
        let strays = unrecorded_servers(home, &servers, record.as_ref().map(|r| r.server.pid));
        let older = older_atms_servers(self.legacy.as_deref(), &servers);
        let at_login = starts_at_login(self.runtime);
        if as_json {
            print_json(&ServiceStatus {
                running: record.is_some(),
                record: record.as_ref(),
                url: record.as_ref().map(|r| server_url(r.server.port, None)),
                tunnel: record.as_ref().map(|r| tunnel_command(r.server.port)),
                starts_at_login: at_login,
                unrecorded: strays.iter().map(listed).collect(),
                older_atms: older.iter().map(listed).collect(),
            });
            return;
        }
        match &record {
            None => println!("Dashboard server is not running."),
            Some(record) => {
                let now = self.clock.now();
                // Up since it started: none when its record says no time, or one still to come
                let up = record
                    .started_at
                    .and_then(|started| now.duration_since(started))
                    .unwrap_or_default();
                println!(
                    "Dashboard server running: {} (pid {}, dashboard {}, up {})",
                    server_url(record.server.port, None),
                    record.server.pid,
                    shown(record.server.version.as_deref()),
                    super::claim::format_duration(up)
                );
                println!(
                    "From another machine of yours: {}, then open {} there.",
                    tunnel_command(record.server.port),
                    server_url(record.server.port, None)
                );
            }
        }
        match at_login {
            Some(true) => println!("It starts at login (`atm service uninstall` stops that)."),
            Some(false) => println!("It doesn't start at login (`atm service install` makes it)."),
            None => {}
        }
        for info in &strays {
            println!(
                "Also running, without a record: pid {} on port {} (dashboard {}); `atm service stop` stops it.",
                info.pid,
                info.port,
                shown(info.version.as_deref())
            );
        }
        for info in &older {
            println!(
                "Also running: an older atm's server, still on ~/.agentic-task-manager: pid {} on port {} (dashboard {}). \
             It shows only the projects that atm listed; upgrade it, or stop it with its own `atm service stop`.",
                info.pid,
                info.port,
                shown(info.version.as_deref())
            );
        }
    }
}

/// What opens `url` in the user's browser (`open` on macOS, `explorer.exe` on Windows, `xdg-open` elsewhere; ATM-673,
/// audit C15: Windows has no `xdg-open`): atm's own command, with the URL it made, never through a shell.
fn browser_opener(url: &str) -> CommandLine {
    CommandLine::of(Path::new(opener_on(std::env::consts::OS)), [url])
}

/// The program that opens an address in the browser on the operating system `os` (as Rust names it).
fn opener_on(os: &str) -> &'static str {
    match os {
        "macos" => "open",
        "windows" => "explorer.exe",
        _ => "xdg-open",
    }
}

/// Open `url` in the user's browser, started among `processes` in `cwd`; said when it can't be.
fn open_browser(processes: &dyn Processes, url: &str, cwd: &Path) {
    if processes
        .start_detached(&browser_opener(url), cwd, None)
        .is_err()
    {
        println!("Could not open a browser; open {url} yourself.");
    }
}

/// `atm service [start|stop|status|install|uninstall]`: run the dashboard server in the background, or have it start at
/// login (ATM-1046).
///
/// # Errors
/// A `--dir` that isn't a folder, no task file to serve, a server that wouldn't start or stop.
pub fn service(args: &ServiceArgs, ctx: Context, folder: &WorkingFolder) -> Result<()> {
    let cwd = folder.path();
    let cwd = match &args.dir {
        Some(dir) => {
            let folder = atm_common::home::absolute(&cwd.join(dir));
            if !folder.is_dir() {
                return Err(Error::Invalid(format!("--dir {dir}: not a directory")));
            }
            folder
        }
        None => cwd.to_path_buf(),
    };
    let runtime = folder.runtime()?;
    let dashboard = DashboardService::of(runtime);
    if args.refresh {
        if ctx.dry_run {
            println!("[dry-run] would refresh the dashboard server if outdated");
            return Ok(());
        }
        let restarted = dashboard.refresh()?;
        let url = restarted.as_ref().map(|r| server_url(r.server.port, None));
        if ctx.json {
            print_json(&ServiceRefresh {
                restarted: restarted.is_some(),
                version: restarted.as_ref().and_then(|r| r.server.version.as_ref()),
                url: &url,
            });
        } else if let (Some(record), Some(url)) = (&restarted, &url) {
            println!(
                "Dashboard server restarted with dashboard {}: {url}",
                shown(record.server.version.as_deref())
            );
        }
        return Ok(());
    }
    match args.action.as_str() {
        "start" => {
            if ctx.dry_run {
                println!("[dry-run] would start the dashboard server");
                return Ok(());
            }
            dashboard.refresh()?;
            let (url, said) = serve_start(folder, &cwd, args.port, args.all)?;
            said.print(ctx.json);
            if args.open {
                open_browser(&**runtime.processes(), &url, &cwd);
            }
        }
        "stop" => {
            if ctx.dry_run {
                println!("[dry-run] would stop the dashboard server");
                return Ok(());
            }
            dashboard.serve_stop(args.port)?.print(ctx.json);
        }
        "install" | "uninstall" => {
            let item = LoginItem::on(std::env::consts::OS, &**runtime.environment())?;
            if ctx.dry_run {
                println!(
                    "[dry-run] would {} atm's login item: {}",
                    args.action,
                    item.file.shown()
                );
                return Ok(());
            }
            if args.action == "install" {
                let program = lasting_program(&own_program()?);
                login_item_installed(&item, item.install(&program)?, ctx.json);
            } else {
                login_item_uninstalled(&item, item.uninstall()?, ctx.json);
            }
        }
        _ => dashboard.serve_status(ctx.json, args.port),
    }
    Ok(())
}

/// `atm _serve <home> <port>`: the server process itself (atm-api), until it is stopped: atm's runtime as its
/// configuration has it in the folder's environment, in the state folder `home` (the one `atm service` records it
/// in). Served by atm-api's server, an adapter run by its integration tests and the CLI suite's `atm service`.
pub fn serve(home: &Path, port: u16, folder: &WorkingFolder) -> u8 {
    let home = atm_common::home::absolute(home);
    let loaded = folder.runtime().and_then(|running| {
        let parameters = atm_common::ConfigValues::of(&[(STATE_DIR_KEY, &home.to_string_lossy())])?;
        // The server opens projects' stores as the command does
        let stores = atm_lib::ProjectRuntime::stores(running).clone();
        atm_lib::AtmRuntime::load_in(Arc::clone(running.environment()), &parameters)
            .map(|runtime| runtime.with_stores(stores))
    });
    let served = loaded
        .map_err(|e| e.to_string())
        .and_then(|runtime| atm_api::serve(&runtime, port));
    if let Err(message) = &served {
        eprintln!("atm: {message}");
    }
    u8::from(served.is_err())
}

#[cfg(test)]
mod tests;
