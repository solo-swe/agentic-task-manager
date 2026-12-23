//! A review's page, on the in-memory stores and a mock repository: one view of a round (its files and sides), the
//! chains placed in it and what the reader may change, a live review's working copy as the round after the stored
//! ones, and the stamp a live page is cached by.

use std::sync::{Arc, Mutex};

use atm_common::ObjectId;
use atm_vcs::{ChangedFile, Diff, MockVersionControl, Vcs};
use serde_json::{Value, json};

use super::super::live_page_stamp;
use crate::project::Project;

/// The page of one view of `reference`, as it is served
fn review_page(
    project: &Project,
    reference: &ReviewRef,
    round: Option<u32>,
    against: Option<u32>,
) -> atm_common::Result<Value> {
    super::super::review_page(project, reference, round, against).map(|page| json!(page))
}
use crate::review_requests::{NewComment, NewReply, add_comment, reply_to_comment};
use crate::reviews::CommentId;
use crate::reviews::test_support::{
    AGENT, HAKAN, NOW, as_actor, at_commit, in_progress, new_live, new_review, project, project_on,
    project_on_in, review, round, tasks,
};
use crate::reviews::{ReviewRef, Side, Status, create};
use crate::runtime::MemoryRuntime;

const BASE: &str = "1111111111111111111111111111111111111111";
const TREE: &str = "4444444444444444444444444444444444444444";
const PATCH: &str = "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1 +1 @@\n-a\n+b\n";

/// A repository whose every tree is [`TREE`], whose diffs change `a.rs`, and whose working copy's diff is `working`
fn repository(working: &Arc<Mutex<String>>) -> Vcs {
    let a_rs = ChangedFile {
        path: "a.rs".into(),
        status: 'M',
        from: None,
        binary: false,
    };
    repository_changing(working, PATCH, vec![a_rs], None)
}

/// A repository whose every tree is [`TREE`], whose diffs are `patch` listing `files`, its submodule `lib` (when
/// given), and whose working copy's diff is `working`
fn repository_changing(
    working: &Arc<Mutex<String>>,
    patch: &str,
    files: Vec<ChangedFile>,
    lib: Option<Vcs>,
) -> Vcs {
    let mut git = MockVersionControl::new();
    git.expect_in_repository().return_const(true);
    git.expect_shown_folder().return_const(None);
    // No folder of its own to cache in: a commit round's files are derived each time
    git.expect_data_folder().return_const(None);
    git.expect_file_changes()
        .returning(|_, _, _| Ok(Vec::new()));
    git.expect_submodules_at().returning(|_| Ok(Vec::new()));
    // A commit round's commit is kept from the first round on
    git.expect_keep()
        .returning(|_, commit| ObjectId::parse(commit.as_str()));
    git.expect_submodule_at()
        .returning(move |path| lib.clone().filter(|_| path == "lib"));
    git.expect_resolve()
        .returning(|rev| ObjectId::parse(rev.as_str()).ok());
    git.expect_tree_of().returning(|_| ObjectId::parse(TREE));
    git.expect_tree_after()
        .returning(|_, _, _| ObjectId::parse(TREE));
    let patch = patch.to_owned();
    git.expect_diff_between().returning(move |_, _, _, _| {
        Ok(Diff {
            patch: patch.clone(),
            files: files.clone(),
        })
    });
    let working = Arc::clone(working);
    git.expect_diff_working().returning(move |_, _| {
        Ok(Diff {
            patch: working.lock().unwrap().clone(),
            files: Vec::new(),
        })
    });
    git.expect_working_state()
        .returning(|| Some("clean".into()));
    // a.rs after the patch, its one line made by the commit asked about (ATM-1130: a comment's blame origin)
    git.expect_file_in()
        .returning(|_, _| Some("b\n".to_owned()));
    git.expect_line_origins().returning(|rev, path| {
        Ok(vec![atm_vcs::LineOrigin {
            commit: ObjectId::parse(rev.as_str())?,
            path: path.clone(),
            line: atm_vcs::LineNumber(1),
        }])
    });
    // Every commit after the one before it, a.rs's one line kept where it is
    git.expect_is_ancestor().returning(|_, _| Ok(true));
    git.expect_blame_reverse().returning(|from, _, path| {
        Ok(vec![atm_vcs::ReverseBlameLine {
            line: atm_vcs::LineNumber(1),
            last: atm_vcs::LineOrigin {
                commit: ObjectId::parse(from.as_str())?,
                path: path.clone(),
                line: atm_vcs::LineNumber(1),
            },
            deleted_by: None,
        }])
    });
    Vcs::new(Arc::new(git))
}

