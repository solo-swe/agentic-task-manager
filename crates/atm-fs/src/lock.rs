//! The lock folder (the Python atm's `db/jsongit/lock.py`, docs/parallel-agents-design.md §4): the same protocol, so
//! the Python and the Rust atm can work on one project at once during the switch.
//!
//! A lock is a folder: creating it succeeds for exactly one process, on every system and file system. The holder
//! writes `owner.json` in it and removes the folder when done. A crashed holder leaves the folder behind, so a waiter
//! breaks the lock when its owner is provably gone (same host, process not running) or it is older than a minute.

use std::path::{Path, PathBuf};

use atm_common::PathText;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use std::{fs, io};

use atm_common::home::write_text_atomic;
use atm_common::py::to_json;
use atm_common::time::{now_iso, parse_iso, real_now};
use atm_common::{Error, Result};
use serde_json::{Value, json};

use crate::read_json;

/// The lock's folder, in the folder it locks.
pub const LOCK_DIR: &str = ".lock";
const LOCK_OWNER: &str = "owner.json";
/// Seconds a command waits for the lock (`ATM_LOCK_TIMEOUT` overrides).
const LOCK_TIMEOUT: f64 = 10.0;
/// A lock older than this is abandoned: commands hold it for milliseconds.
const LOCK_STALE: f64 = 60.0;
const LOCK_POLL: Duration = Duration::from_millis(50);
/// How many times the wait a waiter waits at most while the lock keeps changing hands (ATM-481): each new holder
/// starts the wait again, as a queue that moves isn't a stuck holder, but a waiter that keeps losing gives up in the end.
const LOCK_QUEUE_WAITS: u32 = 6;

fn lock_timeout() -> f64 {
    std::env::var("ATM_LOCK_TIMEOUT")
        .ok()
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(LOCK_TIMEOUT)
}

/// This machine's name, as `owner.json` records it.
fn host_name() -> String {
    sysinfo::System::host_name().unwrap_or_default()
}

/// Whether a process with this ID runs (a zombie, exited but not reaped, doesn't). When the system can't be asked,
/// it counts as running: a lock is broken only on proof that its owner is gone, or by its age.
fn pid_alive(pid: u32) -> bool {
    let pid = sysinfo::Pid::from_u32(pid);
    let Ok(mut system) = sysinfo::System::new() else {
        return true;
    };
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    system
        .process(pid)
        .is_some_and(|p| p.status() != sysinfo::ProcessStatus::Zombie)
}

fn owner_of(lock: &Path) -> Option<Value> {
    read_json(&lock.join(LOCK_OWNER))
}

/// Seconds since the lock was taken: from `owner.json`, or the folder itself if `owner.json` isn't written yet.
fn lock_age(lock: &Path, owner: Option<&Value>) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    // reason: seconds since 1970 fit an f64 exactly for millions of years
    let now = real_now() as f64;
    let since = match owner {
        Some(owner) => owner
            .get("acquired_at")
            .and_then(Value::as_str)
            .and_then(parse_iso)
            .map(|s| {
                #[allow(clippy::cast_precision_loss)] // reason: as above
                let s = s as f64;
                s
            }),
        None => fs::metadata(lock)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs_f64()),
    };
    since.map_or(0.0, |since| now - since)
}

fn lock_is_stale(lock: &Path, owner: Option<&Value>) -> bool {
    if let Some(o) = owner
        && o.get("host").and_then(Value::as_str) == Some(host_name().as_str())
        && let Some(pid) = o
            .get("pid")
            .and_then(Value::as_u64)
            .and_then(|p| u32::try_from(p).ok())
        && !pid_alive(pid)
    {
        return true;
    }
    lock_age(lock, owner) > LOCK_STALE
}

/// Move a stale lock aside; true if this process broke it. Rename first, then check the owner inside the renamed
/// folder (docs/security-review.md F13): if what was moved isn't the stale lock judged here, it goes back.
fn break_lock(lock: &Path, owner: Option<&Value>) -> bool {
    let name = lock
        .file_name()
        .map_or_else(|| LOCK_DIR.into(), |n| n.to_string_lossy().into_owned());
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    let aside = lock.with_file_name(format!("{name}.stale.{}.{nanos:08x}", std::process::id()));
    if fs::rename(lock, &aside).is_err() {
        return false;
    }
    if owner_of(&aside).as_ref() != owner {
        // Someone else's live lock: put it back (unless a newer one is in place already)
        let _ = fs::rename(&aside, lock);
        return false;
    }
    let _ = fs::remove_dir_all(&aside);
    true
}

fn describe_owner(owner: Option<&Value>) -> String {
    match owner {
        None => "another process".into(),
        Some(o) => {
            let field = |key: &str| atm_common::py::py_str_opt(o.get(key));
            format!(
                "pid {} on {} since {}",
                field("pid"),
                field("host"),
                field("acquired_at")
            )
        }
    }
}

/// The locks this process holds, removed if it is stopped with SIGTERM (as Python's handler exits through them).
static HELD: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Without SIGTERM (Windows) there is nothing to release on.
#[cfg(not(unix))]
fn release_on_sigterm() {}

