use super::*;

#[test]
fn an_author_is_read_from_what_git_wrote() {
    let author =
        CommitAuthor::read("Ann Smith\x00ann@example.com\x002026-12-01T11:00:00+01:00\n").unwrap();
    assert_eq!(author.person.name(), "Ann Smith");
    assert_eq!(author.person.email(), Some("ann@example.com"));
    assert_eq!(author.at, Instant::parse("2026-12-01T10:00:00Z").unwrap());
    let no_email = CommitAuthor::read("Ann\x00\x002026-12-01T10:00:00Z").unwrap();
    assert_eq!(no_email.person.email(), None);
}

#[test]
fn what_isnt_an_author_is_none() {
    for text in [
        "",
        "Ann",
        "Ann\x00ann@example.com",
        " \x00ann@example.com\x002026-12-01T10:00:00Z",
        "Ann\x00ann@example.com\x00yesterday",
    ] {
        assert_eq!(CommitAuthor::read(text), None, "{text:?}");
    }
}