fn cr1() -> ReviewRef {
    ReviewRef("CR-1".into())
}

/// CR-1, the agent's range review of T-1, open; Hakan reading it
fn opened() -> Project {
    let working = Arc::new(Mutex::new(String::new()));
    opened_in(project_on(
        &tasks(&[in_progress("T-1")]),
        AGENT,
        repository(&working),
    ))
}

/// [`opened`], in the agent's project `p`
fn opened_in(mut p: Project) -> Project {
    // A range's round: the commit it ends at, from its base
    let commit = |c: &str| at_commit(&atm_common::ObjectId::parse(c).unwrap());
    let opening = new_review(&["T-1"], Status::Waiting, Some(AGENT));
    let range = crate::reviews::new_code_review(opening.data, opening.covers, commit(BASE));
    let first = crate::reviews::Increment {
        version: commit(&"2".repeat(40)),
        ..round(AGENT)
    };
    create(&mut p, range, &first).unwrap();
    as_actor(p, HAKAN)
}

#[test]
fn a_page_shows_a_rounds_files_with_their_two_sides() {
    let page = review_page(&opened(), &cr1(), None, None).unwrap();
    // Served in this order, the view's files in theirs
    let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(
        keys(&page),
        [
            "review",
            "summary",
            "branch",
            "rounds",
            "chains",
            "drafts",
            "view",
            "needs_you",
            "you",
            "listener",
            "delivery",
            "can"
        ]
    );
    // Its author never ran atm here: whether it listens isn't known here (ATM-1157)
    assert_eq!(page["listener"]["kind"], json!("elsewhere"));
    // Not a shared branch: a decision is where everyone reads it (ATM-1159)
    assert_eq!(page["delivery"], json!("here"));
    // On a shared branch, it goes out with the reader's next pull and push
    let mut shared = opened();
    let change = crate::settings::WorkflowChange {
        shared: Some(true),
        ..Default::default()
    };
    crate::settings::set_workflow(&mut shared, Some("direct"), &change).unwrap();
    let page_shared = review_page(&shared, &cr1(), None, None).unwrap();
    assert_eq!(page_shared["delivery"], json!("next_push"));
    let outside = project(&tasks(&[in_progress("T-1")]), HAKAN);
    assert_eq!(
        super::super::DecisionDelivery::of(&outside),
        super::super::DecisionDelivery::Here,
        "outside git"
    );
    assert_eq!(keys(&page["view"]), ["round", "against", "files", "now"]);
    assert_eq!(
        keys(&page["view"]["files"][0]),
        [
            "path",
            "old_path",
            "status",
            "binary",
            "submodule",
            "patch",
            "before",
            "after"
        ]
    );
    assert_eq!(page["review"]["reference"], "CR-1");
    assert_eq!(page["you"], HAKAN);
    assert_eq!(page["rounds"].as_array().unwrap().len(), 1);
    assert_eq!(page["branch"], Value::Null, "no folder: no branch found");
    assert_eq!(
        page["view"],
        json!({
            "round": 1, "against": null, "now": false,
            "files": [{
                "path": "a.rs", "old_path": "a.rs", "status": "modified", "binary": false, "submodule": null,
                "patch": PATCH, "before": BASE, "after": TREE
            }]
        })
    );
    // What the reader may do: decide it, and skip its task in review (ATM-1111); not add a round, the author's; not
    // reopen it, as it hasn't ended
    assert_eq!(page["can"]["approve"], json!({"ok": true}));
    assert_eq!(page["can"]["skip"], json!({"ok": true}));
    assert_eq!(page["can"]["round"]["ok"], false);
    assert_eq!(page["can"]["reopen"]["ok"], false);
    // Nor change a baseline: a review of commits has none (ATM-1123)
    assert_eq!(page["can"]["baseline"]["ok"], false);
    assert_eq!(page["needs_you"], true);
}

