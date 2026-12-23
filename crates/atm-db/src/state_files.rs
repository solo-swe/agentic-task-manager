//! The state folder's files, each config ([`atm_common::config`]): read, written atomically (readable by its owner
//! only), and moved from the JSON file an earlier atm wrote in its place.

use std::path::{Path, PathBuf};

use atm_common::home::{ensure_home, write_private_atomic};
use atm_common::{ConfigValues, Error, Instant, PathText, Result};

/// Where `file`, which atm can't read, is moved: `<file>.damaged-<time>`.
pub(crate) fn damaged_name(file: &Path) -> PathBuf {
    let stamp: String = Instant::now()
        .to_string()
        .chars()
        .filter(|c| *c != '-' && *c != ':')
        .collect();
    PathBuf::from(format!("{}.damaged-{stamp}", file.shown()))
}

/// The config file `file` holds an earlier atm's JSON file `json` as config, when it isn't there yet: `convert` reads
/// the JSON's text (none: it can't, and the JSON is moved aside). The JSON goes once the config is written. A step that
/// fails leaves both as they were, for the next read to try again; two processes moving at once write the same.
pub fn move_to_config(json: &Path, file: &Path, convert: impl Fn(&str) -> Option<ConfigValues>) {
    if file.exists() || !json.is_file() {
        return;
    }
    let Ok(text) = std::fs::read_to_string(json) else {
        return;
    };
    match convert(&text) {
        Some(values) => {
            if write_config(file, &values).is_ok() {
                let _ = std::fs::remove_file(json);
            }
        }
        None => {
            let _ = std::fs::rename(json, damaged_name(json));
        }
    }
}

/// The config in `file`: none when there is none; an error saying why when it can't be read.
pub(crate) fn read_config(file: &Path) -> Result<Option<ConfigValues>> {
    match std::fs::read_to_string(file) {
        Ok(text) => ConfigValues::parse(&text).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::failed(format!("{}: {e}", file.shown()))),
    }
}

/// The config in `file`, read leniently: none when there is none or it can't be read.
#[must_use]
pub fn config_or_default(file: &Path) -> ConfigValues {
    read_config(file).ok().flatten().unwrap_or_default()
}

/// The folder `file` is in, made (private) if it isn't there.
fn ensure_folder_of(file: &Path) -> Result<()> {
    file.parent().map_or(Ok(()), |folder| {
        ensure_home(folder).map_err(|e| Error::failed(format!("{}: {e}", folder.shown())))
    })
}

/// Write `values` to `file`, atomically.
///
/// # Errors
/// `Failed`: its folder or the file can't be written.
pub fn write_config(file: &Path, values: &ConfigValues) -> Result<()> {
    ensure_folder_of(file)?;
    write_private_atomic(file, &values.to_text())
        .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))
}

#[cfg(test)]
mod tests;
