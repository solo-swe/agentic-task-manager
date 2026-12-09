//! Option files read from a test's own folder: a text file anywhere, keys, environment files and credentials folders
//! refused (through a link too), and what isn't a small UTF-8 file refused.

use super::{MAX_OPTION_FILE, read_option_file};
use atm_common::Error;

struct Dir(std::path::PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn dir(name: &str) -> Dir {
    let path = std::env::temp_dir().join(format!("atm-option-file-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    Dir(path)
}
fn refusal(result: atm_common::Result<String>) -> String {
    match result {
        Err(Error::Invalid(message)) => message,
        other => panic!("not refused as a usage error: {other:?}"),
    }
}

#[test]
fn a_text_file_anywhere_is_read_relative_or_absolute() {
    let d = dir("ok");
    std::fs::write(d.0.join("summary.md"), "Why and what.\n").unwrap();
    assert_eq!(
        read_option_file(&d.0, "summary-file", "summary.md").unwrap(),
        "Why and what.\n"
    );
    let absolute = d.0.join("summary.md").to_string_lossy().into_owned();
    assert_eq!(
        read_option_file(Path::new("/"), "summary-file", &absolute).unwrap(),
        "Why and what.\n"
    );
}
use std::path::Path;

#[test]
fn key_and_environment_files_and_credentials_folders_are_refused() {
    let d = dir("keys");
    for name in ["id_ed25519", "server.pem", ".env", ".env.local"] {
        std::fs::write(d.0.join(name), "secret").unwrap();
        assert!(
            refusal(read_option_file(&d.0, "description-file", name))
                .contains("key or environment"),
            "{name}"
        );
    }
    std::fs::create_dir_all(d.0.join(".ssh")).unwrap();
    std::fs::write(d.0.join(".ssh/config"), "Host x").unwrap();
    assert!(
        refusal(read_option_file(&d.0, "description-file", ".ssh/config"))
            .contains("credentials folder")
    );
    // An example environment file is shared on purpose
    std::fs::write(d.0.join(".env.example"), "KEY=").unwrap();
    assert_eq!(
        read_option_file(&d.0, "description-file", ".env.example").unwrap(),
        "KEY="
    );
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_is_judged_by_what_it_points_to() {
    let d = dir("link");
    std::fs::create_dir_all(d.0.join(".ssh")).unwrap();
    std::fs::write(d.0.join(".ssh/id_rsa"), "secret").unwrap();
    std::os::unix::fs::symlink(d.0.join(".ssh/id_rsa"), d.0.join("notes.md")).unwrap();
    assert!(
        refusal(read_option_file(&d.0, "body-file", "notes.md")).contains("key or environment")
    );
}

#[test]
fn a_missing_file_a_folder_a_device_too_large_or_not_utf8_is_refused() {
    let d = dir("bad");
    assert!(
        refusal(read_option_file(&d.0, "body-file", "gone.md"))
            .starts_with("--body-file gone.md: can't read it")
    );
    std::fs::create_dir_all(d.0.join("folder")).unwrap();
    assert!(refusal(read_option_file(&d.0, "body-file", "folder")).contains("not a regular file"));
    #[cfg(unix)]
    assert!(
        refusal(read_option_file(&d.0, "body-file", "/dev/zero")).contains("not a regular file")
    );
    let big = usize::try_from(MAX_OPTION_FILE).unwrap() + 1;
    std::fs::write(d.0.join("big.md"), vec![b'x'; big]).unwrap();
    assert!(refusal(read_option_file(&d.0, "body-file", "big.md")).contains("larger than 1 MiB"));
    std::fs::write(d.0.join("max.md"), vec![b'x'; big - 1]).unwrap();
    assert!(
        read_option_file(&d.0, "body-file", "max.md").is_ok(),
        "1 MiB exactly is read"
    );
    std::fs::write(d.0.join("latin1.md"), [0xff, 0xfe]).unwrap();
    assert!(refusal(read_option_file(&d.0, "body-file", "latin1.md")).contains("not UTF-8"));
}