/// ATM-599: a submodule moved is its entry, with its commits and its repository's address, then the files its own
/// repository changed between them; a file the patch has no lines of (a binary one) is listed with its status
#[test]
fn a_moved_submodule_lists_its_own_changes_and_a_binary_file_its_status() {
    let (from, to) = ("5".repeat(40), "6".repeat(40));
    let moved = format!(
        "diff --git a/lib b/lib\nindex 5555555..6666666 160000\n--- a/lib\n+++ b/lib\n@@ -1 +1 @@\n\
         -Subproject commit {from}\n+Subproject commit {to}\n"
    );
    let inner = "diff --git a/x.rs b/x.rs\n--- a/x.rs\n+++ b/x.rs\n@@ -1 +1 @@\n-x\n+y\n";
    let mut lib = MockVersionControl::new();
    lib.expect_remote_url()
        .returning(|| Some("git@github.com:o/lib.git".into()));
    lib.expect_diff_range().returning(move |_, _, _| {
        Ok(Diff {
            patch: inner.into(),
            files: Vec::new(),
        })
    });
    let file = |path: &str, status: char, from: Option<&str>| ChangedFile {
        path: path.into(),
        status,
        from: from.map(String::from),
        binary: path != "lib",
    };
    let files = vec![
        file("lib", 'M', None),
        file("new.png", 'A', None),
        file("gone.png", 'D', None),
        file("moved.png", 'R', Some("was.png")),
        file("changed.png", 'M', None),
    ];
    let working = Arc::new(Mutex::new(String::new()));
    let vcs = repository_changing(&working, &moved, files, Some(Vcs::new(Arc::new(lib))));
    let hakan = opened_in(project_on(&tasks(&[in_progress("T-1")]), AGENT, vcs));
    let page = review_page(&hakan, &cr1(), None, None).unwrap();
    let files = page["view"]["files"].as_array().unwrap();
    let listed: Vec<(&str, &str, &str)> = files
        .iter()
        .map(|f| {
            (
                f["path"].as_str().unwrap(),
                f["old_path"].as_str().unwrap(),
                f["status"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            ("lib", "lib", "modified"),
            ("x.rs", "x.rs", "modified"),
            ("new.png", "new.png", "added"),
            ("gone.png", "gone.png", "deleted"),
            ("moved.png", "was.png", "renamed"),
            ("changed.png", "changed.png", "modified"),
        ]
    );
    assert_eq!(
        files[0]["submodule"],
        json!({"from": from, "to": to, "repository": "https://github.com/o/lib"})
    );
    // The submodule's own file, its sides the submodule's two commits
    assert_eq!(
        (&files[1]["before"], &files[1]["after"]),
        (&json!(from), &json!(to))
    );
    // An added file has no before, a deleted one no after
    assert_eq!(files[2]["before"], Value::Null);
    assert_eq!(files[3]["after"], Value::Null);
    assert_eq!(files[2]["binary"], true);
}

#[test]
fn the_chains_are_placed_in_the_view_and_each_says_whether_the_reader_may_edit_it() {
    let hakan = opened();
    let whole = NewComment {
        path: None,
        lines: None,
        side: Side::New,
        quote: None,
        round: None,
        body: "Overall fine.".into(),
    };
    add_comment(&hakan, &cr1(), whole).unwrap();
    let page = review_page(&hakan, &cr1(), None, None).unwrap();
    let chain = &page["chains"][0];
    assert_eq!(
        (&chain["placed"], &chain["drifted"], &chain["in_view"]),
        (&Value::Null, &Value::Null, &json!(true))
    );
    // The chain's own fields, then where it shows; a comment's, then whether the reader may edit it
    let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(
        keys(chain),
        ["id", "anchor", "comments", "placed", "drifted", "in_view"]
    );
    assert_eq!(
        keys(&chain["comments"][0]),
        [
            "id", "author", "at", "body", "resolved", "replies", "editable"
        ]
    );
    assert_eq!(chain["comments"][0]["editable"], true);
    let agent = as_actor(hakan, AGENT);
    let page = review_page(&agent, &cr1(), None, None).unwrap();
    assert_eq!(
        page["chains"][0]["comments"][0]["editable"], false,
        "another's comment"
    );
}

/// What a change left the page showing (ATM-982) is what reading the page again shows of it: its header, the chain
/// the comment or reply is in (without its place), whether it needs the reader and what they may do
#[test]
fn a_change_is_the_chain_it_was_in_and_the_review_as_the_page_shows_them() {
    let hakan = opened();
    let whole = NewComment {
        path: None,
        lines: None,
        side: Side::New,
        quote: None,
        round: None,
        body: "Overall fine?".into(),
    };
    let top = add_comment(&hakan, &cr1(), whole).unwrap();
    let agent = as_actor(hakan, AGENT);
    let reply = reply_to_comment(
        &agent,
        &cr1(),
        &top,
        &NewReply {
            body: "Yes.".into(),
        },
    )
    .unwrap();
    let page = review_page(&agent, &cr1(), None, None).unwrap();
    for comment in [&top, &reply] {
        let change = json!(super::super::review_change(&agent, &cr1(), Some(comment)).unwrap());
        let chain = &page["chains"][0];
        assert_eq!(
            change["chain"],
            json!({ "id": chain["id"], "anchor": chain["anchor"], "comments": chain["comments"] }),
            "found by {comment}"
        );
        for field in ["review", "needs_you", "can"] {
            assert_eq!(change[field], page[field], "{field}");
        }
    }
    let whole_review = json!(super::super::review_change(&agent, &cr1(), None).unwrap());
    assert_eq!(whole_review["chain"], Value::Null);
    // ATM-1147: the review's version as the change left it, 16 hexadecimal digits
    let version = crate::reviews::test_support::model(&agent, "CR-1").version();
    assert_eq!(whole_review["version"], json!(version.to_string()));
    assert_eq!(whole_review["can"], page["can"]);
    let missing = super::super::review_change(&agent, &cr1(), Some(&CommentId("c99".into())));
    assert!(
        matches!(missing, Err(atm_common::Error::NotFound(_))),
        "{missing:?}"
    );
    assert!(
        super::super::review_change(&agent, &ReviewRef("CR-9".into()), None).is_err(),
        "no such review"
    );
}

/// The reader's drafts come with the page: a draft comment placed where its anchor shows (on the newest round when it
/// names none), a draft reply not placed
#[test]
fn the_readers_drafts_are_placed_in_the_view() {
    let dir = atm_common::test_dir::TestDir::new();
    let working = Arc::new(Mutex::new(String::new()));
    let runtime = MemoryRuntime::default()
        .at_iso(NOW)
        .with_state_dir(dir.path());
    let hakan = opened_in(project_on_in(
        &tasks(&[in_progress("T-1")]),
        AGENT,
        repository(&working),
        runtime,
    ));
    let comment = crate::review_drafts::NewDraft {
        path: Some("a.rs".into()),
        lines: Some((1, 1)),
        body: "This line?".into(),
        ..Default::default()
    };
    crate::review_drafts::add_draft(&hakan, &cr1(), comment).unwrap();
    let whole = NewComment {
        path: None,
        lines: None,
        side: Side::New,
        quote: None,
        round: None,
        body: "Overall fine.".into(),
    };
    let made = add_comment(&hakan, &cr1(), whole).unwrap();
    let reply = crate::review_drafts::NewDraft {
        reply_to: Some(made),
        body: "And?".into(),
        ..Default::default()
    };
    crate::review_drafts::add_draft(&hakan, &cr1(), reply).unwrap();
    let page = review_page(&hakan, &cr1(), None, None).unwrap();
    let drafts = page["drafts"].as_array().unwrap();
    assert_eq!(drafts.len(), 2, "{drafts:?}");
    assert_eq!(drafts[0]["in_view"], true, "{:?}", drafts[0]);
    assert_eq!(drafts[0]["drifted"], Value::Null);
    assert_eq!(drafts[1]["in_view"], Value::Null, "a reply: no placement");
}

/// ATM-1130: where each chain stands in the latest round, as `atm review comments` lists them: a chain on a.rs's line
/// followed from its blame origin to it, the review's where it was made
#[test]
fn each_chains_standing_is_in_the_latest_round() {
    let hakan = opened();
    let on_line = NewComment {
        path: Some("a.rs".into()),
        lines: Some((1, 1)),
        side: Side::New,
        quote: Some("b".into()),
        round: None,
        body: "This?".into(),
    };
    add_comment(&hakan, &cr1(), on_line).unwrap();
    let whole = NewComment {
        path: None,
        lines: None,
        side: Side::New,
        quote: None,
        round: None,
        body: "Overall.".into(),
    };
    add_comment(&hakan, &cr1(), whole).unwrap();
    let standings = super::super::chain_standings(&hakan, &cr1()).unwrap();
    let got: Vec<_> = standings
        .iter()
        .map(|s| (s.chain.0.as_str(), s.round, s.placement.placed))
        .collect();
    assert_eq!(got, [("t1", 1, Some((1, 1))), ("t2", 1, None)]);
    assert!(super::super::chain_standings(&hakan, &ReviewRef("CR-9".into())).is_err());
}

#[test]
fn a_round_against_itself_or_one_the_review_hasnt_is_refused() {
    let hakan = opened();
    assert_eq!(
        review_page(&hakan, &cr1(), Some(1), Some(1))
            .unwrap_err()
            .to_string(),
        "round 1 against itself: name an earlier round"
    );
    assert_eq!(
        review_page(&hakan, &cr1(), Some(7), None)
            .unwrap_err()
            .to_string(),
        "CR-1 has no round 7"
    );
    assert!(review_page(&hakan, &ReviewRef("CR-9".into()), None, None).is_err());
}

#[test]
fn a_projects_page_outside_git_is_refused() {
    let mut p = project(&tasks(&[in_progress("T-1")]), AGENT);
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    assert_eq!(
        review_page(&p, &cr1(), None, None).unwrap_err().to_string(),
        "reviews are of changes in git: this project isn't in a git repository"
    );
}

/// CR-1, Hakan's live review of the working copy against [`BASE`] (ATM-1123); and that working copy's diff
fn live() -> (Project, Arc<Mutex<String>>) {
    let working = Arc::new(Mutex::new(PATCH.to_owned()));
    let mut p = project_on(&tasks(&[in_progress("T-1")]), HAKAN, repository(&working));
    crate::reviews::create_live(&mut p, new_live(HAKAN)).unwrap();
    (p, working)
}

/// ATM-1123: a live review's page is its working copy against its baseline, as round 1, now, never stored; a round
/// named changes nothing (the working copy's real diff on the page: the integration tests')
#[test]
fn a_live_reviews_page_is_its_working_copy_against_its_baseline_never_stored() {
    let (p, working) = live();
    let page = review_page(&p, &cr1(), None, None).unwrap();
    assert_eq!(
        (
            &page["view"]["round"],
            &page["view"]["now"],
            &page["rounds"]
        ),
        (&json!(1), &json!(true), &json!([]))
    );
    assert_eq!(page["view"]["files"][0]["before"], json!(BASE));
    // Its reader may compare it with another commit, comment and close it; never approve it or add a round
    assert_eq!(page["can"]["baseline"], json!({"ok": true}));
    assert_eq!(page["can"]["approve"]["ok"], false);
    assert_eq!(page["can"]["round"]["ok"], false);
    *working.lock().unwrap() = PATCH.replace("+b", "+c");
    let named = review_page(&p, &cr1(), Some(1), None).unwrap();
    assert_eq!(
        (&named["view"]["round"], &named["view"]["now"]),
        (&json!(1), &json!(true))
    );
    assert!(review(&p, "CR-1").rounds.is_empty(), "nothing stored");
}

#[test]
fn only_a_live_reviews_page_of_its_working_copy_is_stamped() {
    let (p, _) = live();
    let stamp = live_page_stamp(&p, &cr1(), None, None).unwrap().unwrap();
    assert_eq!(
        (
            stamp.against,
            stamp.working_copy.as_str(),
            stamp.reader.as_ref().map(ToString::to_string).as_deref(),
            stamp.drafts.len()
        ),
        (None, "clean", Some(HAKAN), 0)
    );
    assert!(stamp.reviews.is_some());
    assert_eq!(
        live_page_stamp(&p, &cr1(), Some(1), None).unwrap(),
        None,
        "a round named"
    );
    assert_eq!(
        live_page_stamp(&opened(), &cr1(), None, None).unwrap(),
        None,
        "not live"
    );
}

/// Hakan's project with no review, its working copy's diff `PATCH` (ATM-628)
fn unsaved() -> Project {
    let working = Arc::new(Mutex::new(PATCH.to_owned()));
    project_on(&tasks(&[in_progress("T-1")]), HAKAN, repository(&working))
}

/// ATM-628: an unsaved live view is the working copy against its base (HEAD when none), shown as a live review's page,
/// with no CR number; its reader may comment and set its base, nothing else; nothing is stored
#[test]
fn an_unsaved_live_view_is_the_working_copy_against_its_base_with_nothing_stored() {
    let p = unsaved();
    let page = json!(super::super::unsaved_live_page(&p, Some(BASE)).unwrap());
    assert_eq!(page["review"]["reference"], "live");
    assert_eq!(page["review"]["number"], 0);
    assert_eq!(page["review"]["title"], "Live review");
    assert_eq!(page["review"]["status"], "live");
    assert_eq!(page["review"]["baseline"], BASE);
    assert_eq!(
        (
            &page["view"]["round"],
            &page["view"]["now"],
            &page["rounds"]
        ),
        (&json!(1), &json!(true), &json!([]))
    );
    assert_eq!(page["view"]["files"][0]["path"], "a.rs");
    assert_eq!(page["view"]["files"][0]["before"], BASE);
    for allowed in ["comment", "close", "baseline"] {
        assert_eq!(page["can"][allowed], json!({"ok": true}), "{allowed}");
    }
    for refused in ["approve", "request_changes", "round", "reopen", "skip"] {
        assert_eq!(page["can"][refused]["ok"], false, "{refused}");
        assert!(
            page["can"][refused]["why"]
                .as_str()
                .unwrap()
                .contains("first comment saves it"),
            "{refused}"
        );
    }
    assert_eq!(page["needs_you"], false);
    assert!(
        crate::reviews::store(&p)
            .unwrap()
            .list(&crate::reviews::ReviewFilter::default())
            .unwrap()
            .is_empty(),
        "nothing stored"
    );
    // A base that isn't a commit here is refused
    assert!(super::super::unsaved_live_page(&p, Some("not-a-commit")).is_err());
}

/// ATM-628: an unsaved view's page is stamped from its base and the working copy's state, nothing else
#[test]
fn an_unsaved_live_view_is_stamped_from_its_base_and_the_working_copy() {
    let p = unsaved();
    let stamp = super::super::unsaved_live_stamp(&p, None).unwrap().unwrap();
    assert_eq!(
        (
            stamp.review.as_str(),
            stamp.working_copy.as_str(),
            stamp.reviews.clone(),
            stamp.drafts.len()
        ),
        ("live:HEAD", "clean", None, 0)
    );
    let based = super::super::unsaved_live_stamp(&p, Some(BASE))
        .unwrap()
        .unwrap();
    assert_ne!(based, stamp, "another base, another stamp");
}

/// A live review whose working copy's state can't be read: no stamp, the page made each time
#[test]
fn a_live_page_whose_working_copy_cant_be_read_has_no_stamp() {
    let mut git = MockVersionControl::new();
    git.expect_in_repository().return_const(true);
    git.expect_shown_folder().return_const(None);
    git.expect_working_state().returning(|| None);
    let mut p = project_on(
        &tasks(&[in_progress("T-1")]),
        HAKAN,
        Vcs::new(Arc::new(git)),
    );
    crate::reviews::create_live(&mut p, new_live(HAKAN)).unwrap();
    assert_eq!(live_page_stamp(&p, &cr1(), None, None).unwrap(), None);
    assert_eq!(super::super::unsaved_live_stamp(&p, None).unwrap(), None);
}
