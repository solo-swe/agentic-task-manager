use crate::*;

#[test]
fn without_a_working_copy_nothing_is_read() {
    let none: Option<&atm_vcs::Vcs> = None;
    let path = |p: &str| DocumentPath::parse(p).unwrap();
    let at = ObjectId::parse(&"a".repeat(40)).unwrap();
    assert!(matches!(
        read_document(none, &path("a.md")),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        document_stamp(none, &path("a.md")),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        read_image(none, &path("a.png")),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        read_document_at(none, &at, &path("a.md")),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        read_image_at(none, &at, &path("a.png")),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn every_kind_of_file_is_known_by_its_last_segments_extension_or_whole_name() {
    for (path, kind) in [
        ("README.MD", ("markdown", None)),
        ("notes.markdown", ("markdown", None)),
        ("a.png", ("image", Some("image/png"))),
        ("a.JPG", ("image", Some("image/jpeg"))),
        ("a.jpeg", ("image", Some("image/jpeg"))),
        ("a.gif", ("image", Some("image/gif"))),
        ("a.webp", ("image", Some("image/webp"))),
        ("web/App.svelte", ("code", Some("svelte"))),
        ("Cargo.toml", ("code", Some("toml"))),
        ("src/Makefile", ("code", Some("makefile"))),
        ("fix.patch", ("code", Some("diff"))),
        ("a.tar.gz", ("text", None)),
        ("a.test.ts", ("code", Some("ts"))),
        ("LICENSE", ("text", None)),
        (".bashrc", ("text", None)),
        ("src.rs/notes", ("text", None)),
        ("makefile", ("text", None)),
    ] {
        let (found, detail) = document_kind(path);
        assert_eq!((found.name(), detail), kind, "{path}");
    }
}
