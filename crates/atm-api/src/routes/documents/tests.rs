use atm_lib::workspaces::Member;
use atm_lib::{FakeRepository, WorkingCopyFile};
use serde_json::{Value, json};

use atm_lib::runtime::MemoryRuntime;

use super::super::test_support::{Answer, answer, having, plain, project, query};
use super::*;

const PATH: &str = "docs/a b.md";
const QUERY: &str = "path=docs%2Fa+b.md";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

type RepositoryEdit = (&'static str, fn(&mut FakeRepository));

fn repository() -> FakeRepository {
    let mut repo =
        FakeRepository::with_files(&[(PATH, "# A b\n\nText.\n"), ("README.md", "# Read me\n")]);
    repo.file("pixel.png").data = PNG.to_vec();
    repo.file("pixel.png").tracked = true;
    repo.file("pixel.png").modified = 1_777_622_400;
    repo.commit(
        "r1",
        &[
            ("docs/pic.gif", b"GIF89a-rest"),
            ("docs/a.md", b"# At r1\n"),
            ("notes.txt", b"plain"),
        ],
    );
    repo
}

fn commit(repo: &FakeRepository, name: &str) -> String {
    repo.names[name].to_string()
}

fn moved_head() -> atm_common::ObjectId {
    atm_common::ObjectId::parse(&"c".repeat(40)).unwrap()
}

fn member(repo: &FakeRepository) -> Member {
    MemoryRuntime::of(project(&json!([])))
        .with_vcs("p1", repo.handle())
        .member("p1")
}

fn without_git() -> Member {
    MemoryRuntime::of(project(&json!([]))).member("p1")
}

fn document(project: &Member, text: &str, request: &HeaderMap) -> Answer {
    answer(get_document(project, &query(text), request))
}

fn file(project: &Member, text: &str, request: &HeaderMap) -> Answer {
    answer(get_file(project, &query(text), request))
}

fn json_of(value: &impl serde::Serialize) -> Value {
    serde_json::to_value(value).expect("JSON")
}

#[test]
fn a_document_is_atm_libs_json_tagged_with_its_version_and_the_commit() {
    let repo = repository();
    let project = member(&repo);
    let answer = document(&project, QUERY, &plain());
    assert_eq!(answer.status, StatusCode::OK);
    let path = DocumentPath::parse(PATH).unwrap();
    assert_eq!(answer.json(), json_of(&project.document(&path).unwrap()));
    assert_eq!(answer.json()["path"], PATH);
    assert_eq!(answer.json()["commit"], json!(repo.head));
    assert_eq!(answer.header("content-type"), "application/json");
    assert_eq!(
        answer.tag(),
        etag(&json!([
            "document",
            project.document_version(&path).unwrap(),
            repo.head
        ]))
    );
}

#[test]
fn a_document_is_a_304_until_the_file_or_the_commit_changes() {
    let repo = repository();
    let tag = document(&member(&repo), QUERY, &plain()).tag();
    let again = document(&member(&repo), QUERY, &having(&tag));
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(again.body, b"");
    assert_eq!(again.tag(), tag);
    let edits: [RepositoryEdit; 4] = [
        ("its size", |r| r.file(PATH).data.push(b'!')),
        ("its time", |r| r.file(PATH).modified += 1),
        ("the commit", |r| r.head = Some(moved_head())),
        ("no commit", |r| r.head = None),
    ];
    for (what, edit) in edits {
        let mut repo = repository();
        edit(&mut repo);
        let answer = document(&member(&repo), QUERY, &having(&tag));
        assert_eq!(answer.status, StatusCode::OK, "{what}");
        assert_ne!(answer.tag(), tag, "{what}");
    }
}

#[test]
fn an_image_is_its_bytes_sandboxed_tagged_with_its_version_alone() {
    let repo = repository();
    let project = member(&repo);
    let answer = file(&project, "path=pixel.png", &plain());
    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.body, PNG);
    assert_eq!(answer.header("content-type"), "image/png");
    assert!(
        answer
            .header("content-security-policy")
            .ends_with("sandbox")
    );
    assert_eq!(answer.header("x-content-type-options"), "nosniff");
    assert_eq!(answer.header("cache-control"), "no-cache");
    let modified = u128::from(1_777_622_400_u64) * 1_000_000_000;
    let tag = format!("\"{:x}-{modified:x}\"", PNG.len());
    assert_eq!(answer.tag(), tag);
    let again = file(&project, "path=pixel.png", &having(&tag));
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert!(again.header("content-security-policy").ends_with("sandbox"));
    let mut moved = repository();
    moved.head = Some(moved_head());
    assert_eq!(
        file(&member(&moved), "path=pixel.png", &having(&tag)).status,
        StatusCode::NOT_MODIFIED
    );
    moved.file("pixel.png").modified += 1;
    assert_eq!(
        file(&member(&moved), "path=pixel.png", &having(&tag)).status,
        StatusCode::OK
    );
}