#[cfg(unix)]
fn release_on_sigterm() {
    static ON_SIGTERM: std::sync::Once = std::sync::Once::new();
    ON_SIGTERM.call_once(|| {
        if let Ok(mut signals) = signal_hook::iterator::Signals::new([signal_hook::consts::SIGTERM])
        {
            std::thread::spawn(move || {
                if signals.forever().next().is_some() {
                    for lock in HELD.lock().map(|h| h.clone()).unwrap_or_default() {
                        let _ = fs::remove_dir_all(lock);
                    }
                    std::process::exit(128 + signal_hook::consts::SIGTERM);
                }
            });
        }
    });
}

/// The lock of a folder, held until it is dropped.
#[derive(Debug)]
pub struct Lock {
    path: PathBuf,
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
        if let Ok(mut held) = HELD.lock() {
            held.retain(|p| p != &self.path);
        }
    }
}

fn io_error(path: &Path) -> impl Fn(io::Error) -> Error + '_ {
    move |e| Error::failed(format!("{}: {e}", path.shown()))
}

/// What tells one holding of the lock from the next: the owner's `token`, unique to each holding (ATM-481), else the
/// rest of `owner.json` (a lock written by an older atm).
fn holding(owner: Option<&Value>) -> Option<Value> {
    owner.map(|o| o.get("token").cloned().unwrap_or_else(|| o.clone()))
}

/// A token unique to one holding of a lock: the process, the time and a count.
fn new_token() -> String {
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let count = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{}-{nanos:x}-{count}", std::process::id())
}

/// How long a waiter waits for the lock: `wait` from when it started, again from each time it sees the lock change
/// hands (a queue that moves, ATM-481), and never more than [`LOCK_QUEUE_WAITS`] waits in all. Kept apart from the
/// lock's files so it can be tested on made-up times: on a shared CI runner a thread handing the lock around can
/// stall longer than any wait a test can afford (CI runs 44013270217, 44014913433, 44016638568).
struct Queue {
    wait: Duration,
    deadline: Instant,
    last_deadline: Instant,
    seen: Option<Value>,
}

impl Queue {
    fn new(wait: Duration, start: Instant) -> Self {
        Self {
            wait,
            deadline: start + wait,
            last_deadline: start + wait * LOCK_QUEUE_WAITS,
            seen: None,
        }
    }

    /// The lock is taken, by `holding` as far as it could be read, at `now`: whether to wait on (false: time's up).
    fn waits_on(&mut self, holding: Option<Value>, now: Instant) -> bool {
        if let Some(holding) = holding
            && self.seen.as_ref() != Some(&holding)
        {
            if self.seen.is_some() {
                self.deadline = (now + self.wait).min(self.last_deadline);
            }
            self.seen = Some(holding);
        }
        now < self.deadline
    }
}

/// Take the lock of `directory` (creating the folder if needed), waiting for it up to `timeout` seconds
/// (`ATM_LOCK_TIMEOUT`, else 10, when None; 0 tries once). The wait starts again each time the lock changes hands
/// (a queue that moves, ATM-481), up to [`LOCK_QUEUE_WAITS`] times the wait in all ([`Queue`]).
///
/// # Errors
/// When the lock stays taken by a live holder until the time is up, or the folder can't be written.
pub fn lock(directory: &Path, timeout: Option<f64>) -> Result<Lock> {
    fs::create_dir_all(directory).map_err(io_error(directory))?;
    let lock = directory.join(LOCK_DIR);
    let wait = Duration::from_secs_f64(timeout.unwrap_or_else(lock_timeout).max(0.0));
    let mut queue = Queue::new(wait, Instant::now());
    release_on_sigterm();
    loop {
        match fs::create_dir(&lock) {
            Ok(()) => break,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                let owner = owner_of(&lock);
                if lock_is_stale(&lock, owner.as_ref()) && break_lock(&lock, owner.as_ref()) {
                    continue;
                }
                // Another holder than the last one seen: the queue moves, so the wait starts again
                if !queue.waits_on(holding(owner.as_ref()), Instant::now()) {
                    return Err(Error::failed(format!(
                        "timed out waiting for the lock {} (held by {})",
                        lock.shown(),
                        describe_owner(owner.as_ref())
                    )));
                }
                std::thread::sleep(LOCK_POLL);
            }
            // Windows refuses a folder whose last holder is still removing it (its delete pending): the lock is
            // about to be free, so try again
            Err(e)
                if cfg!(windows)
                    && e.kind() == io::ErrorKind::PermissionDenied
                    && Instant::now() < queue.deadline =>
            {
                std::thread::sleep(LOCK_POLL);
            }
            Err(e) => return Err(io_error(&lock)(e)),
        }
    }
    if let Ok(mut held) = HELD.lock() {
        held.push(lock.clone());
    }
    let held = Lock { path: lock };
    let owner = json!({"host": host_name(), "pid": std::process::id(), "acquired_at": now_iso(), "token": new_token()});
    write_text_atomic(&held.path.join(LOCK_OWNER), &(to_json(&owner) + "\n"))
        .map_err(io_error(&held.path))?;
    Ok(held)
}

#[cfg(test)]
mod tests;

/// The lock against the system's processes and time, for real
#[cfg(test)]
mod integration_tests;
