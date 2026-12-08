//! The listing's unit tests (ATM-764, docs/documents-design.md §2): a document's title, on its text. The listing
//! through git is `integration_tests`.

use super::*;

#[test]
fn a_title_is_the_first_level_one_heading_atx_or_setext_else_the_files_name() {
    let cases: &[(&str, &str)] = &[
        ("# The design\n\ntext", "The design"),
        ("  #   Spaced out  \n", "Spaced out"),
        ("# Closed #\n", "Closed"),
        ("# Ends in C#\n", "Ends in C#"),
        ("Intro line\n\nThe title\n=====\n", "The title"),
        ("The title\n===  \n", "The title"),
        // Only level one: a level-two heading, a Setext `---` and a `#hashtag` aren't titles
        ("## Not it\n\nSub\n---\n#tag\n", "notes"),
        // Front matter first, then the heading
        ("---\ntitle: x\n# not a heading\n---\n# After\n", "After"),
        // A heading in fenced code isn't the document's
        ("```sh\n# a comment\n```\n# Real\n", "Real"),
        ("~~~\n# a comment\n~~~\n\n# Real\n", "Real"),
        // Indented four spaces: code, not a heading
        ("    # code\n", "notes"),
        ("#\n# \n", "notes"),
        ("", "notes"),
    ];
    for (text, title) in cases {
        assert_eq!(
            document_title(text.as_bytes(), "docs/notes.md"),
            *title,
            "{text:?}"
        );
    }
    assert_eq!(document_title(b"", "README.markdown"), "README");
    assert_eq!(document_title(b"", "a.b.MD"), "a.b");
    // Capped
    let long = format!("# {}\n", "x".repeat(300));
    let title = document_title(long.as_bytes(), "a.md");
    assert_eq!(title.chars().count(), 200);
    assert!(title.ends_with('…'));
}
