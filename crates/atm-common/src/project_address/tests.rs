use std::path::{Path, PathBuf};

use super::{FILE_SCHEME, ProjectAddress};
use crate::Error;

/// Each way an address is written, read as its scheme and location
#[test]
fn an_address_is_a_scheme_and_a_location_and_a_plain_path_is_a_folders() {
    for (text, scheme, location, shown) in [
        (
            "/home/me/app",
            "file",
            "/home/me/app",
            "file:///home/me/app",
        ),
        (
            "file:///home/me/app",
            "file",
            "/home/me/app",
            "file:///home/me/app",
        ),
        (
            r"C:\work\app",
            "file",
            r"C:\work\app",
            r"file://C:\work\app",
        ),
        ("memory:app", "memory", "app", "memory:app"),
        (
            "atm+https://host/p1",
            "atm+https",
            "//host/p1",
            "atm+https://host/p1",
        ),
        (
            "relative/app",
            "file",
            "relative/app",
            "file://relative/app",
        ),
    ] {
        let address = ProjectAddress::parse(text).unwrap();
        assert_eq!(
            (
                address.scheme(),
                address.location(),
                address.to_string().as_str()
            ),
            (scheme, location, shown),
            "{text}"
        );
        assert_eq!(
            ProjectAddress::parse(&address.to_string()).unwrap(),
            address,
            "{text}: read back as written"
        );
    }
}

#[test]
fn only_a_file_address_has_a_folder() {
    let folder = ProjectAddress::of_folder(Path::new("/home/me/app"));
    assert_eq!(folder.scheme(), FILE_SCHEME);
    assert_eq!(folder.folder(), Some(PathBuf::from("/home/me/app")));
    assert_eq!(folder, ProjectAddress::parse("/home/me/app").unwrap());
    assert_eq!(ProjectAddress::parse("memory:app").unwrap().folder(), None);
}

/// A folder of several parts is addressed as atm writes a path, `/` between every part, so the address a workspace
/// keeps and shows is the same on every platform (T-480, ATM-995)
#[test]
fn a_folders_address_has_its_path_as_atm_writes_one() {
    let base = crate::test_dir::TestDir::new();
    let folder = base.path().join("work").join("app");
    let address = ProjectAddress::of_folder(&folder);
    let shown = crate::PathText::shown(&folder);
    assert_eq!(address.location(), shown);
    assert_eq!(address.to_string(), format!("file://{shown}"));
    assert_eq!(address.folder(), Some(PathBuf::from(&shown)));
}

#[test]
fn nothing_or_a_scheme_with_nothing_after_it_is_no_address() {
    for text in ["", "memory:", "file://"] {
        assert!(
            matches!(ProjectAddress::parse(text), Err(Error::Invalid(_))),
            "{text:?}"
        );
    }
}

/// What isn't a scheme is part of a path: one letter (a drive), a capital, a first character that isn't a letter
#[test]
fn what_isnt_a_scheme_is_read_as_a_path() {
    for text in ["c:/app", "Memory:app", "1x:app", "my_scheme:app", ":app"] {
        let address = ProjectAddress::parse(text).unwrap();
        assert_eq!(
            (address.scheme(), address.location()),
            (FILE_SCHEME, text),
            "{text}"
        );
    }
}
