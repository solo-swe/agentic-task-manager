//! A folder of its own for each test of what is kept in files (ATM-918): a project's logo, found in its working copy.
//! Removed when the test ends.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

pub(crate) struct TestDir(PathBuf);

impl TestDir {
    pub(crate) fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "atm-api-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("the system's temporary folder is writable");
        // Without Windows' `\\?\` prefix, as atm and git name the folder
        Self(atm_common::pathtext::canonical(&path).expect("the folder was just made"))
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    /// File `rest` in it with `content`, its folders made.
    pub(crate) fn with_file(&self, rest: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let file = self.0.join(rest);
        std::fs::create_dir_all(file.parent().expect("a file in the folder")).unwrap();
        std::fs::write(&file, content).unwrap();
        file
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
