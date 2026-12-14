//! The user's folders and atomic writes: atm's state folder (ADR-003 §2: `ATM_STATE_DIR`, else the platform's app data
//! folder for atm's identifier), `~` in a path, each as an environment names them (ATM-987: the runtime's, a fake one
//! in the unit tests), and replacing a file so readers never see half of it.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::Environment;

/// `~/<rest>` in `home`, or the text as it is when there is none.
#[must_use]
pub fn in_home_of(home: Option<&Path>, rest: &str) -> PathBuf {
    home.map_or_else(
        || PathBuf::from(format!("~/{rest}")),
        |home| home.join(rest),
    )
}

/// atm's identifier, the name of its state folder in the platform's app data folder; the app's `tauri.conf.json` has
/// the same (checked by the app's tests). Fixed: changing it would move everyone's data (ADR-003).
pub const APP_ID: &str = "com.solo-swe.atm";

/// Where atm kept its state before ADR-003, in the home folder.
pub const LEGACY_FOLDER: &str = ".agentic-task-manager";

/// The note left in the legacy folder once its content moved.
pub const MOVED_NOTE: &str = "MOVED.txt";

/// The configuration key naming atm's state folder (ADR-013 §5; its variable is `ATM_STATE_DIR`).
pub const STATE_DIR_KEY: &str = "state.dir";

/// The variables that set atm's state folder, the first set winning: `ATM_STATE_DIR`, then `ATM_HOME` (its older name).
const STATE_DIR_VARIABLES: [&str; 2] = ["ATM_STATE_DIR", "ATM_HOME"];

/// atm's state folder (the workspaces, the server's record, the installed skills; ADR-003 §2) as `environment` names
/// it (ATM-918: the runtime's, a fake one in a unit test, so the test never writes the user's): `ATM_STATE_DIR` when
/// set, else `ATM_HOME`, then the config file's `state.dir` (one that can't be read is passed over here; `AtmConfig`
/// refuses it), else the platform's app data folder for [`APP_ID`] (`~/Library/Application Support/…` on macOS,
/// `$XDG_DATA_HOME/…` on Linux, `%APPDATA%\…` on Windows). That one takes in the content of
/// `~/.agentic-task-manager` the first time (`move_legacy_state`).
#[must_use]
pub fn state_dir_in(environment: &dyn Environment) -> PathBuf {
    let home = environment.home_folder();
    let set = STATE_DIR_VARIABLES
        .iter()
        .find_map(|name| environment.var(name));
    if let Some(folder) = set {
        return absolute(&expand(Path::new(&folder), home.as_deref()));
    }
    let configured = crate::config::ConfigFile::read_in(environment)
        .ok()
        .and_then(|config| config.path(STATE_DIR_KEY, home.as_deref()));
    if let Some(folder) = configured {
        return absolute(&folder);
    }
    let state = platform_state_dir(environment);
    if let Some(home) = &home {
        move_legacy_state(&home.join(LEGACY_FOLDER), &state);
    }
    state
}

/// A file's name for `key` (a folder, a session and a folder, …): the first 16 hex digits of its SHA-256, then `ext`,
/// so a key of any length or character makes a short, safe name (ATM-681: the one rule).
#[must_use]
pub fn keyed_file_name(key: &str, ext: &str) -> String {
    format!("{}{ext}", &crate::sha256::sha256_hex(key.as_bytes())[..16])
}

/// The legacy folder an older atm may still write to, when `home` is the state folder its content moved to (T-501):
/// `~/.agentic-task-manager` once it holds the move's note, and only for the platform's state folder, never one set
/// with `ATM_STATE_DIR` or `ATM_HOME` (a test's or another setup's must never take in the user's projects). Both
/// folders as `environment` names them.
#[must_use]
pub fn legacy_folder_of(home: &Path, environment: &dyn Environment) -> Option<PathBuf> {
    if !is_platform_state_dir(home, environment) {
        return None;
    }
    let legacy = environment.home_folder()?.join(LEGACY_FOLDER);
    legacy.join(MOVED_NOTE).is_file().then_some(legacy)
}

