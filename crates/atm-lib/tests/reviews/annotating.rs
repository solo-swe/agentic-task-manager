use crate::fixtures::{dir, git, project, reopen, review_page};
use atm_lib::reviews::{CodeReview, ReviewRef, Status};

fn from(title: &str, base: &atm_common::ObjectId) -> CodeReview {
    let data = atm_lib::reviews::review_data(title, "", Status::Waiting, None, Vec::new());
    let tasks = vec![atm_common::TaskHandle::parse("T-1").unwrap()];
    atm_lib::reviews::new_code_review(data, tasks, atm_lib::reviews::baseline_at(Some(base)))
}

#[test]
fn a_stored_rounds_file_is_annotated_at_the_commit_its_view_gives_not_the_tree_it_is_read_from() {
    let dir = dir();
    let root = dir.0.join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&["init", "-q"], &root);
    let project = project(&root, "claude:1");
    std::fs::write(root.join("a.rs"), "one\ntwo\n").unwrap();
    git(&["add", "-A"], &root);
    git(&["commit", "-q", "-m", "base"], &root);
    std::fs::write(root.join("a.rs"), "one\nTWO\n").unwrap();
    git(&["add", "-A"], &root);
    git(&["commit", "-q", "-m", "two in capitals"], &root);
    let vcs = project.vcs().unwrap();
    let first =
        atm_lib::reviews::rounds::from_range(&vcs, "HEAD~1", "HEAD", &"claude:1".into()).unwrap();
    let mut agent = reopen(&root, "claude:1");
    let header =
        atm_lib::reviews::create(&mut agent, from("Capitals", &first.base), &first.round).unwrap();
    let page = review_page(&agent, &ReviewRef(header.reference.0.clone()), None, None).unwrap();
    let file = &page["view"]["files"][0];
    let at = file["annotated_at"].as_str().unwrap();
    let commit = first.round.version.commit().unwrap().to_string();
    assert_eq!(at, commit, "the round's commit");
    assert_ne!(file["after"], file["annotated_at"], "its side is read from a tree");

    let answer =
        serde_json::to_value(atm_lib::reviews::annotations(&agent, "a.rs", Some(at), Some("2")).unwrap())
            .unwrap();
    assert_eq!(answer["lines"][0]["line"], 2);
    assert_eq!(answer["lines"][0]["reviews"][0]["review"], header.reference.0);

    let tree = file["after"].as_str().unwrap();
    assert!(
        atm_lib::reviews::annotations(&agent, "a.rs", Some(tree), Some("2")).is_err(),
        "a tree has no history to annotate"
    );
}
