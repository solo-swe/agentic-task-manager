//! A logo's path alone: its type by extension, the paths refused, the usual places in order, and dots worked out.

mod folders;

use std::path::{Path, PathBuf};

use super::{LOGO_TYPES, candidates, logo_type, normalize};

#[test]
fn a_logo_is_one_of_four_image_types_by_its_extension_whatever_its_case() {
    // (path, content type)
    for (path, content_type) in [
        ("a.svg", "image/svg+xml"),
        ("b.PNG", "image/png"),
        ("brand/c.webp", "image/webp"),
        ("d.Ico", "image/x-icon"),
    ] {
        assert_eq!(logo_type(path).unwrap(), content_type, "{path}");
    }
}

#[test]
fn a_logo_path_that_is_empty_not_an_image_or_in_gits_or_atms_folder_is_refused_with_code_2() {
    // (path, message)
    for (path, message) in [
        ("", "no logo path given"),
        ("  ", "no logo path given"),
        (
            "logo.jpg",
            "logo.jpg: a logo is an SVG, PNG, WebP or ICO image",
        ),
        ("logo", "logo: a logo is an SVG, PNG, WebP or ICO image"),
        (
            "a.png/logo",
            "a.png/logo: a logo is an SVG, PNG, WebP or ICO image",
        ),
        (
            ".git/logo.svg",
            ".git/logo.svg: a logo isn't read from git's or atm's own folders",
        ),
        (
            ".GIT/logo.svg",
            ".GIT/logo.svg: a logo isn't read from git's or atm's own folders",
        ),
        (
            ".git./logo.svg",
            ".git./logo.svg: a logo isn't read from git's or atm's own folders",
        ),
        (
            r"a\.agentic-task-manager\logo.svg",
            r"a\.agentic-task-manager\logo.svg: a logo isn't read from git's or atm's own folders",
        ),
    ] {
        let error = logo_type(path).unwrap_err();
        assert_eq!(error.to_string(), message, "{path:?}");
        assert_eq!(error.code(), 2, "{path:?}");
    }
}

#[test]
fn the_usual_places_are_the_roots_svg_and_png_then_each_folder_by_type() {
    let places = candidates();
    assert_eq!(places[..3], ["logo.svg", "logo.png", ".github/logo.svg"]);
    assert_eq!(places.len(), 2 + 3 * LOGO_TYPES.len());
    assert_eq!(places.last().unwrap(), "assets/logo.ico");
}

#[test]
fn normalize_works_out_dots_without_reading_the_disk() {
    for (path, normal) in [
        ("/a/./b/../c", "/a/c"),
        ("/a/b/..", "/a"),
        ("a/../../b", "b"),
        ("/a/b", "/a/b"),
    ] {
        assert_eq!(normalize(Path::new(path)), PathBuf::from(normal), "{path}");
    }
}
