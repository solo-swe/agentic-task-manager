//! A document and a list of them are served with the fields the viewer and the Documents page read, in their names.

use serde_json::json;

use super::{
    Document, DocumentKind, DocumentList, DocumentSubmodule, DocumentSummary, ListedSubmodule,
};
use crate::{DocumentPath, Instant, ObjectId, ProjectPath};

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

/// The full ID made of `digit` repeated.
fn object(digit: char) -> ObjectId {
    ObjectId::parse(&digit.to_string().repeat(40)).unwrap()
}

fn sha(digit: char) -> String {
    digit.to_string().repeat(40)
}

/// An answer as the JSON it is sent as
fn sent(answer: &impl serde::Serialize) -> serde_json::Value {
    serde_json::to_value(answer).unwrap()
}

fn working_copy_file() -> Document {
    Document {
        path: DocumentPath::parse("docs/a.md").unwrap(),
        kind: DocumentKind::Markdown,
        language: None,
        text: Some("# A\n".into()),
        document: "# A\n".into(),
        line_offset: 0,
        lines: 1,
        bytes: 4,
        modified_at: Some(at("2026-12-09T10:00:00Z")),
        tracked: Some(true),
        commit: Some(object('a')),
        revision: None,
        submodule: None,
    }
}

#[test]
fn each_kind_is_served_by_its_name() {
    for kind in [
        DocumentKind::Markdown,
        DocumentKind::Code,
        DocumentKind::Text,
        DocumentKind::Image,
        DocumentKind::Binary,
    ] {
        assert_eq!(serde_json::to_value(kind).unwrap(), json!(kind.name()));
    }
    assert_eq!(
        [DocumentKind::Markdown, DocumentKind::Binary].map(DocumentKind::name),
        ["markdown", "binary"]
    );
}

#[test]
fn a_working_copys_file_is_served_without_a_revision() {
    assert_eq!(
        sent(&working_copy_file()),
        json!({
            "path": "docs/a.md", "kind": "markdown", "language": null, "text": "# A\n", "document": "# A\n",
            "line_offset": 0, "lines": 1, "bytes": 4, "modified_at": "2026-12-09T10:00:00Z", "tracked": true,
            "commit": sha('a'), "submodule": null
        })
    );
}

#[test]
fn a_file_read_from_a_commit_says_which_and_has_no_time_of_its_own() {
    let at = Document {
        kind: DocumentKind::Code,
        language: Some("rust"),
        line_offset: 1,
        modified_at: None,
        revision: Some(object('d')),
        submodule: Some(DocumentSubmodule {
            path: ProjectPath::parse("vendor/x").unwrap(),
            commit: Some(object('1')),
            repository: None,
        }),
        ..working_copy_file()
    };
    let served = sent(&at);
    assert_eq!(
        (
            &served["revision"],
            &served["modified_at"],
            &served["language"]
        ),
        (&json!(sha('d')), &json!(null), &json!("rust"))
    );
    assert_eq!(
        served["submodule"],
        json!({"path": "vendor/x", "commit": sha('1'), "repository": null})
    );
    let names: Vec<&String> = served.as_object().unwrap().keys().collect();
    assert_eq!(
        names[names.len() - 3..],
        ["commit", "revision", "submodule"]
    );
}

#[test]
fn a_list_is_served_with_its_documents_and_how_many_more_there_are() {
    let list = DocumentList {
        git: true,
        more: 2,
        documents: vec![DocumentSummary {
            path: DocumentPath::parse("docs/a.md").unwrap(),
            title: "A".into(),
            bytes: 4,
            modified_at: at("2026-12-09T10:00:00Z"),
            tracked: false,
        }],
        submodules: vec![ListedSubmodule {
            path: ProjectPath::parse("vendor/x").unwrap(),
            checked_out: true,
        }],
    };
    assert_eq!(
        sent(&list),
        json!({
            "git": true, "more": 2,
            "documents": [{
                "path": "docs/a.md", "title": "A", "bytes": 4, "modified_at": "2026-12-09T10:00:00Z",
                "tracked": false
            }],
            "submodules": [{"path": "vendor/x", "checked_out": true}]
        })
    );
    assert_eq!(
        sent(&DocumentList::without_git()),
        json!({"git": false, "more": 0, "documents": [], "submodules": []})
    );
}
