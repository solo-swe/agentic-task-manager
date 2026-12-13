//! The skills built in: each by its name, in order, with its Claude Code pre-approvals, and its text for a harness that
//! reads them.

use serde_json::json;

use super::{SKILLS, Skill};

#[test]
fn every_skill_is_built_in_by_name_in_order() {
    assert!(SKILLS.len() >= 7);
    assert!(SKILLS.windows(2).all(|w| w[0].name < w[1].name));
    for skill in SKILLS {
        assert!(skill.name.starts_with("atm-"), "{}", skill.name);
        assert!(
            skill
                .text
                .starts_with(&format!("---\nname: {}\n", skill.name)),
            "{}",
            skill.name
        );
        assert!(!skill.text.contains('\r'), "{}", skill.name);
    }
}

#[test]
fn a_skill_is_found_by_its_name_and_served_as_it() {
    let first = &SKILLS[0];
    assert_eq!(Skill::named(first.name), Some(first));
    assert_eq!(Skill::named("nope"), None);
    assert_eq!(json!(first), json!(first.name));
}

#[test]
fn each_skill_has_its_claude_code_pre_approvals() {
    for skill in SKILLS {
        assert!(
            skill.claude_code_allowed_tools().is_some(),
            "{}",
            skill.name
        );
    }
    let unknown = Skill {
        name: "nope",
        text: "",
    };
    assert_eq!(unknown.claude_code_allowed_tools(), None);
}

#[test]
fn the_pre_approvals_close_the_frontmatter() {
    let skill = &SKILLS[0];
    let tools = skill.claude_code_allowed_tools().unwrap();
    let text = skill.text_with_allowed_tools();
    assert!(text.contains(&format!("\nallowed-tools: {tools}\n---\n")));
    assert!(text.starts_with(&format!("---\nname: {}\n", skill.name)));
    assert_eq!(
        text.len(),
        skill.text.len() + "allowed-tools: \n".len() + tools.len()
    );
}

/// What a skill is for: its description on one line, without when to start it; every built-in skill has one
#[test]
fn a_skills_summary_is_its_description_before_when_to_use_it() {
    let skill = |text| Skill {
        name: "atm-x",
        text,
    };
    let cases = [
        (
            "---\nname: atm-x\ndescription: >\n  Do a thing, then\n  another. Use when asked.\nother: 1\n---\nbody",
            "Do a thing, then another.",
        ),
        (
            "---\nname: atm-x\ndescription: Plain text.\n---\nbody",
            "Plain text.",
        ),
        ("---\nname: atm-x\n---\nbody", ""),
        ("no frontmatter", ""),
        ("---\ndescription: never closed", ""),
    ];
    for (text, summary) in cases {
        assert_eq!(skill(text).summary(), summary, "{text}");
    }
    for skill in SKILLS {
        let summary = skill.summary();
        assert!(!summary.is_empty(), "{}", skill.name);
        assert!(!summary.contains("Use when"), "{}", skill.name);
    }
}

#[test]
fn a_skill_without_pre_approvals_or_a_closed_frontmatter_is_left_as_it_is() {
    let open = Skill {
        name: SKILLS[0].name,
        text: "no frontmatter",
    };
    assert_eq!(open.text_with_allowed_tools(), "no frontmatter");
    let unknown = Skill {
        name: "nope",
        text: "---\nname: nope\n---\nbody",
    };
    assert_eq!(unknown.text_with_allowed_tools(), unknown.text);
}
