//! Option files read from a test's own folder: a text file anywhere, keys, environment files and credentials folders
//! refused (through a link too), and what isn't a small UTF-8 file refused.

use std::path::Path;

use atm_common::Error;
use atm_common::test_dir::TestDir;

use super::{MAX_OPTION_FILE, read_option_file};

fn refusal(result: atm_common::Result<String>) -> String {
    match result {
        Err(Error::Invalid(message)) => message,
        other => panic!("not refused as a usage error: {other:?}"),
    }
}

#[test]
fn a_text_file_anywhere_is_read_relative_or_absolute() {
    let d = TestDir::new();
    let file = d.with_file("summary.md", "Why and what.\n");
    assert_eq!(
        read_option_file(d.path(), "summary-file", "summary.md").unwrap(),
        "Why and what.\n"
    );
    let absolute = file.to_string_lossy().into_owned();
    assert_eq!(
        read_option_file(Path::new("/"), "summary-file", &absolute).unwrap(),
        "Why and what.\n"
    );
}

#[test]
fn key_and_environment_files_and_credentials_folders_are_refused() {
    let d = TestDir::new();
    for name in ["id_ed25519", "server.pem", ".env", ".env.local"] {
        d.with_file(name, "secret");
        assert!(
            refusal(read_option_file(d.path(), "description-file", name))
                .contains("key or environment"),
            "{name}"
        );
    }
    d.with_file(".ssh/config", "Host x");
    assert!(
        refusal(read_option_file(
            d.path(),
            "description-file",
            ".ssh/config"
        ))
        .contains("credentials folder")
    );
    // An example environment file is shared on purpose
    d.with_file(".env.example", "KEY=");
    assert_eq!(
        read_option_file(d.path(), "description-file", ".env.example").unwrap(),
        "KEY="
    );
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_is_judged_by_what_it_points_to() {
    let d = TestDir::new();
    let key = d.with_file(".ssh/id_rsa", "secret");
    std::os::unix::fs::symlink(key, d.path().join("notes.md")).unwrap();
    assert!(
        refusal(read_option_file(d.path(), "body-file", "notes.md")).contains("key or environment")
    );
}

#[test]
fn a_missing_file_a_folder_a_device_too_large_or_not_utf8_is_refused() {
    let d = TestDir::new();
    assert!(
        refusal(read_option_file(d.path(), "body-file", "gone.md"))
            .starts_with("--body-file gone.md: can't read it")
    );
    std::fs::create_dir_all(d.path().join("folder")).unwrap();
    assert!(
        refusal(read_option_file(d.path(), "body-file", "folder")).contains("not a regular file")
    );
    #[cfg(unix)]
    assert!(
        refusal(read_option_file(d.path(), "body-file", "/dev/zero"))
            .contains("not a regular file")
    );
    let big = usize::try_from(MAX_OPTION_FILE).unwrap() + 1;
    d.with_file("big.md", vec![b'x'; big]);
    assert!(
        refusal(read_option_file(d.path(), "body-file", "big.md")).contains("larger than 1 MiB")
    );
    d.with_file("max.md", vec![b'x'; big - 1]);
    assert!(
        read_option_file(d.path(), "body-file", "max.md").is_ok(),
        "1 MiB exactly is read"
    );
    d.with_file("latin1.md", [0xff, 0xfe]);
    assert!(refusal(read_option_file(d.path(), "body-file", "latin1.md")).contains("not UTF-8"));
}
