//! How atm writes a path, in its output and its files, the same on every platform (T-480): `/` between the parts, as
//! git prints them (Windows takes `/` everywhere), and on Windows the real, long form of a path, never an 8.3 short
//! name (`RUNNER~1`), so that two spellings of one folder compare equal.

use std::path::{Path, PathBuf};

/// A path as atm prints and stores it: `/` between its parts. On Unix the path as it is.
pub trait PathText {
    /// The path's text, with `/` between its parts.
    fn shown(&self) -> String;
}

impl PathText for Path {
    fn shown(&self) -> String {
        slashed(&self.display().to_string())
    }
}

impl PathText for PathBuf {
    fn shown(&self) -> String {
        self.as_path().shown()
    }
}

/// `text` with `\` turned into `/` on Windows (where it is a separator); as it is elsewhere.
#[must_use]
pub fn slashed(text: &str) -> String {
    slashed_on(text, cfg!(windows))
}

/// `text` with `\` turned into `/` when `windows`; as it is otherwise.
fn slashed_on(text: &str, windows: bool) -> String {
    if windows {
        text.replace('\\', "/")
    } else {
        text.to_string()
    }
}

/// A Windows path's text without the verbatim prefix `canonicalize` adds (`\\?\C:\…` is `C:\…`, `\\?\UNC\server\…`
/// is `\\server\…`), with `/` between its parts.
#[cfg_attr(not(windows), allow(dead_code))]
fn windows_form(text: &str) -> String {
    let plain = if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else {
        text.strip_prefix(r"\\?\").unwrap_or(text).to_string()
    };
    slashed_on(&plain, true)
}

/// On Windows, `path`'s real form: the long names of its folders (no 8.3 short names) and its drive letter as the
/// system has it, without the `\\?\` prefix `canonicalize` adds, with `/` between the parts; the path as it is when
/// it doesn't exist. On Unix the path as it is: atm keeps the folders it is given (a symlinked folder stays itself).
///
/// This is the rule for a path atm **keeps or shows**. To **compare** two paths (is a file inside a folder?), resolve
/// both sides' links with [`canonical`] on every platform, as atm-vcs does (ATM-998): one spelled through a link and
/// one resolved are the same folder.
#[must_use]
#[cfg(windows)]
pub fn real(path: &Path) -> PathBuf {
    canonical(path).unwrap_or_else(|_| PathBuf::from(slashed(&path.display().to_string())))
}

/// On Unix the path as it is: atm keeps the folders it is given (a symlinked folder stays itself).
#[must_use]
#[cfg(not(windows))]
pub fn real(path: &Path) -> PathBuf {
    path.to_path_buf()
}

/// `fs::canonicalize` (links resolved), and on Windows without the `\\?\` prefix it adds, with `/` between the
/// parts, so the result compares with the paths atm makes (a `\\?\C:` prefix never equals `C:`).
///
/// # Errors
/// As `fs::canonicalize`: the path doesn't exist, or can't be read.
pub fn canonical(path: &Path) -> std::io::Result<PathBuf> {
    std::fs::canonicalize(path).map(native)
}

/// `..` and `.` worked out without reading links.
#[must_use]
pub fn normalize(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::ParentDir => {
                normal.pop();
            }
            std::path::Component::CurDir => {}
            other => normal.push(other),
        }
    }
    normal
}

/// A canonical path as atm writes it: on Windows, [`windows_form`]'s.
#[cfg(windows)]
#[expect(
    clippy::needless_pass_by_value,
    reason = "the same signature as Unix's, which returns the path it is given"
)]
fn native(canonical: PathBuf) -> PathBuf {
    PathBuf::from(windows_form(&canonical.display().to_string()))
}

/// A canonical path as atm writes it: on Unix, as it is.
#[cfg(not(windows))]
fn native(canonical: PathBuf) -> PathBuf {
    canonical
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_works_out_dots_without_reading_the_disk() {
        for (path, normal) in [
            ("/a/./b/../c", "/a/c"),
            ("/a/b/..", "/a"),
            ("a/../../b", "b"),
            ("/a/b", "/a/b"),
            ("/a/b/../c/./d", "/a/c/d"),
            ("./a", "a"),
        ] {
            assert_eq!(normalize(Path::new(path)), PathBuf::from(normal), "{path}");
        }
    }

    #[test]
    fn a_path_shows_with_slashes() {
        let path = Path::new("a").join("b").join("c.json");
        assert_eq!(path.shown(), "a/b/c.json");
    }

    /// T-480: Windows' separators turned to `/`, and a canonical path's verbatim prefix dropped, a share's kept as one
    #[test]
    fn a_windows_path_is_written_with_slashes_and_no_verbatim_prefix() {
        assert_eq!(slashed_on(r"C:\a\b", true), "C:/a/b");
        assert_eq!(slashed_on(r"a\b", false), r"a\b");
        for (canonical, written) in [
            (r"\\?\C:\Users\me", "C:/Users/me"),
            (r"\\?\UNC\server\share\x", "//server/share/x"),
            (r"D:\plain", "D:/plain"),
        ] {
            assert_eq!(windows_form(canonical), written, "{canonical}");
        }
    }

    #[test]
    fn a_canonical_path_is_the_folder_itself_or_its_error() {
        let here = canonical(Path::new(".")).unwrap();
        assert!(here.is_absolute());
        assert!(canonical(Path::new("no/such/folder")).is_err());
    }

    #[test]
    fn a_missing_path_is_kept() {
        let missing = Path::new("no/such/folder");
        assert_eq!(real(missing).shown(), "no/such/folder");
    }
}