/// Whether `state` is the platform's state folder for atm, with neither `ATM_STATE_DIR` nor `ATM_HOME` set, as
/// `environment` names both: the user's own atm, never a test's or another setup's. Told apart by the path alone, so
/// nothing is read. Only that one takes in the legacy folder (T-501), and only its `atm service` serves corridor's
/// socket, whose fixed path can't follow a moved state folder (ATM-1033).
#[must_use]
pub fn is_platform_state_dir(state: &Path, environment: &dyn Environment) -> bool {
    let overridden = STATE_DIR_VARIABLES
        .iter()
        .any(|name| environment.var(name).is_some());
    !overridden && state == platform_state_dir(environment)
}

/// The platform's app data folder for atm, as `environment` names it (the user's home folder's when the platform names
/// none).
fn platform_state_dir(environment: &dyn Environment) -> PathBuf {
    environment.data_folder().map_or_else(
        || in_home_of(environment.home_folder().as_deref(), APP_ID),
        |data| data.join(APP_ID),
    )
}

/// Move the legacy folder's content to `state`, once: only while `state` doesn't exist yet. The folder itself is
/// renamed (one atomic step, so two atm processes starting together can't both move it), then made again holding a
/// note that says where its content went. Nothing happens when it can't be moved (another volume, a file in use on
/// Windows): atm then starts with an empty state folder, and the note isn't written.
pub fn move_legacy_state(legacy: &Path, state: &Path) {
    if state.exists() || !legacy.is_dir() || legacy.join(MOVED_NOTE).exists() {
        return;
    }
    if let Some(parent) = state.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if fs::rename(legacy, state).is_err() {
        return;
    }
    if ensure_home(legacy).is_ok() {
        let note = format!(
            "atm's state (its workspaces, the dashboard server's record, the installed skills) moved to\n{}\n\
             Set ATM_STATE_DIR to use another folder.\n",
            crate::PathText::shown(state)
        );
        let _ = write_text_atomic(&legacy.join(MOVED_NOTE), &note);
    }
}

/// A leading `~` as the home folder `home`; the path as it is without one.
pub(crate) fn expand(path: &Path, home: Option<&Path>) -> PathBuf {
    match (path.strip_prefix("~"), home) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => path.to_path_buf(),
    }
}

/// The path from the current folder, without resolving links.
#[must_use]
pub fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Create atm's folder, readable by its owner only: it lists the user's projects and the server's pid and port
/// (docs/security-review.md F18). One that exists already, or was moved here, is made its owner's only too (ATM-673,
/// audit C10: it kept whatever it had).
///
/// # Errors
/// When the folder can't be created, or its permissions set.
pub fn ensure_home(home: &Path) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(home)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if fs::metadata(home)?.permissions().mode() & 0o777 != 0o700 {
            fs::set_permissions(home, fs::Permissions::from_mode(0o700))?;
        }
    }
    Ok(())
}

/// Replace a file so readers only ever see the complete old or the complete new content.
///
/// # Errors
/// When the file can't be written or moved into place (the partial file is removed).
pub fn write_text_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    write_atomic(path, text, false)
}

/// [`write_text_atomic`], the file readable by its owner only (0600 on Unix): what atm keeps in its state folder (the
/// workspaces, the server's record, a person's drafts, a watch's cursor; ATM-673, audit C10).
///
/// # Errors
/// As [`write_text_atomic`].
pub fn write_private_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    write_atomic(path, text, true)
}

fn write_atomic(path: &Path, text: &str, private: bool) -> std::io::Result<()> {
    let name = path
        .file_name()
        .map_or_else(|| "file".into(), |n| n.to_string_lossy().into_owned());
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    let partial = path.with_file_name(format!("{name}.{}.{nanos:08x}.tmp", std::process::id()));
    let written = (|| {
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        if private {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        #[cfg(not(unix))]
        let _ = private;
        let mut file = options.open(&partial)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&partial, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&partial);
    }
    written
}

#[cfg(test)]
mod tests;
