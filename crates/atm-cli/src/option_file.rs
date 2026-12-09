//! The files `--*-file` options name (`--description-file`, `--json-file`, `--body-file`, `--summary-file`,
//! `--meta-file`; ATM-662): read through one door. Agents pass them, often from a scratch folder outside the project
//! (the skills say so), so any folder is fine; but a key or environment file, a file in a credentials folder, anything
//! but a regular file (`/dev/zero`, a FIFO) and anything over 1 MiB are refused, so a pre-approved command can't put a
//! key into the task files that `atm vcs commit` then commits.

use std::io::Read as _;
use std::path::{Component, Path};

use atm_common::secrets::{SECRET_FOLDERS, env_file, key_file};
use atm_common::{Error, Result};

/// The largest file an option reads.
pub const MAX_OPTION_FILE: u64 = 1024 * 1024;

/// `--<option> <file>`'s text, `file` relative to `cwd` or absolute.
///
/// # Errors
/// `Invalid` (exit code 2), one wording for every file that can't be used: missing or unreadable, a key or
/// environment file, one in a credentials folder (also through a symbolic link), not a regular file, over 1 MiB, not
/// UTF-8.
pub fn read_option_file(cwd: &Path, option: &str, file: &str) -> Result<String> {
    let refused = |why: String| Error::Invalid(format!("--{option} {file}: {why}"));
    // Where it really is: a symbolic link is judged by what it points to
    let path = std::fs::canonicalize(cwd.join(file))
        .map_err(|e| refused(format!("can't read it ({e})")))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if key_file(&name) || env_file(&name) {
        return Err(refused("atm doesn't read key or environment files".into()));
    }
    let in_secret_folder = path.components().any(|c| match c {
        Component::Normal(part) => SECRET_FOLDERS.contains(&part.to_string_lossy().as_ref()),
        _ => false,
    });
    if in_secret_folder {
        return Err(refused(format!(
            "atm doesn't read files in a credentials folder ({})",
            SECRET_FOLDERS.join(", ")
        )));
    }
    let meta = std::fs::metadata(&path).map_err(|e| refused(format!("can't read it ({e})")))?;
    if !meta.is_file() {
        return Err(refused("not a regular file".into()));
    }
    if meta.len() > MAX_OPTION_FILE {
        return Err(refused("larger than 1 MiB".into()));
    }
    // Read no more than the limit, should it grow meanwhile
    let mut bytes = Vec::new();
    std::fs::File::open(&path)
        .and_then(|f| f.take(MAX_OPTION_FILE + 1).read_to_end(&mut bytes))
        .map_err(|e| refused(format!("can't read it ({e})")))?;
    if bytes.len() as u64 > MAX_OPTION_FILE {
        return Err(refused("larger than 1 MiB".into()));
    }
    String::from_utf8(bytes).map_err(|_| refused("not UTF-8 text".into()))
}

#[cfg(test)]
mod tests;