#[test]
fn a_path_atm_docs_refuses_is_its_status_untagged() {
    let mut repo = repository();
    repo.file("secret.md").ignored = true;
    repo.file("secret.md").data = b"# Secret".to_vec();
    repo.file("big.md").data = vec![b'a'; 1_000_001];
    repo.working.insert(
        "link.md".into(),
        WorkingCopyFile {
            data: b"# Linked".to_vec(),
            not_regular: true,
            ..WorkingCopyFile::default()
        },
    );
    let project = member(&repo);
    for (path, status) in [
        ("..%2Foutside.md", StatusCode::BAD_REQUEST),
        ("%2Fetc%2Fpasswd", StatusCode::BAD_REQUEST),
        ("gone.md", StatusCode::NOT_FOUND),
        ("link.md", StatusCode::NOT_FOUND),
        ("secret.md", StatusCode::FORBIDDEN),
        ("big.md", StatusCode::PAYLOAD_TOO_LARGE),
    ] {
        let text = format!("path={path}");
        for answer in [
            document(&project, &text, &plain()),
            file(&project, &text, &plain()),
        ] {
            assert_eq!(answer.status, status, "{path}");
            assert_ne!(answer.error(), "", "{path}");
            assert_eq!(answer.tag(), "", "{path}");
        }
    }
    for answer in [
        document(&without_git(), QUERY, &plain()),
        file(&without_git(), "path=pixel.png", &plain()),
    ] {
        assert_eq!(answer.status, StatusCode::NOT_FOUND);
        assert_eq!(answer.tag(), "");
    }
}

#[test]
fn a_file_that_isnt_an_image_its_name_says_is_refused() {
    let mut repo = repository();
    repo.file("fake.png").data = b"not a png".to_vec();
    let project = member(&repo);
    for path in ["docs%2Fa+b.md", "fake.png"] {
        let answer = file(&project, &format!("path={path}"), &plain());
        assert_eq!(answer.status, StatusCode::FORBIDDEN, "{path}");
        assert_eq!(answer.tag(), "", "{path}");
    }
}

#[test]
fn an_image_at_a_full_object_id_is_its_bytes_kept() {
    let repo = repository();
    let project = member(&repo);
    let at = commit(&repo, "r1");
    let text = format!("path=docs%2Fpic.gif&at={at}");
    let first = file(&project, &text, &plain());
    assert_eq!(first.status, StatusCode::OK);
    assert_eq!(first.body, b"GIF89a-rest");
    assert_eq!(first.header("content-type"), "image/gif");
    assert!(first.header("content-security-policy").ends_with("sandbox"));
    assert_eq!(first.header("x-content-type-options"), "nosniff");
    assert_eq!(first.header("cache-control"), KEPT.1);
    assert_eq!(
        first.tag(),
        etag(&json!(["image-at", VERSION, at, "docs/pic.gif"]))
    );
    let again = file(
        &member(&FakeRepository::default()),
        &text,
        &having(&first.tag()),
    );
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert!(again.header("content-security-policy").ends_with("sandbox"));
    assert_eq!(again.header("cache-control"), KEPT.1);
}

