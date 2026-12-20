//! A keep's name, and keeping a commit asked of a scripted git: what is asked, and what is refused.

use std::sync::Arc;

use atm_fs::git::scripted::ScriptedGit;

use super::*;
use crate::git::test_support::vcs;

const C1: &str = "c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1";
const C2: &str = "c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2";

fn name(parts: &[&str]) -> KeepName {
    KeepName::new(parts).unwrap()
}

#[test]
fn a_name_is_parts_of_letters_digits_dashes_and_underscores_under_refs_atm() {
    assert_eq!(
        name(&["rounds", "CR-12", "3"]).git_ref(),
        "refs/atm/rounds/CR-12/3"
    );
    assert_eq!(name(&["a_b"]).git_ref(), "refs/atm/a_b");
    for parts in [
        &[][..],
        &[""],
        &["rounds", ""],
        &["-x"],
        &["a/b"],
        &[".."],
        &["a b"],
        &["a.lock"],
        &["CR-1", "é"],
    ] {
        assert_eq!(KeepName::new(parts), None, "{parts:?}");
    }
}

fn resolving(rev: &str) -> Vec<String> {
    ["rev-parse", "--verify", "--quiet", "--end-of-options"]
        .iter()
        .map(|&arg| arg.to_owned())
        .chain([format!("{rev}^{{commit}}")])
        .collect()
}

fn args(owned: &[String]) -> Vec<&str> {
    owned.iter().map(String::as_str).collect()
}

const KEEP: &str = "refs/atm/rounds/CR-1/1";

#[test]
fn a_commit_is_kept_under_its_ref_once_and_kept_again_is_nothing() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&args(&resolving("head")), &format!("{C1}\n"))
            .fails(&args(&resolving(KEEP)), 1, "")
            .answers(&["update-ref", "--no-deref", KEEP, C1, ""], ""),
    );
    let keep = name(&["rounds", "CR-1", "1"]);
    let id = vcs(&git).keep(&keep, &Rev::new("head").unwrap()).unwrap();
    assert_eq!(id.as_str(), C1);
    // Kept already
    let again = Arc::new(
        ScriptedGit::new()
            .answers(&args(&resolving("head")), &format!("{C1}\n"))
            .answers(&args(&resolving(KEEP)), &format!("{C1}\n")),
    );
    let id = vcs(&again).keep(&keep, &Rev::new("head").unwrap()).unwrap();
    assert_eq!(id.as_str(), C1);
    assert_eq!(vcs(&again).kept(&keep).unwrap().as_str(), C1);
}

#[test]
fn a_commit_the_clone_hasnt_another_commit_kept_under_the_name_or_gits_refusal_is_an_error() {
    let keep = name(&["rounds", "CR-1", "1"]);
    let gone = Arc::new(ScriptedGit::new().fails(&args(&resolving("gone")), 1, ""));
    assert!(matches!(
        vcs(&gone).keep(&keep, &Rev::new("gone").unwrap()),
        Err(Error::NotFound(_))
    ));
    let other = Arc::new(
        ScriptedGit::new()
            .answers(&args(&resolving("head")), &format!("{C1}\n"))
            .answers(&args(&resolving(KEEP)), &format!("{C2}\n")),
    );
    let refused = vcs(&other).keep(&keep, &Rev::new("head").unwrap());
    assert!(matches!(refused, Err(Error::Conflict(m)) if m.contains(C2)));
    // Made meanwhile: git refuses the empty old value
    let raced = Arc::new(
        ScriptedGit::new()
            .answers(&args(&resolving("head")), &format!("{C1}\n"))
            .fails(&args(&resolving(KEEP)), 1, "")
            .fails(
                &["update-ref", "--no-deref", KEEP, C1, ""],
                128,
                "fatal: cannot lock ref: reference already exists",
            ),
    );
    assert!(vcs(&raced).keep(&keep, &Rev::new("head").unwrap()).is_err());
    assert_eq!(vcs(&raced).kept(&keep), None);
}
