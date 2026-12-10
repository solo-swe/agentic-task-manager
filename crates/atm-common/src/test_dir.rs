//! A folder of a test's own (ATM-918, ATM-922): the seam of a unit kept in files (the workspaces' state folder, a
//! reviewer's drafts, a review folder), never the user's. Removed when the test ends. Every crate's tests share it,
//! through atm-common's `test-dir` feature, turned on in their dev-dependencies only.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

/// Named by the test process and a count, so tests running at once never share one; a folder a process of the same
/// number left is emptied first.
pub struct TestDir(PathBuf);

impl TestDir {
    /// A new, empty folder in the system's temporary folder.
    ///
    /// # Panics
    /// When the system's temporary folder can't be written.
    #[expect(
        clippy::new_without_default,
        reason = "it makes a folder on disk: not a default value"
    )]
    #[must_use]
    pub fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "atm-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("the system's temporary folder is writable");
        // Without Windows' `\\?\` prefix (pathtext::canonical): the form atm and git name the folder by, so a path atm
        // returns compares equal, and git takes the folder as a submodule's URL
        Self(crate::pathtext::canonical(&path).expect("the folder was just made"))
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// File `rest` (a path in the folder) with `content`, its folders made; its path.
    ///
    /// # Panics
    /// When the folder can't be written.
    pub fn with_file(&self, rest: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let file = self.0.join(rest);
        std::fs::create_dir_all(file.parent().expect("a file in the folder"))
            .expect("the folder is writable");
        std::fs::write(&file, content).expect("the folder is writable");
        file
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::TestDir;

    #[test]
    fn a_test_dir_is_its_own_holds_its_files_and_is_gone_when_dropped() {
        let (one, two) = (TestDir::new(), TestDir::new());
        assert_ne!(one.path(), two.path());
        let file = one.with_file("a/b.txt", "text");
        assert_eq!(file, one.path().join("a/b.txt"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "text");
        let path = one.path().to_path_buf();
        drop(one);
        assert!(!path.exists());
        assert!(two.path().is_dir());
    }
}
