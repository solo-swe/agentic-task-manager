//! The paths the document viewer takes: their shape, hidden files, key files.

use super::*;
use crate::Error;

fn invalid(path: &str) -> bool {
    matches!(DocumentPath::parse(path), Err(Error::Invalid(_)))
}

fn refused(path: &str) -> bool {
    matches!(DocumentPath::parse(path), Err(Error::Refused(_)))
}

#[test]
fn a_path_is_relative_normalized_and_none_of_gits_atms_environments_or_keys() {
    assert_eq!(
        DocumentPath::parse("docs/x.md").unwrap().as_str(),
        "docs/x.md"
    );
    for bad in ["", "/etc/passwd", "a/../b", "a//b", "a\\b"] {
        assert!(invalid(bad), "{bad}");
    }
    for path in [
        ".env",
        "a/.git/config",
        "keys/server.PEM",
        "id_rsa",
        "id_ed25519.pub",
    ] {
        assert!(refused(path), "{path}");
    }
    assert!(DocumentPath::parse("id_rsa_notes.md").is_ok());
}

#[test]
fn a_path_of_512_characters_is_taken_and_one_longer_is_invalid() {
    let at_limit = "a".repeat(DOCUMENT_PATH_MAX);
    assert!(DocumentPath::parse(&at_limit).is_ok());
    assert!(invalid(&format!("{at_limit}a")));
    // Characters are counted, not bytes
    assert!(DocumentPath::parse(&"é".repeat(DOCUMENT_PATH_MAX)).is_ok());
}

#[test]
fn a_path_that_isnt_a_normalized_relative_one_is_invalid() {
    for bad in ["a\0b", "a/./b", "./a", "a/", "..", "/", "a/b/.."] {
        assert!(invalid(bad), "{bad:?}");
    }
}

/// ATM-598, CR-3: hidden files shown, in the working copy and at a revision, but not git's or atm's folders,
/// environment files or key files; its shape checked as any path's
#[test]
fn a_hidden_file_is_shown_but_not_gits_atms_environments_or_keys() {
    for shown in [
        ".github/workflows/ci.yml",
        ".gitignore",
        ".gitattributes",
        "docs/.hidden/x.md",
        ".env.example",
        "app/.env.sample",
        ".env.TEMPLATE",
        ".prettierrc",
        "src/.environment.ts",
    ] {
        assert_eq!(DocumentPath::parse(shown).unwrap().as_str(), shown);
    }
    for path in [
        ".git/config",
        "sub/.git/HEAD",
        ".agentic-task-manager/tasks.json",
        // In any case, and as Windows reads trailing dots and spaces (ATM-671)
        ".GIT/config",
        "sub/.Git/HEAD",
        ".Agentic-Task-Manager/tasks.json",
        ".git./config",
        ".git /config",
        ".env",
        "src/.env.local",
        ".ENV.production",
        ".ssh/id_rsa",
        "certs/.server.pem",
    ] {
        assert!(refused(path), "{path}");
    }
    for bad in ["", "/etc/passwd", "a/../b", "a\\b", "./a"] {
        assert!(invalid(bad), "{bad:?}");
    }
}

#[test]
fn every_key_file_name_is_refused_in_any_case_and_only_by_its_name() {
    for key in [
        "a.pem",
        "a.key",
        "a.p12",
        "a.pfx",
        "a.keystore",
        "a.jks",
        "certs/SERVER.KEY",
        "id_rsa",
        "id_dsa",
        "id_ecdsa",
        "ssh/id_ed25519",
        "ID_RSA.pub",
        "id_ecdsa.old",
    ] {
        assert!(refused(key), "{key}");
    }
    // Only the file's own name: a folder named like a key, a key's name inside another name, are shown
    for shown in [
        "x.pem/notes.md",
        "a.pem.md",
        "keys.md",
        "pem",
        "id_rsa_backup",
        "my_id_rsa",
    ] {
        assert!(DocumentPath::parse(shown).is_ok(), "{shown}");
    }
}