#[test]
fn a_refusal_at_a_full_object_id_is_its_status_and_not_kept() {
    let repo = repository();
    let project = member(&repo);
    let at = commit(&repo, "r1");
    let unknown = "d".repeat(40);
    for (route, path, revision, status) in [
        (
            "documents",
            "docs%2Fa.md",
            unknown.as_str(),
            StatusCode::NOT_FOUND,
        ),
        ("documents", "gone.md", at.as_str(), StatusCode::NOT_FOUND),
        (
            "documents",
            "..%2Fx.md",
            at.as_str(),
            StatusCode::BAD_REQUEST,
        ),
        (
            "files",
            "docs%2Fpic.gif",
            unknown.as_str(),
            StatusCode::NOT_FOUND,
        ),
        ("files", "notes.txt", at.as_str(), StatusCode::FORBIDDEN),
    ] {
        let text = format!("path={path}&at={revision}");
        let answer = if route == "files" {
            file(&project, &text, &plain())
        } else {
            document(&project, &text, &plain())
        };
        assert_eq!(answer.status, status, "{route} {path}");
        assert_ne!(answer.error(), "", "{route} {path}");
        assert_eq!(answer.header("cache-control"), "no-store", "{route} {path}");
        assert_eq!(answer.tag(), "", "{route} {path}");
    }
}

#[test]
fn a_revision_but_a_full_object_id_is_refused_and_never_kept() {
    let repo = repository();
    let project = member(&repo);
    let at = commit(&repo, "r1");
    let upper = at.to_uppercase();
    let long = format!("{at}0");
    let not_hex = format!("{}g", &at[..39]);
    for revision in [
        &at[..39],
        &at[..4],
        upper.as_str(),
        long.as_str(),
        not_hex.as_str(),
        "HEAD",
        "r1",
        "--output%3Dx",
        "%3A%2Ffix",
    ] {
        let text = format!("path=docs%2Fa.md&at={revision}");
        for answer in [
            document(&project, &text, &having("\"any\"")),
            file(&project, &text, &having("\"any\"")),
        ] {
            assert_eq!(answer.status, StatusCode::BAD_REQUEST, "{revision}");
            assert_eq!(answer.header("cache-control"), "no-store", "{revision}");
            assert_eq!(answer.tag(), "", "{revision}");
        }
    }
    let blank = document(&project, &format!("{QUERY}&at="), &plain());
    assert_eq!(blank.status, StatusCode::OK);
    assert_eq!(blank.json()["path"], PATH);
}

#[test]
fn a_document_at_a_full_object_id_is_kept_and_a_304_once_seen() {
    let mut repo = repository();
    let sha256 = "ab".repeat(32);
    repo.trees.insert(
        atm_common::ObjectId::parse(&sha256).unwrap(),
        [("docs/a.md".to_owned(), b"# In a tree\n".to_vec())].into(),
    );
    let sha1 = commit(&repo, "r1");
    let project = member(&repo);
    for (revision, commit) in [(sha1.as_str(), json!(sha1)), (sha256.as_str(), Value::Null)] {
        let text = format!("path=docs%2Fa.md&at={revision}");
        let first = document(&project, &text, &plain());
        assert_eq!(first.status, StatusCode::OK, "{revision}");
        let at = ObjectId::parse(revision).unwrap();
        assert_eq!(
            first.json(),
            json_of(
                &project
                    .document_at(&DocumentPath::parse("docs/a.md").unwrap(), &at)
                    .unwrap()
            )
        );
        assert_eq!(first.json()["revision"], revision);
        assert_eq!(first.json()["commit"], commit);
        assert_eq!(first.header("cache-control"), KEPT.1);
        let tag = first.tag();
        assert_eq!(
            tag,
            etag(&json!(["document-at", VERSION, revision, "docs/a.md"]))
        );
        assert_ne!(
            tag,
            etag(&json!(["document-at", "0.0.0", revision, "docs/a.md"]))
        );
        let again = document(&member(&FakeRepository::default()), &text, &having(&tag));
        assert_eq!(again.status, StatusCode::NOT_MODIFIED);
        assert_eq!(again.header("cache-control"), KEPT.1);
        for other in [
            format!("path=notes.txt&at={sha1}"),
            format!(
                "path=docs%2Fa.md&at={}",
                if revision == sha1 { &sha256 } else { &sha1 }
            ),
        ] {
            let answer = document(&project, &other, &having(&tag));
            assert_eq!(answer.status, StatusCode::OK, "{other}");
            assert_ne!(answer.tag(), tag, "{other}");
        }
    }
}

