use super::*;

fn combo(text: &str) -> KeyCombo {
    KeyCombo::parse(text).expect("a key")
}

fn choice(action: &str, platform: PlatformFamily, key: Option<&str>) -> ShortcutChoice {
    ShortcutChoice {
        action: ShortcutAction::parse(action).expect("an action"),
        platform,
        key: key.map(combo),
    }
}

#[test]
fn an_actions_name_is_lowercase_letters_digits_and_underscores_up_to_40() {
    for good in ["close_tab", "review_next_change", "f1", &"a".repeat(40)] {
        assert!(ShortcutAction::parse(good).is_ok(), "{good}");
    }
    for bad in [
        "",
        "Close",
        "close-tab",
        "1tab",
        "_tab",
        "close tab",
        &"a".repeat(41),
    ] {
        assert!(ShortcutAction::parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn a_key_is_its_modifiers_each_once_then_a_key_or_modifiers_alone() {
    for good in [
        "Q",
        "Shift+C",
        "CmdOrCtrl+W",
        "Shift+CmdOrCtrl+O",
        "Alt+CmdOrCtrl+Digit1",
        "Ctrl+Tab",
        "F1",
        "F24",
        "Alt+ArrowLeft",
        "CmdOrCtrl+Comma",
        "Super+Space",
        "CmdOrCtrl",
        "Alt+CmdOrCtrl",
    ] {
        let parsed = KeyCombo::parse(good).expect(good);
        assert_eq!(parsed.as_str(), good);
    }
    for bad in [
        "",
        "q",
        "W+CmdOrCtrl",
        "CmdOrCtrl+CmdOrCtrl+W",
        "CmdOrCtrl+W+Q",
        "Cmd+W",
        "Digit10",
        "F0",
        "F25",
        "F01",
        "CmdOrCtrl++",
        "Shift+Shift",
        "Hyper+A",
    ] {
        assert!(KeyCombo::parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn modifiers_alone_are_the_numbers_kind_of_key() {
    assert!(combo("Alt+CmdOrCtrl").is_modifiers());
    assert!(combo("Ctrl").is_modifiers());
    assert!(!combo("Alt+CmdOrCtrl+Digit1").is_modifiers());
    assert!(!combo("Q").is_modifiers());
}

#[test]
fn every_default_is_a_key_of_its_kind_and_each_action_is_listed_once() {
    let defaults = default_shortcuts();
    assert!(defaults.len() > 20);
    for (at, default) in defaults.iter().enumerate() {
        assert!(
            !defaults[..at].iter().any(|d| d.action == default.action),
            "{} twice",
            default.action
        );
        for family in [PlatformFamily::Mac, PlatformFamily::Others] {
            let key = default.key(family).expect("a default key");
            assert_eq!(
                key.is_modifiers(),
                default.scope == ShortcutScope::Numbers,
                "{}",
                default.action
            );
        }
    }
    assert_eq!(
        default_shortcut("toggle_sidebar").map(|d| d.key(PlatformFamily::Others)),
        Some(Some(&combo("Ctrl+B")))
    );
    assert!(default_shortcut("quit").is_none());
}

#[test]
fn the_key_in_force_is_the_users_on_its_platform_else_the_default_and_none_when_taken_away() {
    let choices = [
        choice("close_tab", PlatformFamily::Mac, Some("CmdOrCtrl+E")),
        choice("reload", PlatformFamily::Others, None),
    ];
    let in_force =
        |action, family| shortcut_in_force(&choices, action, family).map(KeyCombo::as_str);
    assert_eq!(
        in_force("close_tab", PlatformFamily::Mac),
        Some("CmdOrCtrl+E")
    );
    assert_eq!(
        in_force("close_tab", PlatformFamily::Others),
        Some("CmdOrCtrl+W")
    );
    assert_eq!(in_force("reload", PlatformFamily::Others), None);
    assert_eq!(in_force("reload", PlatformFamily::Mac), Some("CmdOrCtrl+R"));
    assert_eq!(in_force("quit", PlatformFamily::Mac), None);
}

#[test]
fn choices_are_kept_for_actions_with_keys_once_per_platform_each_of_its_kind() {
    let ok = [
        choice("close_tab", PlatformFamily::Mac, Some("CmdOrCtrl+E")),
        choice("close_tab", PlatformFamily::Others, Some("Ctrl+E")),
        choice("project_tabs", PlatformFamily::Mac, Some("Ctrl+CmdOrCtrl")),
        choice("add_to_inbox", PlatformFamily::Mac, None),
    ];
    assert!(check_shortcuts(&ok).is_ok());
    assert!(check_shortcuts(&[]).is_ok());
    let refused = |choices: &[ShortcutChoice], says: &str| {
        let Err(Error::Invalid(message)) = check_shortcuts(choices) else {
            panic!("{choices:?} kept");
        };
        assert!(message.contains(says), "{message}");
    };
    refused(
        &[choice("quit", PlatformFamily::Mac, Some("CmdOrCtrl+Q"))],
        "quit isn't an action",
    );
    refused(
        &[
            choice("close_tab", PlatformFamily::Mac, Some("CmdOrCtrl+E")),
            choice("close_tab", PlatformFamily::Mac, None),
        ],
        "close_tab twice for mac",
    );
    refused(
        &[choice(
            "project_tabs",
            PlatformFamily::Mac,
            Some("Alt+CmdOrCtrl+Digit1"),
        )],
        "not modifiers alone",
    );
    refused(
        &[choice("close_tab", PlatformFamily::Others, Some("Ctrl"))],
        "modifiers alone",
    );
}

#[test]
fn a_platform_family_is_kept_by_its_name() {
    for family in [PlatformFamily::Mac, PlatformFamily::Others] {
        assert_eq!(PlatformFamily::of_name(family.name()), Some(family));
    }
    assert_eq!(PlatformFamily::of_name("windows"), None);
}
