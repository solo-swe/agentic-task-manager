//! The task folder's README: its text from the built-in skills, written when missing or out of date and left alone when
//! current, and the doctor's warning for each.

use atm_common::skills::SKILLS;
use atm_common::test_dir::TestDir;

use super::{README_FILE, ReadmeState, ensure_readme, readme_state, readme_text, readme_warning};

#[test]
fn the_text_says_the_files_are_atms_and_lists_every_skill_with_what_it_is_for() {
    let text = readme_text();
    assert!(text.starts_with("# This folder is atm's\n"));
    assert!(text.contains("**Never read or edit them directly**"));
    for skill in SKILLS {
        assert!(
            text.contains(&format!("- `{}`: {}\n", skill.name, skill.summary())),
            "{}",
            skill.name
        );
    }
    assert!(text.contains("`atm docs`"));
}

#[test]
fn it_is_written_when_missing_or_out_of_date_and_left_alone_when_current() {
    let dir = TestDir::new();
    let file = dir.path().join(README_FILE);
    // (what is there, where it stood)
    let cases = [
        (None, ReadmeState::Missing),
        (Some("an older atm's text".to_owned()), ReadmeState::Stale),
        (Some(readme_text()), ReadmeState::Current),
    ];
    for (there, state) in cases {
        match &there {
            Some(text) => std::fs::write(&file, text).unwrap(),
            None => drop(std::fs::remove_file(&file)),
        }
        assert_eq!(readme_state(dir.path()), state);
        assert_eq!(ensure_readme(dir.path()).unwrap(), state);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), readme_text());
        assert_eq!(readme_state(dir.path()), ReadmeState::Current);
    }
}

#[test]
fn a_readme_that_cant_be_written_is_an_error() {
    let dir = TestDir::new();
    let missing = dir.path().join("no-such-folder");
    let error = ensure_readme(&missing).unwrap_err().to_string();
    assert!(error.contains(README_FILE), "{error}");
}

#[test]
fn the_doctor_warns_of_a_missing_or_stale_readme_only() {
    let dir = TestDir::new();
    let file = dir.path().join(README_FILE);
    assert_eq!(
        readme_warning(dir.path()).as_deref(),
        Some(
            ".agentic-task-manager/README.md is missing: it tells agents to use atm through its skills \
             (atm db migrate writes it)"
        )
    );
    std::fs::write(&file, "edited").unwrap();
    assert!(
        readme_warning(dir.path())
            .unwrap()
            .starts_with(".agentic-task-manager/README.md is out of date:")
    );
    // A folder where the file should be: neither readable nor missing
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    assert_eq!(readme_state(dir.path()), ReadmeState::Stale);
    std::fs::remove_dir(&file).unwrap();
    std::fs::write(&file, readme_text()).unwrap();
    assert_eq!(readme_warning(dir.path()), None);
}
