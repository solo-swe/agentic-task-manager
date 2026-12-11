//! The listing's unit tests (ATM-764, docs/documents-design.md §2): a document's title, on its text, and the listing's
//! rules on a fake repository. The listing through git is `integration_tests`.

use serde_json::Value;

use super::*;
use crate::served::list_documents;
use atm_vcs::fake::FakeRepository;

/// The paths a listing gives, in its order
fn listed(listing: &Value) -> Vec<&str> {
    listing["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["path"].as_str().unwrap())
        .collect()
}

#[test]
fn the_documents_are_the_markdown_files_git_has_by_path_without_what_the_viewer_refuses() {
    let mut vcs = FakeRepository::with_files(&[
        ("b.md", "# Bee\n"),
        ("a.markdown", "no heading"),
        ("code.rs", "fn x() {}"),
        ("ignored.md", "x"),
        (".agentic-task-manager/notes.md", "x"),
        (".env.md", "x"),
        ("link.md", "x"),
        ("new.md", "# New"),
    ]);
    vcs.file("ignored.md").ignored = true;
    vcs.file("link.md").not_regular = true;
    vcs.file("new.md").tracked = false;
    let listing = list_documents(Some(&vcs.handle()), "").unwrap();
    // `.env.md` is an environment file's name (`.env.*`): refused, as the viewer refuses it
    assert_eq!(listed(&listing), ["a.markdown", "b.md", "new.md"]);
    let docs = listing["documents"].as_array().unwrap();
    assert_eq!(docs[0]["title"], json!("a"));
    assert_eq!(docs[1]["title"], json!("Bee"));
    assert_eq!(docs[1]["bytes"], json!(6));
    assert_eq!(docs[1]["modified_at"], json!("2026-05-01T08:00:00Z"));
    assert_eq!(
        (docs[1]["tracked"].clone(), docs[2]["tracked"].clone()),
        (json!(true), json!(false))
    );
    assert_eq!(
        (listing["git"].clone(), listing["more"].clone()),
        (json!(true), json!(0))
    );
}

#[test]
fn a_submodules_documents_are_its_own_repositorys_and_one_not_checked_out_is_listed_alone() {
    let inner = FakeRepository::with_files(&[("deep.md", "# Deep")]);
    let mut lib = FakeRepository::with_files(&[("lib.md", "# Lib")]);
    lib.submodules.push(("inner".into(), Some(inner)));
    // A checkout git can't list (its repository broken): listed, with no documents
    let mut broken = FakeRepository::with_files(&[("lost.md", "# Lost")]);
    broken.not_a_repository = true;
    let mut vcs = FakeRepository::with_files(&[("top.md", "# Top")]);
    vcs.submodules.push(("lib".into(), Some(lib)));
    vcs.submodules.push(("vendor".into(), None));
    vcs.submodules.push(("broken".into(), Some(broken)));
    let listing = list_documents(Some(&vcs.handle()), "").unwrap();
    assert_eq!(
        listed(&listing),
        ["lib/inner/deep.md", "lib/lib.md", "top.md"]
    );
    assert_eq!(
        listing["submodules"],
        json!([
            {"path": "broken", "checked_out": true},
            {"path": "lib", "checked_out": true},
            {"path": "lib/inner", "checked_out": true},
            {"path": "vendor", "checked_out": false}
        ])
    );
}

#[test]
fn submodules_are_followed_eight_deep_and_past_that_listed_without_their_documents() {
    let mut deepest = FakeRepository::with_files(&[("x.md", "x")]);
    for _ in 0..=SUBMODULE_DEPTH {
        let mut outer = FakeRepository::with_files(&[("x.md", "x")]);
        outer.submodules.push(("s".into(), Some(deepest)));
        deepest = outer;
    }
    let listing = list_documents(Some(&deepest.handle()), "").unwrap();
    let paths = listed(&listing);
    // The top and eight levels below it have their documents read; the ninth level's submodule is only listed
    assert_eq!(paths.len(), SUBMODULE_DEPTH + 1);
    assert_eq!(
        listing["submodules"].as_array().unwrap().len(),
        SUBMODULE_DEPTH + 1
    );
}

#[test]
fn at_most_500_by_path_and_how_many_more_the_query_matching_before_the_cut() {
    let names: Vec<String> = (0..=LIST_MAX).map(|n| format!("d{n:04}.md")).collect();
    let files: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "text")).collect();
    let mut vcs = FakeRepository::with_files(&files);
    vcs.file("z-last.md").data = b"# The Wanted one".to_vec();
    let all = list_documents(Some(&vcs.handle()), "").unwrap();
    assert_eq!(listed(&all).len(), LIST_MAX);
    assert_eq!(all["more"], json!(2));
    assert_eq!(listed(&all)[0], "d0000.md");
    // Every word, in the title or the path, any case: found though past the cut
    let found = list_documents(Some(&vcs.handle()), "  wanted LAST ").unwrap();
    assert_eq!(
        (listed(&found), found["more"].clone()),
        (vec!["z-last.md"], json!(0))
    );
    assert_eq!(
        listed(&list_documents(Some(&vcs.handle()), "wanted nothing").unwrap()),
        Vec::<&str>::new()
    );
}

#[test]
fn a_query_of_200_characters_is_taken_and_a_longer_one_refused() {
    let vcs = FakeRepository::with_files(&[("a.md", "a")]);
    assert!(list_documents(Some(&vcs.handle()), &"a".repeat(QUERY_MAX)).is_ok());
    let refused = list_documents(Some(&vcs.handle()), &"é".repeat(QUERY_MAX + 1)).unwrap_err();
    assert_eq!(refused.to_string(), "a search of at most 200 characters");
}

#[test]
fn without_git_there_are_no_documents_and_no_stamp() {
    let none = json!({"git": false, "documents": [], "submodules": [], "more": 0});
    let mut outside = FakeRepository::with_files(&[("a.md", "a")]);
    outside.not_a_repository = true;
    assert_eq!(list_documents(Some(&outside.handle()), "").unwrap(), none);
    assert_eq!(list_documents(None::<&atm_vcs::Vcs>, "").unwrap(), none);
    assert_eq!(documents_stamp(Some(&outside.handle())), None);
}

#[test]
fn the_stamp_is_each_heads_and_each_documents_path_size_time_and_tracking() {
    let mut vcs = FakeRepository::with_files(&[("a.md", "abc"), ("code.rs", "x")]);
    vcs.submodules.push(("vendor".into(), None));
    let stamp = documents_stamp(Some(&vcs.handle())).unwrap();
    assert_eq!(
        stamp,
        format!(
            "{}\na.md\t3\t1777622400000000000\ttrue\n{}",
            atm_vcs::fake::id("HEAD"),
            json!({"path": "vendor", "checked_out": false})
        )
    );
    // A change to a file that isn't a document leaves it
    vcs.file("code.rs").data = b"changed".to_vec();
    assert_eq!(documents_stamp(Some(&vcs.handle())).unwrap(), stamp);
    vcs.file("a.md").tracked = false;
    assert_ne!(documents_stamp(Some(&vcs.handle())).unwrap(), stamp);
}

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
