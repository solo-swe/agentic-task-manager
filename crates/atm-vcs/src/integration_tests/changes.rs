//! ADR-018 §4.2: what a diff did to each file, as git says under each option, and the fake repository saying the same
//! of the same two commits. Where the fake isn't git by design (its similarity's number, a binary file's patch), what
//! is compared is that there is one.

use super::*;
use crate::{
    BinaryFiles, BinaryPatch, ChangeKind, ContextLines, DiffOptions, FileChange, FileContent,
    RenameDetection, Similarity,
};

const TEN: &str = "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n";
const OLD: &str = "alpha\nbeta\ngamma\ndelta\nepsilon\nzeta\neta\ntheta\niota\nkappa\n";

/// The changes with what the fake can't match blanked: a rename's similarity, a binary patch's text.
fn comparable(changes: Vec<FileChange>) -> Vec<FileChange> {
    changes
        .into_iter()
        .map(|mut change| {
            if let ChangeKind::Renamed { similarity, .. } = &mut change.kind {
                *similarity = Similarity::DEFAULT;
            }
            if let FileContent::Binary(Some(patch)) = &mut change.content {
                *patch = BinaryPatch::new("");
            }
            change
        })
        .collect()
}

/// The same two commits, `base` and `next`, in a git repository in `dir` and in a fake one: git's, the fake's, and
/// git's commits' IDs.
fn two_commits(dir: &Path) -> (GitVcs, crate::Vcs, ObjectId, ObjectId) {
    let vcs = init(dir);
    let mut fake = crate::fake::FakeRepository::default();
    let binary_before: &[u8] = b"\0\x01png";
    let binary_after: &[u8] = b"\0\x02png!";
    std::fs::write(dir.join("logo.bin"), binary_before).unwrap();
    for (path, text) in [("a.md", TEN), ("b.md", "b\n"), ("old.md", OLD)] {
        write(&vcs, path, text);
    }
    let base = commit_all(&vcs, "base");
    fake.commit_on_head(
        "base",
        "base",
        &[
            ("a.md", Some(TEN.as_bytes())),
            ("b.md", Some(b"b\n")),
            ("old.md", Some(OLD.as_bytes())),
            ("logo.bin", Some(binary_before)),
        ],
    );
    // Two changes four lines apart, a file deleted, one renamed with a line changed, one added, a binary one changed,
    // and a submodule's pointer, which isn't a file here
    let edited = TEN.replace("3\n", "three\n").replace("8\n", "eight\n");
    let renamed = OLD.replace("kappa\n", "KAPPA\n");
    write(&vcs, "a.md", &edited);
    std::fs::remove_file(dir.join("b.md")).unwrap();
    std::fs::remove_file(dir.join("old.md")).unwrap();
    write(&vcs, "new.md", &renamed);
    write(&vcs, "c.md", "c\n");
    std::fs::write(dir.join("logo.bin"), binary_after).unwrap();
    git(dir, &["add", "-A"]);
    let link = format!("160000,{},lib", crate::fake::id("s1"));
    git(dir, &["update-index", "--add", "--cacheinfo", &link]);
    git(dir, &["commit", "-q", "-m", "next"]);
    let next = object(&git(dir, &["rev-parse", "HEAD"]));
    fake.commit_on_head(
        "next",
        "next",
        &[
            ("a.md", Some(edited.as_bytes())),
            ("b.md", None),
            ("old.md", None),
            ("new.md", Some(renamed.as_bytes())),
            ("c.md", Some(b"c\n")),
            ("logo.bin", Some(binary_after)),
        ],
    );
    fake.point_submodule("next", "lib", Some(crate::fake::id("s1")));
    (vcs, fake.handle(), base, next)
}

#[test]
fn a_diffs_file_changes_are_gits_under_each_option_and_the_fake_says_the_same() {
    let dir = scratch();
    let (vcs, fake, base, next) = two_commits(&dir.0);
    let at = |percent: u8| RenameDetection::Similar(Similarity::percent(percent).unwrap());
    let cases = [
        DiffOptions::default(),
        DiffOptions {
            context: ContextLines(0),
            ..DiffOptions::default()
        },
        DiffOptions {
            context: ContextLines(1),
            ..DiffOptions::default()
        },
        DiffOptions {
            renames: RenameDetection::Off,
            ..DiffOptions::default()
        },
        DiffOptions {
            renames: at(99),
            ..DiffOptions::default()
        },
        DiffOptions {
            binary: BinaryFiles::Patched,
            ..DiffOptions::default()
        },
    ];
    for options in cases {
        let by_git = vcs
            .file_changes(&Rev::of(&base), &Rev::of(&next), &options)
            .unwrap();
        let by_fake = fake.file_changes(&r("base"), &r("next"), &options).unwrap();
        assert_eq!(comparable(by_fake), comparable(by_git), "{options:?}");
    }
    // The cases differ where they should: the rename found or not, the hunks as many as the context makes
    let by_default = vcs
        .file_changes(&Rev::of(&base), &Rev::of(&next), &DiffOptions::default())
        .unwrap();
    assert_eq!(
        by_default.len(),
        5,
        "no file for the submodule: {by_default:?}"
    );
    assert!(
        by_default
            .iter()
            .any(|c| matches!(c.kind, ChangeKind::Renamed { .. }))
    );
    // In order of their paths: a.md, b.md, c.md, logo.bin, then the rename under its new one
    let FileContent::Binary(None) = &by_default[3].content else {
        panic!("logo.bin listed: {:?}", by_default[3]);
    };
    let patched = DiffOptions {
        binary: BinaryFiles::Patched,
        ..DiffOptions::default()
    };
    let with_patch = vcs
        .file_changes(&Rev::of(&base), &Rev::of(&next), &patched)
        .unwrap();
    let FileContent::Binary(Some(patch)) = &with_patch[3].content else {
        panic!("logo.bin patched: {:?}", with_patch[3]);
    };
    assert!(patch.as_str().starts_with("GIT binary patch"), "{patch:?}");
    assert!(
        vcs.file_changes(&r("nope"), &Rev::of(&next), &patched)
            .is_err()
    );
}
