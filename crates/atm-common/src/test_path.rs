//! Made-up absolute paths for the unit tests whose fakes never touch the disk (a scripted git's working copy, a fake
//! environment's home folder, a project the memory store lists): absolute on the platform running the test, so the
//! code under test takes them as it takes a real one (ATM-994, CR-348's mechanism A). `/repo` isn't absolute on
//! Windows, which needs a drive: there atm would make it absolute from the current folder (`D:\repo`), and a file in
//! it would land outside it.
//!
//! A test that needs a real folder on the disk uses [`crate::test_dir::TestDir`] instead. Shared by every crate's tests
//! through atm-common's `test-dir` feature, as `TestDir` is.

use std::path::PathBuf;

/// What a made-up absolute path starts with on this platform: `/` on Unix, a drive on Windows.
const ROOT: &str = if cfg!(windows) { "C:/" } else { "/" };

/// The made-up absolute path `rest` names from the root (`repo`, `home/ana/.claude`), in the form atm writes one
/// (`/` between its parts, T-480): `/repo` on Unix, `C:/repo` on Windows. Never on the disk.
///
/// # Panics
/// When `rest` starts with `/` or names a drive: it is the part after the root.
#[must_use]
pub fn absolute(rest: &str) -> PathBuf {
    PathBuf::from(absolute_text(rest))
}

/// [`absolute`]'s path as text, for what takes a path as text (a fake environment's variables, a scripted git's
/// answer, a workspace file's entry).
///
/// # Panics
/// As [`absolute`].
#[must_use]
pub fn absolute_text(rest: &str) -> String {
    assert!(
        !rest.starts_with('/') && !rest.contains(':'),
        "{rest:?}: the part after the root"
    );
    format!("{ROOT}{rest}")
}

#[cfg(test)]
mod tests {
    use super::{absolute, absolute_text};
    use crate::PathText;

    #[test]
    fn a_made_up_path_is_absolute_here_and_written_as_atm_writes_one() {
        for rest in ["repo", "home/ana/.claude", ""] {
            let path = absolute(rest);
            assert!(path.is_absolute(), "{rest:?}: {path:?}");
            assert_eq!(path.shown(), absolute_text(rest));
        }
        assert_eq!(
            absolute_text("work/main"),
            if cfg!(windows) {
                "C:/work/main"
            } else {
                "/work/main"
            }
        );
        // A part joined onto it is in it
        assert!(absolute("repo").join("a.txt").starts_with(absolute("repo")));
    }

    #[test]
    #[should_panic(expected = "the part after the root")]
    fn a_rooted_rest_is_refused() {
        let _ = absolute("/repo");
    }
}