#[test]
fn no_path_is_the_listing_of_the_query_tagged_by_its_stamp() {
    let project = member(&repository());
    let stamp = project.documents_stamp().unwrap().expect("a stamp");
    for (text, q) in [
        ("", ""),
        ("path=", ""),
        ("other=x", ""),
        ("q=read+me", "read me"),
        ("path=&q=%2Fdocs", "/docs"),
    ] {
        let answer = document(&project, text, &plain());
        assert_eq!(answer.status, StatusCode::OK, "{text}");
        assert_eq!(
            answer.json(),
            json_of(&project.documents(q).unwrap()),
            "{text}"
        );
        assert_eq!(answer.header("content-type"), "application/json");
        assert_eq!(
            answer.tag(),
            etag(&json!(["documents", stamp, q])),
            "{text}"
        );
    }
    let all = document(&project, "", &plain()).json();
    let paths: Vec<&str> = all["documents"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|d| d["path"].as_str())
        .collect();
    assert_eq!(paths, ["README.md", PATH]);
    assert_eq!(
        document(&project, "q=read+me", &plain()).json()["documents"][0]["path"],
        "README.md"
    );
}

#[test]
fn the_listing_is_a_304_until_its_documents_or_query_change() {
    let repo = repository();
    let tag = document(&member(&repo), "q=a", &plain()).tag();
    let again = document(&member(&repo), "q=a", &having(&tag));
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(again.body, b"");
    assert_eq!(again.tag(), tag);
    assert_eq!(
        document(&member(&repo), "q=b", &having(&tag)).status,
        StatusCode::OK
    );
    let edits: [RepositoryEdit; 3] = [
        ("a document added", |r| {
            r.file("new.md").data = b"# New".to_vec();
        }),
        ("a document changed", |r| r.file("README.md").modified += 1),
        ("the commit", |r| r.head = Some(moved_head())),
    ];
    for (what, edit) in edits {
        let mut repo = repository();
        edit(&mut repo);
        assert_eq!(
            document(&member(&repo), "q=a", &having(&tag)).status,
            StatusCode::OK,
            "{what}"
        );
    }
}

#[test]
fn a_listing_without_git_is_never_tagged() {
    let mut not_a_repository = repository();
    not_a_repository.not_a_repository = true;
    for project in [without_git(), member(&not_a_repository)] {
        let answer = document(&project, "", &having("\"any\""));
        assert_eq!(answer.status, StatusCode::OK);
        assert_eq!(answer.json()["git"], false);
        assert_eq!(answer.json()["documents"], json!([]));
        assert_eq!(answer.tag(), "");
    }
}

#[test]
fn a_document_that_cant_be_read_is_its_error_untagged() {
    let mut repo = repository();
    repo.unreadable.push(PATH.into());
    let answer = document(&member(&repo), QUERY, &plain());
    assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(answer.error(), format!("{PATH} can't be read"));
    assert_eq!(answer.tag(), "");
}

#[test]
fn a_listing_atm_docs_refuses_is_its_status() {
    let text = format!("q={}", "a".repeat(201));
    let answer = document(&member(&repository()), &text, &plain());
    assert_eq!(answer.status, StatusCode::BAD_REQUEST);
    assert_eq!(answer.error(), "a search of at most 200 characters");
    assert_eq!(answer.tag(), "");
}
